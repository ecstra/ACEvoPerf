//! A small world the culling shader is run on, laid out in memory as the
//! game lays out its own.

use acevo_hook::software_gpu::{Inputs, Layout, Program, Texture};

/// The registers of the game's culling shader.
const LAYOUT: Layout = Layout {
    constants: 0,
    buffers: &[0, 1, 2, 3, 6],
    texture: 4,
    outputs: &[0, 1, 2],
};

const WIDTH: u16 = 512;
const HEIGHT: u16 = 256;
/// The view reaches from 10 cm to 15 km, as the game's does. Its depth is
/// one at the near end and falls to zero at the far one, with the inverse of
/// the distance.
const NEAR_PLANE: f32 = 0.1;
const FAR_PLANE: f32 = 15_000.0;
const DEPTH_AT_FAR: f32 = -NEAR_PLANE / (FAR_PLANE - NEAR_PLANE);
const DEPTH_BY_INVERSE: f32 = -DEPTH_AT_FAR * FAR_PLANE;
/// The picture is twice as wide as high and shows 90 degrees across.
const TALLER: f32 = 2.0;

const BATCH: usize = 64;
const INSTANCE_WORDS: usize = 8;
const LEVELS_OF_DETAIL: usize = 8;
const COUNTERS: usize = 12;
/// The counters are one set of several, and the shader is told which.
const COUNTER_SLOT: usize = 1;

pub(super) type Point = [f32; 3];

/// A box along the axes, in metres.
#[derive(Clone, Copy)]
pub(super) struct Cuboid {
    pub(super) low: Point,
    pub(super) high: Point,
}

pub(super) const fn cuboid(low: Point, high: Point) -> Cuboid {
    Cuboid { low, high }
}

/// Where the camera stands, and how far it is turned to the right.
#[derive(Clone, Copy)]
pub(super) struct Camera {
    pub(super) at: Point,
    pub(super) degrees: f32,
    /// How far the whole picture is shifted, as the game does each frame by
    /// a part of a pixel for its smoothing.
    pub(super) shifted_pixels: f32,
}

pub(super) const AT_ORIGIN: Camera = Camera {
    at: [0.0; 3],
    degrees: 0.0,
    shifted_pixels: 0.0,
};

#[derive(Clone, Copy)]
pub(super) struct Level {
    pub(super) from: f32,
    pub(super) fades_over: f32,
    pub(super) density: u16,
}

#[derive(Clone, Copy)]
pub(super) struct Instance {
    pub(super) at: Point,
    /// A rotation as a quaternion, x, y, z and w.
    pub(super) turn: [f32; 4],
    pub(super) scale: Point,
    pub(super) density: u16,
    pub(super) alpha: u8,
}

pub(super) const STANDING: Instance = Instance {
    at: [0.0; 3],
    turn: [0.0, 0.0, 0.0, 1.0],
    scale: [1.0; 3],
    density: 0,
    alpha: 255,
};

#[derive(Clone)]
pub(super) struct Object {
    pub(super) bounds: Cuboid,
    pub(super) drawn_to: f32,
    pub(super) fade_out_over: f32,
    pub(super) levels: Vec<Level>,
    pub(super) may_be_hidden: bool,
    pub(super) facing: u32,
    pub(super) appeared_at: f32,
    pub(super) appears_over: f32,
    pub(super) gone_beside_cars: f32,
    pub(super) fades_beside_cars: f32,
    pub(super) tinted: bool,
    pub(super) instances: Vec<Instance>,
}

impl Object {
    /// One object that is always drawn in full where nothing hides it.
    pub(super) fn plain(bounds: Cuboid) -> Object {
        Object {
            bounds,
            drawn_to: 0.0,
            fade_out_over: 0.0,
            levels: vec![Level {
                from: 0.0,
                fades_over: 0.0,
                density: u16::MAX,
            }],
            may_be_hidden: true,
            facing: 0,
            appeared_at: 0.0,
            appears_over: 0.0,
            gone_beside_cars: 0.0,
            fades_beside_cars: 0.0,
            tinted: false,
            instances: vec![STANDING],
        }
    }
}

/// A box around a car, turned by `degrees` to the right.
#[derive(Clone, Copy)]
pub(super) struct Car {
    pub(super) centre: Point,
    pub(super) half: Point,
    pub(super) degrees: f32,
}

