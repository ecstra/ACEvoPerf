//! A frame as the game hands it to the card, made of plain things. The camera
//! stands somewhere in the world and looks along -z, x to the right and y up,
//! and every place here is told from it in metres.

use acevo_hook::software_gpu::triangles::{Checker, DEPTH_TEXTURE, Left, Model, OwnCommand, Scene};
use acevo_hook::visible_triangles::{Room, Totals};

use super::CHECK;

pub(super) type Point = [f32; 3];
pub(super) type Triangle = [Point; 3];

/// The picture. A metre at 10 m is 17.28 pixels in it, both ways.
pub(super) const PICTURE: [u32; 2] = [320, 180];
const WIDE: usize = PICTURE[0] as usize;
const HIGH: usize = PICTURE[1] as usize;
const MIDDLE: [f32; 2] = [160.0, 90.0];
const PIXELS_AT_ONE_METRE: f32 = 172.8;

/// Where the game's wind ends.
pub(super) const WIND_ENDS: f32 = 250.0;

const CAMERA: Point = [1_000.0, 50.0, -2_000.0];

/// How the game's projection makes a depth of a distance, the nearest the
/// largest.
pub(super) fn depth_at(distance: f32) -> f32 {
    0.1 / distance - 1e-5
}

/// Where a point lies in the picture, in pixels.
pub(super) fn pixel([x, y, z]: Point) -> [f32; 2] {
    let scale = PIXELS_AT_ONE_METRE / -z;
    [MIDDLE[0] + x * scale, MIDDLE[1] - y * scale]
}

/// What the depth passes drew.
#[derive(Clone)]
pub(super) struct Depth(Vec<f32>);

impl Depth {
    pub(super) fn sky() -> Depth {
        Depth(vec![0.0; WIDE * HIGH])
    }

    /// A wall that faces the camera and covers these pixels.
    pub(super) fn wall(mut self, across: [usize; 2], down: [usize; 2], distance: f32) -> Depth {
        for row in &mut self.0.as_chunks_mut::<WIDE>().0[down[0]..down[1]] {
            for texel in &mut row[across[0]..across[1]] {
                *texel = texel.max(depth_at(distance));
            }
        }
        self
    }

    pub(super) fn at(&self, across: usize, down: usize) -> f32 {
        self.0[down * WIDE + across]
    }

    /// A hole of one pixel through all of it.
    pub(super) fn hole(mut self, across: usize, down: usize) -> Depth {
        self.0[down * WIDE + across] = 0.0;
        self
    }

    /// One across the whole picture.
    pub(super) fn everywhere(distance: f32) -> Depth {
        Depth::sky().wall([0, WIDE], [0, HIGH], distance)
    }
}

/// Where a model stands, how it is turned, as a quaternion, and its size.
#[derive(Clone, Copy)]
pub(super) struct Thing {
    pub(super) at: Point,
    pub(super) turned: [f32; 4],
    pub(super) size: Point,
    /// Whether it turns to the camera by itself.
    pub(super) follows: bool,
}

impl Thing {
    pub(super) const fn at(at: Point) -> Thing {
        Thing {
            at,
            turned: [0.0, 0.0, 0.0, 1.0],
            size: [1.0; 3],
            follows: false,
        }
    }
}

pub(super) const HERE: Thing = Thing::at([0.0; 3]);

/// A model and where it stands.
#[derive(Clone)]
pub(super) struct Shape {
    pub(super) triangles: Vec<Triangle>,
    pub(super) things: Vec<Thing>,
    /// The bytes of a corner.
    pub(super) stride: u32,
    /// Whether the main pass draws it for other things than the depth pass,
    /// one more than there are.
    pub(super) parted: bool,
}

impl Shape {
    pub(super) fn of(triangles: &[Triangle]) -> Shape {
        Shape {
            triangles: triangles.to_vec(),
            things: vec![HERE],
            stride: 44,
            parted: false,
        }
    }

    pub(super) fn standing(self, things: &[Thing]) -> Shape {
        Shape {
            things: things.to_vec(),
            ..self
        }
    }
}

/// A frame of the game's.
#[derive(Clone)]
pub(super) struct World {
    /// The depth of the frame before, and of this one so far.
    pub(super) before: Depth,
    pub(super) depth: Depth,
    /// How far the camera has moved since the frame before.
    pub(super) moved: Point,
    pub(super) shapes: Vec<Shape>,
    pub(super) wind: f32,
    pub(super) gusts: f32,
    pub(super) samples: f32,
    pub(super) two_eyes: u32,
    /// The size of the depth of the frame before.
    pub(super) size_before: [u32; 2],
}

/// The commands carry two constants of the game's, which have to come back,
/// one pair in a depth pass and another in the main one.
const CONSTANTS: [[u32; 2]; 2] = [[0xAB, 0xCD], [0xBC, 0xDE]];

/// Entries before a draw's own in the list of things and in the model's
/// corners and indices, as the game has them where models share a buffer.
const THINGS_BEFORE: u32 = 3;
const CORNERS_BEFORE: u32 = 5;
const INDICES_BEFORE: u32 = 6;

