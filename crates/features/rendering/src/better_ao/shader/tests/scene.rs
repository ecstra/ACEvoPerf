//! A small world of flat surfaces and boxes, its depth as the game's camera
//! sees it, and what the game hands to each of the three steps.

use acevo_hook::software_gpu::painter::{Painter, Picture};

use super::super::SHADERS;

pub(super) type Point = [f32; 3];

/// The picture and the one the shade is worked out in.
pub(super) const WIDTH: u32 = 320;
pub(super) const HEIGHT: u32 = 180;
pub(super) const HALF: [u32; 2] = [WIDTH / 2, HEIGHT / 2];

/// The game's nearest and farthest distance, in metres.
const NEAREST: f32 = 0.1;
const FARTHEST: f32 = 15_000.0;
/// How much of the width and of the height one metre takes a metre away.
const ACROSS: f32 = 1.080_99;
const UPWARDS: f32 = 1.921_02;

/// What stands in the world. The camera looks along the third axis towards
/// what is below nought.
#[derive(Clone, Copy)]
pub(super) enum Thing {
    /// All that lies on this place and at right angles to this way.
    Surface(Point, Point),
    /// A box between two corners, the lower one first.
    Cuboid(Point, Point),
}

pub(super) const GROUND: Thing = Thing::Surface([0.0; 3], [0.0, 1.0, 0.0]);

/// A wall across the whole view.
pub(super) const fn wall(distance: f32) -> Thing {
    Thing::Surface([0.0, 0.0, -distance], [0.0, 0.0, 1.0])
}

impl Thing {
    /// How many times `way` from `from` on it is met.
    fn met(self, from: Point, way: Point) -> Option<f32> {
        match self {
            Thing::Surface(place, normal) => {
                let along = dot(way, normal);
                let times = dot(minus(place, from), normal) / along;
                (along != 0.0 && times > NEAREST).then_some(times)
            }
            Thing::Cuboid(low, high) => {
                let (mut first, mut last) = (NEAREST, f32::INFINITY);
                for axis in 0..3 {
                    let one = (low[axis] - from[axis]) / way[axis];
                    let other = (high[axis] - from[axis]) / way[axis];
                    first = first.max(one.min(other));
                    last = last.min(one.max(other));
                }
                (first < last && first > NEAREST).then_some(first)
            }
        }
    }
}

pub(super) fn dot(one: Point, other: Point) -> f32 {
    one.iter().zip(other).map(|(a, b)| a * b).sum()
}

fn minus(one: Point, other: Point) -> Point {
    std::array::from_fn(|axis| one[axis] - other[axis])
}

/// The number the depth has at a distance.
pub(super) fn depth_at(metres: f32) -> f32 {
    if metres.is_finite() {
        NEAREST * (FARTHEST - metres) / (metres * (FARTHEST - NEAREST))
    } else {
        0.0
    }
}

/// A count of pixels as a number to reckon with.
pub(super) fn float(count: u32) -> f32 {
    f32::from(u16::try_from(count).unwrap())
}

/// The way from the camera through the middle of a pixel, a metre deep.
pub(super) fn way([width, height]: [u32; 2], across: u32, down: u32) -> Point {
    let share = |at: u32, of: u32| (float(at) + 0.5) / float(of) * 2.0 - 1.0;
    [
        share(across, width) / ACROSS,
        -share(down, height) / UPWARDS,
        -1.0,
    ]
}

/// The distance of what each pixel shows, row by row, none for the sky.
pub(super) fn distances(size: [u32; 2], camera: Point, things: &[Thing]) -> Vec<f32> {
    let [width, height] = size;
    (0..height)
        .flat_map(|down| (0..width).map(move |across| (across, down)))
        .map(|(across, down)| {
            let way = way(size, across, down);
            let met = things.iter().filter_map(|thing| thing.met(camera, way));
            met.fold(f32::INFINITY, f32::min)
        })
        .collect()
}

pub(super) fn picture([width, height]: [u32; 2], floats: u32, texels: Vec<f32>) -> Picture {
    Picture {
        width,
        height,
        floats,
        texels,
    }
}

/// The depth of a whole picture of one view.
pub(super) fn depth(camera: Point, things: &[Thing]) -> Picture {
    let distances = distances([WIDTH, HEIGHT], camera, things);
    picture(
        [WIDTH, HEIGHT],
        1,
        distances.into_iter().map(depth_at).collect(),
    )
}

/// Row by row, as one writes it down.
type Matrix = [[f32; 4]; 4];

/// The depth is the second of these over the distance less the first.
const LESS: f32 = NEAREST / (FARTHEST - NEAREST);
const OVER: f32 = NEAREST * FARTHEST / (FARTHEST - NEAREST);

/// The screen from the world as a camera at this place sees it.
fn to_screen([x, y, z]: Point) -> Matrix {
    [
        [ACROSS, 0.0, 0.0, -ACROSS * x],
        [0.0, UPWARDS, 0.0, -UPWARDS * y],
        [0.0, 0.0, LESS, OVER - LESS * z],
        [0.0, 0.0, -1.0, z],
    ]
}