pub(super) struct Scene {
    /// What the frame before had drawn into its depth.
    pub(super) covers: Vec<Cuboid>,
    pub(super) before: Camera,
    pub(super) now: Camera,
    pub(super) stereo: bool,
    pub(super) draw_past_near_plane: bool,
    pub(super) distance_scale: f32,
    pub(super) seconds: f32,
    pub(super) cars: Vec<Car>,
    pub(super) objects: Vec<Object>,
    /// What stands in the fields the shader is not to read.
    pub(super) noise: u32,
}

impl Scene {
    pub(super) fn new(covers: &[Cuboid], objects: Vec<Object>) -> Scene {
        Scene {
            covers: covers.to_vec(),
            before: AT_ORIGIN,
            now: AT_ORIGIN,
            stereo: false,
            draw_past_near_plane: false,
            distance_scale: 1.0,
            seconds: 100.0,
            cars: Vec::new(),
            objects,
            noise: 0,
        }
    }
}

/// One instance the shader keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Kept {
    pub(super) object: usize,
    pub(super) level: usize,
    pub(super) instance: usize,
    /// How much of it is shown, out of 63.
    pub(super) shown: u32,
    pub(super) facing: u32,
}

/// What a run answered, the kept instances in order.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Answer {
    pub(super) kept: Vec<Kept>,
    pub(super) counters: Vec<u32>,
}

/// A culling shader ready to run on a scene.
pub(super) struct Culling(Program);

impl Culling {
    pub(super) fn new(shader: &[u8]) -> Culling {
        Culling(Program::new(shader, LAYOUT).unwrap())
    }

    pub(super) fn run(&self, scene: &Scene) -> Answer {
        let laid = Laid::out(scene);
        let levels = depth_levels(scene);
        let outputs = [
            laid.room * 8,
            scene.objects.len() * LEVELS_OF_DETAIL * 4,
            (COUNTER_SLOT + 1) * COUNTERS * 4,
        ];
        let written = self
            .0
            .run(
                u32::try_from(laid.batches.len()).unwrap(),
                Inputs {
                    constants: &bytes(&constants(scene)),
                    buffers: &[
                        &bytes(&laid.objects),
                        &bytes(&laid.instances),
                        &bytes(&laid.batches),
                        &bytes(&laid.level_offsets),
                        &bytes(&cars(scene)),
                    ],
                    texture: Texture {
                        width: WIDTH.into(),
                        height: HEIGHT.into(),
                        levels: &levels,
                    },
                    outputs: &outputs,
                },
            )
            .unwrap();
        laid.read(
            scene,
            &words(&written[0]),
            &words(&written[1]),
            &words(&written[2]),
        )
    }
}

/// The scene's objects and instances as the game's buffers hold them.
struct Laid {
    objects: Vec<u32>,
    instances: Vec<u32>,
    batches: Vec<u32>,
    level_offsets: Vec<u32>,
    first_instance: Vec<usize>,
    first_output: Vec<usize>,
    room: usize,
}

impl Laid {
    fn out(scene: &Scene) -> Laid {
        let mut laid = Laid {
            objects: Vec::new(),
            instances: vec![0; scene.objects.len() * INSTANCE_WORDS],
            batches: Vec::new(),
            level_offsets: Vec::new(),
            first_instance: Vec::new(),
            first_output: Vec::new(),
            room: 0,
        };
        for (index, object) in scene.objects.iter().enumerate() {
            let count = object.instances.len();
            let first = laid.instances.len() / INSTANCE_WORDS;
            laid.instances[index * INSTANCE_WORDS + 2] = word(first);
            laid.instances[index * INSTANCE_WORDS + 3] = word(count);
            laid.first_instance.push(first);
            laid.first_output.push(laid.room);
            laid.instances
                .extend(object.instances.iter().flat_map(instance_words));
            let words = object_words(object, index, laid.room, scene.noise);
            laid.objects.extend(words);
            for level in 0..LEVELS_OF_DETAIL {
                laid.level_offsets.push(word(level * count));
            }
            for level in 0..object.levels.len() {
                for batch in 0..count.div_ceil(BATCH) {
                    laid.batches
                        .push(word((index << 15) | (level << 12) | batch));
                }
            }
            laid.room += object.levels.len() * count;
        }
        laid
    }

    fn read(&self, scene: &Scene, drawn: &[u32], per_level: &[u32], counters: &[u32]) -> Answer {
        let mut kept = Vec::new();
        for (index, object) in scene.objects.iter().enumerate() {
            for level in 0..object.levels.len() {
                let count = per_level[index * LEVELS_OF_DETAIL + level] as usize;
                let first = self.first_output[index] + level * object.instances.len();
                kept.extend(
                    drawn[first * 2..(first + count) * 2]
                        .chunks(2)
                        .map(|entry| Kept {
                            object: index,
                            level,
                            instance: (entry[0] >> 8) as usize - self.first_instance[index],
                            shown: (entry[0] & 255) >> 2,
                            facing: entry[1],
                        }),
                );
            }
        }
        kept.sort_unstable();
        Answer {
            kept,
            counters: counters.to_vec(),
        }
    }
}