/// The things and the list all draws of a frame share.
#[derive(Default)]
struct Shared {
    things: Vec<u8>,
    list: Vec<u8>,
}

impl World {
    /// One whose frame before looked the same.
    pub(super) fn new(depth: Depth, shapes: Vec<Shape>) -> World {
        World {
            before: depth.clone(),
            depth,
            moved: [0.0; 3],
            shapes,
            wind: 0.0,
            gusts: 0.0,
            samples: 1.0,
            two_eyes: 0,
            size_before: PICTURE,
        }
    }

    /// Runs the check of it with plenty of room and answers, for each shape,
    /// what is drawn. The guess goes by levels a frame before has made, so it
    /// is run twice.
    pub(super) fn check(&self) -> Vec<Drawn> {
        let mut checker = checker(PLENTY);
        self.run(&mut checker);
        self.run(&mut checker).0
    }

    pub(super) fn run(&self, checker: &mut Checker) -> (Vec<Drawn>, Option<Totals>) {
        let mut shared = Shared::default();
        let models: Vec<(Model, [u32; 2])> = self
            .shapes
            .iter()
            .map(|shape| model(shape, &mut shared))
            .collect();
        let (models, firsts): (Vec<_>, Vec<_>) = models.into_iter().unzip();
        let texels = [self.size_before[0] * self.size_before[1]].map(|count| count as usize);
        let before: Vec<f32> = self
            .before
            .0
            .iter()
            .copied()
            .cycle()
            .take(texels[0])
            .collect();
        let (left, totals) = checker
            .run(&Scene {
                frame: &self.frame(),
                pass: &self.pass(),
                picture: PICTURE,
                before: (self.size_before, &before),
                so_far: &self.depth.0,
                things: &shared.things,
                list: &shared.list,
                models: &models,
            })
            .unwrap();
        let shapes = self.shapes.iter().zip(firsts);
        let drawn = left
            .iter()
            .zip(shapes)
            .map(|(left, (shape, firsts))| drawn(left, shape, firsts));
        (drawn.collect(), totals)
    }

    fn frame(&self) -> Vec<u8> {
        let mut values = vec![0; 2_048];
        put(&mut values, 252, &[self.wind]);
        put(&mut values, 260, &[self.gusts]);
        put(&mut values, 276, &[WIND_ENDS]);
        values[1_440..1_444].copy_from_slice(&DEPTH_TEXTURE.to_le_bytes());
        values
    }

    fn pass(&self) -> Vec<u8> {
        let mut values = vec![0; 2_048];
        // each matrix lies there column by column
        let view = |[x, y, z]: Point| {
            [
                [1.0, 0.0, 0.0, x],
                [0.0, 1.0, 0.0, y],
                [0.0, 0.0, 1.0, z],
                [0.0, 0.0, 0.0, 1.0],
            ]
        };
        let projection = [
            [1.08, 0.0, 0.0, 0.0],
            [0.0, 1.92, 0.0, 0.0],
            [0.0, 0.0, 1e-5, 0.1],
            [0.0, 0.0, -1.0, 0.0],
        ];
        // what stands still was elsewhere from a camera that has moved
        put(&mut values, 80, view([0.0; 3]).as_flattened());
        put(&mut values, 144, view(self.moved).as_flattened());
        put(&mut values, 208, projection.as_flattened());
        put(&mut values, 336, projection.as_flattened());
        put(&mut values, 528, &CAMERA);
        put(&mut values, 620, &[self.samples]);
        values[2_032..2_036].copy_from_slice(&self.two_eyes.to_le_bytes());
        values
    }
}

fn put(values: &mut [u8], at: usize, floats: &[f32]) {
    for (place, float) in values[at..].as_chunks_mut().0.iter_mut().zip(floats) {
        *place = float.to_le_bytes();
    }
}

/// The game's own model and commands of a shape, its things put behind the
/// ones there, and where each pass's own start in the list.
fn model(shape: &Shape, shared: &mut Shared) -> (Model, [u32; 2]) {
    let stride = shape.stride as usize;
    let mut vertices = vec![0; CORNERS_BEFORE as usize * stride];
    for corner in shape.triangles.as_flattened() {
        let start = vertices.len();
        vertices.resize(start + stride, 0xFF);
        put(&mut vertices, start, corner);
    }
    let corners = u16::try_from(shape.triangles.len() * 3).unwrap();
    // what stands before the model's own part belongs to another one
    let indices = (0..INDICES_BEFORE)
        .map(|_| 9_999)
        .chain(0..corners)
        .collect();
    let mut entries: Vec<[u32; 2]> = Vec::new();
    for thing in &shape.things {
        let number = u32::try_from(shared.things.len() / 32).unwrap();
        // the bits above the lowest three are something else of the game's
        entries.push([number << 8, 0x50 | u32::from(thing.follows)]);
        shared.things.extend(place(thing));
    }
    let mut command = |constants: [u32; 2], entries: &[[u32; 2]]| {
        shared.list.extend(vec![0xFF; THINGS_BEFORE as usize * 8]);
        let first = u32::try_from(shared.list.len() / 8).unwrap();
        let bytes = entries
            .as_flattened()
            .iter()
            .flat_map(|word| word.to_le_bytes());
        shared.list.extend(bytes);
        [
            constants[0],
            constants[1],
            u32::from(corners),
            u32::try_from(entries.len()).unwrap(),
            INDICES_BEFORE,
            CORNERS_BEFORE,
            first,
            0,
        ]
    };
    let in_depth = command(CONSTANTS[0], &entries);
    // the card lists the things of each pass in an order of its own
    entries.reverse();
    if shape.parted {
        entries.push([0, 0x50]);
    }
    let in_main = command(CONSTANTS[1], &entries);
    let own = Model {
        vertices,
        stride: shape.stride,
        indices,
        in_depth,
        in_main,
    };
    (own, [in_depth[6], in_main[6]])
}