/// The world from the screen, for the same camera.
fn from_screen([x, y, z]: Point) -> Matrix {
    let [by_depth, always] = [1.0 / OVER, LESS / OVER];
    [
        [1.0 / ACROSS, 0.0, x * by_depth, x * always],
        [0.0, 1.0 / UPWARDS, y * by_depth, y * always],
        [0.0, 0.0, z * by_depth, z * always - 1.0],
        [0.0, 0.0, by_depth, always],
    ]
}

/// The bytes as the game lays them out, column by column.
fn columns(matrix: Matrix) -> impl Iterator<Item = f32> {
    (0..16).map(move |at| matrix[at % 4][at / 4])
}

fn bytes(numbers: impl IntoIterator<Item = f32>) -> Vec<u8> {
    numbers.into_iter().flat_map(f32::to_le_bytes).collect()
}

fn size_of([width, height]: [u32; 2]) -> [f32; 4] {
    let (width, height) = (float(width), float(height));
    [width, height, 1.0 / width, 1.0 / height]
}

const METRES_FROM_DEPTH: [f32; 4] = [
    1.0 - NEAREST / FARTHEST,
    NEAREST / FARTHEST,
    1.0 / NEAREST - 1.0 / FARTHEST,
    1.0 / FARTHEST,
];

/// What the first step is given but the view it looks at.
#[derive(Clone, Copy)]
pub(super) struct Shading {
    pub(super) samples: i32,
    pub(super) jitter: f32,
    /// How many views lie side by side in the picture, and which of them.
    pub(super) views: u32,
    pub(super) view: u32,
}

pub(super) const HIGH: Shading = Shading {
    samples: 4,
    jitter: 0.0,
    views: 1,
    view: 0,
};

impl Shading {
    /// Laid out as the game does, with the numbers it had in a drive.
    fn constants(self) -> Vec<u8> {
        let share = 1.0 / float(self.views);
        let first = share * float(self.view);
        let [_, _, across, down] = size_of([WIDTH, HEIGHT]);
        let origin = [0.0; 3];
        let mut all = bytes(columns(to_screen(origin)).chain(columns(from_screen(origin))));
        // the size, then the radius, the bias, the strength, the farthest
        // distance and what these are near and far away
        all.extend(bytes([across, down, 1.0, 1.0, 2.0, 400.0]));
        all.extend(bytes([1.0, 15.0, 0.3, 0.2, 8.0, 15.0]));
        all.extend(self.samples.to_le_bytes());
        all.extend(bytes([0.0, 0.4, 500.0]));
        all.extend(bytes([share, 1.0, first, 0.0]));
        all.extend(bytes([first * float(HALF[0]), 0.0, first, first + share]));
        all.extend(bytes([35.0, self.jitter, 0.0, 0.0]));
        all
    }
}

/// The first step over a picture, one view after the other.
pub(super) fn shade(depth: &Picture, shading: Shading) -> Picture {
    let [across, down] = HALF;
    let mut shaded = Picture::empty(across, down, 1);
    let painter = Painter::new(SHADERS[0], 1).unwrap();
    let groups = [(across / shading.views).div_ceil(16), down.div_ceil(16)];
    for view in 0..shading.views {
        let constants = Shading { view, ..shading }.constants();
        painter
            .run(groups, &constants, &[depth], &mut shaded)
            .unwrap();
    }
    shaded
}

/// The second step, with the camera now and a frame ago and what was kept
/// then, where that is valid.
pub(super) fn keep(
    [now, before]: [Point; 2],
    shaded: &Picture,
    kept: &Picture,
    depth: &Picture,
    valid: bool,
) -> Picture {
    let [width, height] = HALF;
    let matrices = [to_screen(now), to_screen(before), from_screen(now)];
    let mut constants = bytes(matrices.into_iter().flat_map(columns));
    constants.extend(bytes(size_of(HALF)));
    constants.extend(bytes(size_of([WIDTH, HEIGHT])));
    constants.extend(bytes(METRES_FROM_DEPTH));
    constants.extend(bytes([0.9, 0.05, 0.1]));
    constants.extend(i32::from(valid).to_le_bytes());
    let mut smoothed = Picture::empty(width, height, 2);
    let groups = [width.div_ceil(8), height.div_ceil(8)];
    Painter::new(SHADERS[1], 3)
        .unwrap()
        .run(groups, &constants, &[shaded, kept, depth], &mut smoothed)
        .unwrap();
    smoothed
}

/// The last step, over what either of the others left.
pub(super) fn enlarge(shade: &Picture, depth: &Picture) -> Picture {
    let mut constants = bytes(size_of([WIDTH, HEIGHT]));
    constants.extend(bytes(size_of(HALF)));
    constants.extend(bytes(METRES_FROM_DEPTH));
    constants.extend(bytes([0.8, 3.0, 3.0, 0.0]));
    let mut large = Picture::empty(WIDTH, HEIGHT, 1);
    let groups = [WIDTH.div_ceil(8), HEIGHT.div_ceil(8)];
    Painter::new(SHADERS[2], 2)
        .unwrap()
        .run(groups, &constants, &[shade, depth], &mut large)
        .unwrap();
    large
}

/// All three over one frame with nothing kept, as the first of a drive.
pub(super) fn whole(depth: &Picture, with: Shading) -> Picture {
    let origin = [0.0; 3];
    let kept = Picture::empty(HALF[0], HALF[1], 2);
    let smoothed = keep([origin; 2], &shade(depth, with), &kept, depth, false);
    enlarge(&smoothed, depth)
}