fn object_words(object: &Object, header: usize, first_output: usize, noise: u32) -> Vec<u32> {
    let [low_x, low_y, low_z] = object.bounds.low.map(f32::to_bits);
    let [high_x, high_y, high_z] = object.bounds.high.map(f32::to_bits);
    let mut words = vec![
        low_x,
        low_y,
        low_z,
        object.fade_out_over.to_bits(),
        high_x,
        high_y,
        high_z,
        object.drawn_to.to_bits(),
        word(object.levels.len()),
        word(header),
        word(first_output),
        noise,
        u32::from(object.may_be_hidden),
        noise,
        noise,
        object.facing,
    ];
    let levels = |value: fn(&Level) -> u16| {
        let mut halves = object.levels.iter().map(value).collect::<Vec<_>>();
        halves.resize(LEVELS_OF_DETAIL, 0);
        halves
            .chunks(2)
            .map(|pair| u32::from(pair[0]) | u32::from(pair[1]) << 16)
            .collect::<Vec<_>>()
    };
    words.extend(levels(|level| half(level.from)));
    words.extend(levels(|level| half(level.fades_over)));
    words.extend(levels(|level| level.density));
    words.extend([noise; 10]);
    words.extend([
        object.appeared_at.to_bits(),
        object.appears_over.to_bits(),
        noise,
        u32::from(half(object.gone_beside_cars)) | u32::from(half(object.fades_beside_cars)) << 16,
        u32::from(object.tinted),
    ]);
    words
}

fn instance_words(instance: &Instance) -> [u32; INSTANCE_WORDS] {
    let pair = |high: f32, low: f32| u32::from(half(high)) << 16 | u32::from(half(low));
    let [x, y, z] = instance.at.map(f32::to_bits);
    let [turn_x, turn_y, turn_z, turn_w] = instance.turn;
    let [scale_x, scale_y, scale_z] = instance.scale;
    [
        x,
        y,
        z,
        u32::from(instance.alpha) << 24,
        pair(turn_x, turn_y),
        pair(turn_z, turn_w),
        pair(scale_x, scale_y),
        u32::from(half(scale_z)) << 16 | u32::from(instance.density),
    ]
}

fn constants(scene: &Scene) -> Vec<u32> {
    let mut words: Vec<u32> = view(scene.now, scene.now)
        .concat()
        .iter()
        .map(|v| v.to_bits())
        .collect();
    words.extend([0.0, 0.0, 0.0, scene.distance_scale].map(f32::to_bits));
    words.extend([scene.noise, scene.noise, 0, word(COUNTER_SLOT)]);
    words.extend([
        u32::from(scene.draw_past_near_plane),
        0,
        WIDTH.into(),
        HEIGHT.into(),
    ]);
    words.extend(
        view(scene.before, scene.now)
            .concat()
            .iter()
            .map(|v| v.to_bits()),
    );
    words.extend(scene.now.at.map(|v| (-v).to_bits()));
    words.extend([
        0,
        scene.seconds.to_bits(),
        u32::from(scene.stereo),
        scene.noise,
        0,
    ]);
    words.extend([word(scene.cars.len()), 0]);
    words
}

fn cars(scene: &Scene) -> Vec<u32> {
    let mut words = Vec::new();
    for car in &scene.cars {
        let (right, forward) = facing(car.degrees);
        let radius = car.half.iter().map(|v| v * v).sum::<f32>().sqrt();
        let rows = [
            (car.centre, radius),
            (right, car.half[0]),
            ([0.0, 1.0, 0.0], car.half[1]),
            (forward, car.half[2]),
        ];
        for ([x, y, z], last) in rows {
            words.extend([x, y, z, last].map(f32::to_bits));
        }
    }
    // the shader's buffer is bound even where no car is near
    words.resize(words.len().max(16), 0);
    words
}

fn facing(degrees: f32) -> (Point, Point) {
    let (sine, cosine) = degrees.to_radians().sin_cos();
    ([cosine, 0.0, -sine], [sine, 0.0, cosine])
}