/// A thing's 32 bytes, its place in the world, then its turn and its size in
/// halves, two to a word with the first in the upper half.
fn place(thing: &Thing) -> Vec<u8> {
    let at = [0, 1, 2].map(|axis| thing.at[axis] + CAMERA[axis]);
    let pair = |high: f32, low: f32| u32::from(half(high)) << 16 | u32::from(half(low));
    let [x, y, z, w] = thing.turned;
    let [wide, high, deep] = thing.size;
    let words = [pair(x, y), pair(z, w), pair(wide, high), pair(deep, 0.0)];
    let place = at.map(f32::to_le_bytes);
    let words = words.map(u32::to_le_bytes);
    [place.as_flattened(), &[0; 4], words.as_flattened()].concat()
}

/// The nearest half to a number of ordinary size.
fn half(value: f32) -> u16 {
    if value == 0.0 {
        return 0;
    }
    let bits = value.abs().to_bits() + (1 << 12);
    let sign = u16::from(value < 0.0) << 15;
    let own = (bits >> 13).checked_sub((127 - 15) << 10).unwrap();
    sign | u16::try_from(own).unwrap()
}

/// What is drawn of a shape, the thing and the number of each triangle, in
/// order, and how often the game's own draw comes after them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Drawn {
    /// What the guess drew, what the second look added and what both did.
    pub(super) guessed: Vec<(usize, usize)>,
    pub(super) added: Vec<(usize, usize)>,
    pub(super) kept: Vec<(usize, usize)>,
    pub(super) whole: u32,
    pub(super) main_whole: u32,
}

/// Holds the main pass against the depth pass, which has to have the depth of
/// all the main pass draws and draw nothing twice.
fn drawn(left: &Left, shape: &Shape, [in_depth, in_main]: [u32; 2]) -> Drawn {
    let [guessed, added] =
        [&left.guessed, &left.added].map(|own| kept(own, shape, CONSTANTS[0], in_depth));
    let mut all = [guessed.clone(), added.clone()].concat();
    all.sort_unstable();
    let count = all.len();
    all.dedup();
    assert_eq!(all.len(), count, "a triangle was drawn twice");
    if left.main_whole == 0 {
        let main = kept(&left.main, shape, CONSTANTS[1], in_depth);
        assert_eq!(left.whole, 0);
        assert_eq!(main, all, "the main pass draws something else");
    } else {
        // the game's own command has its own things
        assert_ne!(in_depth, in_main);
        assert_eq!((left.main_whole, left.main.len()), (1, 0));
    }
    Drawn {
        guessed,
        added,
        kept: all,
        whole: left.whole,
        main_whole: left.main_whole,
    }
}

fn kept(
    own: &[OwnCommand],
    shape: &Shape,
    constants: [u32; 2],
    first_thing: u32,
) -> Vec<(usize, usize)> {
    let mut kept = Vec::new();
    for (command, corners) in own {
        let [first, second, count, times, _, base, thing, _] = *command;
        assert_eq!([first, second], constants);
        assert_eq!((times, base), (1, CORNERS_BEFORE));
        assert_eq!(count as usize, corners.len());
        let thing = (thing - first_thing) as usize;
        assert!(thing < shape.things.len());
        let (triangles, rest) = corners.as_chunks::<3>();
        assert_eq!(rest, []);
        for &[a, b, c] in triangles {
            assert_eq!((a % 3, b, c), (0, a + 1, a + 2), "a triangle's own corners");
            kept.push((thing, usize::from(a / 3)));
        }
    }
    kept.sort_unstable();
    kept
}

impl Drawn {
    /// Whether the shape is drawn whole in every pass.
    pub(super) fn is_whole(&self) -> bool {
        (self.whole, self.main_whole, self.added.len()) == (1, 1, 0)
    }

    /// Whether exactly these triangles of its one thing are drawn, in every
    /// pass.
    pub(super) fn is_only(&self, triangles: &[usize]) -> bool {
        let own = triangles.iter().map(|&triangle| (0, triangle));
        (self.whole, self.main_whole) == (0, 0) && own.eq(self.kept.iter().copied())
    }
}

pub(super) const PLENTY: Room = Room {
    draws: 8,
    commands: 2_048,
    words: 40_000,
    masks: 4_096,
};

pub(super) fn checker(room: Room) -> Checker {
    Checker::new(&CHECK, room).unwrap()
}