fn dot(a: Point, b: Point) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn minus(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// The camera's view as a matrix that takes a place relative to `origin` as
/// a row vector.
fn view(camera: Camera, origin: Camera) -> [[f32; 4]; 4] {
    let (right, forward) = facing(camera.degrees);
    let from = minus(camera.at, origin.at);
    let row = |[x, y, z, one]: [f32; 4]| {
        let across = right[0] * x + right[2] * z - dot(right, from) * one;
        let up = TALLER * (y - from[1] * one);
        let ahead = forward[0] * x + forward[2] * z - dot(forward, from) * one;
        [
            across + shift(camera, WIDTH) * ahead,
            up + shift(camera, HEIGHT) * ahead,
            DEPTH_AT_FAR * ahead + DEPTH_BY_INVERSE * one,
            ahead,
        ]
    };
    [
        row([1.0, 0.0, 0.0, 0.0]),
        row([0.0, 1.0, 0.0, 0.0]),
        row([0.0, 0.0, 1.0, 0.0]),
        row([0.0, 0.0, 0.0, 1.0]),
    ]
}

/// How far the picture is shifted, where its width or height reaches from -1
/// to 1.
fn shift(camera: Camera, pixels: u16) -> f32 {
    camera.shifted_pixels * 2.0 / f32::from(pixels)
}

/// The depth of the covers as the camera saw them a frame ago, and its
/// coarser levels, each texel the farthest of the four below it.
fn depth_levels(scene: &Scene) -> Vec<Vec<f32>> {
    let (right, forward) = facing(scene.before.degrees);
    let mut finest = Vec::new();
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let middle =
                |pixel: u16, pixels: u16| (f32::from(pixel) + 0.5) / f32::from(pixels) * 2.0 - 1.0;
            let across = middle(x, WIDTH) - shift(scene.before, WIDTH);
            let up = (-middle(y, HEIGHT) - shift(scene.before, HEIGHT)) / TALLER;
            let ray = [
                forward[0] + right[0] * across,
                up,
                forward[2] + right[2] * across,
            ];
            let nearest = scene
                .covers
                .iter()
                .filter_map(|cover| meets(scene.before.at, ray, cover))
                .fold(FAR_PLANE, f32::min);
            // the empty sky keeps the zero the depth is cleared to
            finest.push((DEPTH_AT_FAR + DEPTH_BY_INVERSE / nearest).max(0.0));
        }
    }
    let mut levels = vec![finest];
    let (mut width, mut height) = (usize::from(WIDTH), usize::from(HEIGHT));
    while width > 1 || height > 1 {
        let finer = &levels[levels.len() - 1];
        let (wide, high) = ((width / 2).max(1), (height / 2).max(1));
        let mut coarser = Vec::with_capacity(wide * high);
        for y in 0..high {
            for x in 0..wide {
                let columns = [x * 2, (x * 2 + 1).min(width - 1)];
                let rows = [y * 2, (y * 2 + 1).min(height - 1)];
                let four = rows
                    .iter()
                    .flat_map(|row| columns.map(|column| finer[row * width + column]));
                coarser.push(four.fold(f32::INFINITY, f32::min));
            }
        }
        levels.push(coarser);
        (width, height) = (wide, high);
    }
    levels
}

/// How far along the ray the cover begins, in lengths of the ray.
fn meets(from: Point, ray: Point, cover: &Cuboid) -> Option<f32> {
    let mut enters = NEAR_PLANE;
    let mut leaves = f32::INFINITY;
    for axis in 0..3 {
        let low = (cover.low[axis] - from[axis]) / ray[axis];
        let high = (cover.high[axis] - from[axis]) / ray[axis];
        enters = enters.max(low.min(high));
        leaves = leaves.min(low.max(high));
    }
    (enters < leaves).then_some(enters)
}

/// The value as a half, for the plain values the tests use, rounded down
/// where it has more digits than a half holds.
pub(super) fn half(value: f32) -> u16 {
    let bits = value.to_bits();
    let sign = (bits >> 16) & 0x8000;
    let exponent = (bits >> 23) & 0xFF;
    // below the smallest normal half is as good as nothing here
    let magnitude = if exponent < 113 {
        0
    } else {
        assert!(exponent < 143, "{value} is too large for a half");
        ((exponent - 112) << 10) | ((bits >> 13) & 0x3FF)
    };
    u16::try_from(sign | magnitude).unwrap()
}

fn word(value: usize) -> u32 {
    u32::try_from(value).unwrap()
}

fn bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|word| word.to_le_bytes()).collect()
}

fn words(bytes: &[u8]) -> Vec<u32> {
    let (words, _) = bytes.as_chunks();
    words.iter().copied().map(u32::from_le_bytes).collect()
}
