//! A frame as the game hands it to the card, made of plain things. The camera
//! stands somewhere in the world and looks along -z, x to the right and y up,
//! and every place here is told from it in metres.

use acevo_hook::software_gpu::triangles::{Checker, Left, Model, OwnCommand, Scene};
use acevo_hook::visible_triangles::{Room, Totals};

use super::CHECK;
use super::wind::{Air, Bending};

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

pub(super) const CAMERA: Point = [1_000.0, 50.0, -2_000.0];

/// How the game's projection makes a depth of a distance, the nearest the
/// largest.
pub(super) fn depth_at(distance: f32) -> f32 {
    0.1 / distance - 1e-5
}

/// Where the right eye stands beside the camera, and how much farther left
/// its picture has everything, since a headset's lens is not in the middle.
const RIGHT_EYE: f32 = 0.4;
const RIGHT_SHIFT: f32 = 16.0;

/// Where a point lies in the picture of an eye, in pixels. The first eye is
/// the camera itself.
pub(super) fn pixel(eye: usize, [x, y, z]: Point) -> [f32; 2] {
    let scale = PIXELS_AT_ONE_METRE / -z;
    let (beside, shift) = [(0.0, 0.0), (RIGHT_EYE, RIGHT_SHIFT)][eye];
    [
        MIDDLE[0] - shift + (x - beside) * scale,
        MIDDLE[1] - y * scale,
    ]
}

/// Where the picture of a view starts in the depth its passes draw into, how
/// wide and high that is, and what the depth has all around the picture.
#[derive(Clone, Copy)]
pub(super) struct Lies {
    pub(super) at: [u32; 2],
    pub(super) depth: [u32; 2],
    pub(super) around: f32,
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
    /// Whether its pixels take their samples by the number of a triangle, as
    /// the game's leaves do.
    pub(super) by_number: bool,
    /// What the wind does to it, where one of the game's programs bends it.
    pub(super) bending: Option<Bending>,
    /// The colour of all its corners.
    pub(super) colour: [u8; 4],
    /// The lowest and the highest of the box its model says it stands in.
    pub(super) heights: [f32; 2],
    /// Whether it stands once, so the game draws it by numbers of its own.
    pub(super) alone: Option<Alone>,
    /// The corners and the numbers of others before its own in the buffers.
    pub(super) before: [u32; 2],
}

/// How the list of a thing that stands once numbers its corners.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Alone {
    /// One after the other in 16 bits.
    Short,
    /// In 32 bits, the corners of every second triangle from the first number
    /// on and those of the others from the second, both of them threes.
    Wide([u32; 2]),
}

/// The fewest triangles the check looks at of a thing that stands once.
const FEWEST_ALONE: usize = 512;

/// What fills a small model up to so many, too far away to show from
/// anywhere.
const FAR_AWAY: Triangle = [[1e6, 1e6, 1e6]; 3];

impl Shape {
    /// The same as a thing that stands once.
    pub(super) fn alone(self, numbers: Alone) -> Shape {
        Shape {
            alone: Some(numbers),
            ..self
        }
    }

    /// The number of the first corner of each triangle, the others behind it.
    fn first_corner(&self, triangle: usize) -> u32 {
        let own = u32::try_from(triangle * 3).unwrap();
        match self.alone {
            Some(Alone::Wide(starts)) => starts[triangle % 2] + own,
            Some(Alone::Short) | None => own,
        }
    }

    /// The triangle whose corners start with this number.
    fn triangle_at(&self, corner: u32) -> usize {
        let starts = match self.alone {
            Some(Alone::Wide(starts)) => starts,
            Some(Alone::Short) | None => [0; 2],
        };
        let own = starts.iter().filter_map(|start| {
            let triangle = corner.checked_sub(*start)? as usize / 3;
            (self.first_corner(triangle) == corner).then_some(triangle)
        });
        own.min().expect("a triangle's own first corner")
    }

    pub(super) fn of(triangles: &[Triangle]) -> Shape {
        Shape {
            triangles: triangles.to_vec(),
            things: vec![HERE],
            stride: 44,
            parted: false,
            by_number: false,
            bending: None,
            colour: [0xFF; 4],
            heights: [0.0, 1.0],
            alone: None,
            before: [CORNERS_BEFORE, INDICES_BEFORE],
        }
    }

    /// The numbers before its own, which name corners no model here has, or
    /// where its corners stand first, a triangle with one corner three times.
    fn numbers_before(&self) -> Vec<u32> {
        let [corners, numbers] = self.before;
        let own = if corners == 0 {
            self.first_corner(0)
        } else {
            9_999
        };
        vec![own; numbers as usize]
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
    /// The depth so far.
    pub(super) depth: Depth,
    pub(super) shapes: Vec<Shape>,
    pub(super) wind: f32,
    pub(super) gusts: f32,
    pub(super) air: Air,
    /// The samples of a pixel, and which of them have a hole through all of
    /// the camera's depth, by the pixel across and down and their number.
    pub(super) samples: u32,
    pub(super) holes: Vec<[usize; 3]>,
    /// The depth of the right eye, where both are drawn at once.
    pub(super) right: Option<Depth>,
    /// Where the picture lies, or none where it is all there is.
    pub(super) lies: Option<Lies>,
    /// The number of its first thing on the card.
    pub(super) first_thing: usize,
}

/// The commands carry two constants of the game's, which have to come back,
/// one pair in a depth pass and another in the main one.
const CONSTANTS: [[u32; 2]; 2] = [[0xAB, 0xCD], [0xBC, 0xDE]];

/// Entries before a draw's own in the list of things and in the model's
/// corners and indices, as the game has them where models share a buffer. A
/// shape may have others of the last two.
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
    /// One on a calm day.
    pub(super) fn new(depth: Depth, shapes: Vec<Shape>) -> World {
        World {
            depth,
            shapes,
            wind: 0.0,
            gusts: 0.0,
            air: Air::default(),
            samples: 1,
            holes: Vec::new(),
            right: None,
            lies: None,
            first_thing: 0,
        }
    }

    /// The depth of each eye.
    pub(super) fn eyes(&self) -> Vec<&Depth> {
        [Some(&self.depth), self.right.as_ref()]
            .into_iter()
            .flatten()
            .collect()
    }

    /// The depth of one sample of a pixel in the picture of an eye.
    pub(super) fn depth_of(&self, eye: usize, [across, down, sample]: [usize; 3]) -> f32 {
        if eye == 1 {
            return self.right.as_ref().unwrap().at(across, down);
        }
        if self.holes.contains(&[across, down, sample]) {
            return 0.0;
        }
        self.depth.at(across, down)
    }

    /// The size of the depth, the part of it that is the view's, and all its
    /// numbers.
    fn so_far(&self) -> ([u32; 2], [i32; 4], Vec<f32>) {
        let eyes = self.eyes().len();
        let size = [PICTURE[0] * u32::try_from(eyes).unwrap(), PICTURE[1]];
        let lies = self.lies.unwrap_or(Lies {
            at: [0, 0],
            depth: size,
            around: 0.0,
        });
        let [wide, high] = lies.depth.map(|side| side as usize);
        let [left, top] = lies.at.map(|side| side as usize);
        let samples = self.samples as usize;
        let mut all = vec![lies.around; wide * high * samples];
        let first = |down: usize| ((top + down) * wide + left) * samples;
        for (eye, depth) in self.eyes().into_iter().enumerate() {
            for (down, row) in depth.0.as_chunks::<WIDE>().0.iter().enumerate() {
                let own = &mut all[first(down) + eye * WIDE * samples..][..WIDE * samples];
                for (pixel, &texel) in own.chunks_mut(samples).zip(row) {
                    pixel.fill(texel);
                }
            }
        }
        for &[across, down, sample] in &self.holes {
            all[first(down) + across * samples + sample] = 0.0;
        }
        let end = [lies.at[0] + size[0], lies.at[1] + size[1]];
        let part = [lies.at[0], lies.at[1], end[0], end[1]].map(u32::cast_signed);
        (lies.depth, part, all)
    }

    /// The frame before it, when this was the depth and the camera had yet to
    /// move this far.
    pub(super) fn before(&self, depth: Depth, moved: Point) -> World {
        let mut world = World {
            depth,
            ..self.clone()
        };
        for thing in world.shapes.iter_mut().flat_map(|shape| &mut shape.things) {
            for (own, moved) in thing.at.iter_mut().zip(moved) {
                *own += moved;
            }
        }
        world
    }

    /// Runs the check of it with plenty of room and answers, for each shape,
    /// what is drawn. The guess goes by what a frame before has shown, so it
    /// is run twice.
    pub(super) fn check(&self) -> Vec<Drawn> {
        let mut checker = checker(PLENTY);
        self.run(&mut checker);
        self.run(&mut checker).0
    }

    pub(super) fn run(&self, checker: &mut Checker) -> (Vec<Drawn>, Option<Totals>) {
        let mut shared = Shared {
            things: vec![0; self.first_thing * 32],
            ..Shared::default()
        };
        let eyes = u32::try_from(self.eyes().len()).unwrap();
        let models: Vec<(Model, [u32; 2])> = self
            .shapes
            .iter()
            .map(|shape| match shape.alone {
                // it is the first thing of its draw, and there is no list for the main pass to have another part of
                Some(_) => (model_alone(shape, eyes), [0, 1]),
                None => model(shape, eyes, &mut shared),
            })
            .collect();
        let (models, firsts): (Vec<_>, Vec<_>) = models.into_iter().unzip();
        // the game has things in every world, and Direct3D takes no view of nothing
        for bytes in [&mut shared.things, &mut shared.list] {
            bytes.resize(bytes.len().max(32), 0);
        }
        let (depth, part, so_far) = self.so_far();
        let (left, totals) = checker
            .run(&Scene {
                frame: &self.frame(),
                pass: &pass(),
                depth,
                samples: self.samples,
                part,
                both_eyes: eyes == 2,
                so_far: &so_far,
                things: &shared.things,
                list: &shared.list,
                models: &models,
            })
            .unwrap();
        let shapes = self.shapes.iter().zip(firsts);
        let drawn = left.iter().zip(shapes).map(|(left, (shape, firsts))| {
            let stay = shape.by_number && self.samples > 1;
            let keeps_numbers = |own: &OwnCommand, stay| keeps_numbers(own, shape, stay);
            assert!(
                left.guessed.iter().all(|own| keeps_numbers(own, stay)),
                "a triangle drawn under another number, {left:?}"
            );
            drawn(left, shape, eyes, firsts)
        });
        (drawn.collect(), totals)
    }

    fn frame(&self) -> Vec<u8> {
        let mut values = vec![0; 2_048];
        let air = &self.air;
        put(&mut values, 240, &air.towards);
        put(&mut values, 252, &[self.wind, air.time, self.gusts]);
        // the time of the frame before stands between the turns and the end
        let rest = [air.often, air.turns, 9_999.0, WIND_ENDS, 1.0 / air.fades];
        put(&mut values, 264, &rest);
        values
    }
}

/// The game's own values for a pass, the right eye's among them whether it is
/// drawn or not.
fn pass() -> Vec<u8> {
    let mut values = vec![0; 2_048];
    // each matrix lies there column by column
    let mut view = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let mut projection = [
        [1.08, 0.0, 0.0, 0.0],
        [0.0, 1.92, 0.0, 0.0],
        [0.0, 0.0, 1e-5, 0.1],
        [0.0, 0.0, -1.0, 0.0],
    ];
    put(&mut values, 80, view.as_flattened());
    put(&mut values, 208, projection.as_flattened());
    put(&mut values, 528, &CAMERA);
    view[0][3] = -RIGHT_EYE;
    projection[0][2] = RIGHT_SHIFT / MIDDLE[0];
    put(&mut values, 1_696, view.as_flattened());
    put(&mut values, 1_760, projection.as_flattened());
    values
}

fn put(values: &mut [u8], at: usize, floats: &[f32]) {
    for (place, float) in values[at..].as_chunks_mut().0.iter_mut().zip(floats) {
        *place = float.to_le_bytes();
    }
}

/// The game's own model and commands of a shape, which draw each thing once
/// for every eye, its things put behind the ones there, and where each pass's
/// own start in the list.
fn model(shape: &Shape, eyes: u32, shared: &mut Shared) -> (Model, [u32; 2]) {
    let stride = shape.stride as usize;
    let [corners_before, indices_before] = shape.before;
    let mut vertices = vec![0; corners_before as usize * stride];
    for corner in shape.triangles.as_flattened() {
        let start = vertices.len();
        vertices.resize(start + stride, 0xFF);
        put(&mut vertices, start, corner);
        vertices[start + 20..start + 24].copy_from_slice(&shape.colour);
    }
    let corners = u32::try_from(shape.triangles.len() * 3).unwrap();
    // what stands before the model's own part belongs to another one
    let mut indices = shape.numbers_before();
    indices.extend(0..corners);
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
            corners,
            u32::try_from(entries.len()).unwrap() * eyes,
            indices_before,
            corners_before,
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
    let mut values = vec![0xFF; 192];
    for (place, height) in [164, 180].into_iter().zip(shape.heights) {
        put(&mut values, place, &[height]);
    }
    let own = Model {
        vertices,
        stride: shape.stride,
        indices,
        wide: false,
        in_depth,
        in_main,
        alone: false,
        by_number: shape.by_number,
        values,
        wind: shape.bending.as_ref().map(Bending::bytes),
    };
    (own, [in_depth[6], in_main[6]])
}

/// The model of a shape that stands once and what the game asks for with it,
/// in the places a command has the same.
fn model_alone(shape: &Shape, eyes: u32) -> Model {
    let stride = shape.stride as usize;
    let [thing] = shape.things[..] else {
        panic!("it stands once");
    };
    let mut triangles = shape.triangles.clone();
    triangles.resize(triangles.len().max(FEWEST_ALONE), FAR_AWAY);
    let mut vertices = Vec::new();
    let [corners_before, indices_before] = shape.before;
    let mut indices = shape.numbers_before();
    for (number, triangle) in triangles.iter().enumerate() {
        for (corner, place) in (shape.first_corner(number)..).zip(triangle) {
            let start = (corners_before + corner) as usize * stride;
            vertices.resize(vertices.len().max(start + stride), 0xFF);
            put(&mut vertices, start, place);
            indices.push(corner);
        }
    }
    let corners = u32::try_from(triangles.len() * 3).unwrap();
    let asked = |corners| [0, 0, corners, eyes, indices_before, corners_before, 0, 0];
    // a main pass that draws another part of it has a triangle less
    let less = if shape.parted { 3 } else { 0 };
    let mut values = vec![0xFF; 192];
    for (at, row) in [0, 16, 32].into_iter().zip(rows(&thing)) {
        put(&mut values, at, &row);
    }
    Model {
        vertices,
        stride: shape.stride,
        indices,
        wide: matches!(shape.alone, Some(Alone::Wide(_))),
        in_depth: asked(corners),
        in_main: asked(corners - less),
        alone: true,
        by_number: shape.by_number,
        values,
        wind: None,
    }
}

/// Where a thing stands from the camera as three rows of a matrix, turned and
/// sized first.
pub(super) fn rows(thing: &Thing) -> [[f32; 4]; 3] {
    let [x, y, z, w] = thing.turned;
    let turned = [
        [
            1.0 - 2.0 * (y * y + z * z),
            2.0 * (x * y - w * z),
            2.0 * (w * y + x * z),
        ],
        [
            2.0 * (w * z + x * y),
            1.0 - 2.0 * (x * x + z * z),
            2.0 * (y * z - w * x),
        ],
        [
            2.0 * (x * z - w * y),
            2.0 * (w * x + y * z),
            1.0 - 2.0 * (x * x + y * y),
        ],
    ];
    let [wide, high, deep] = thing.size;
    let mut at = thing.at.into_iter();
    turned.map(|[a, b, c]| [a * wide, b * high, c * deep, at.next().unwrap()])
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
fn drawn(left: &Left, shape: &Shape, eyes: u32, [in_depth, in_main]: [u32; 2]) -> Drawn {
    let kept = |own: &[OwnCommand], constants| kept(own, shape, eyes, constants, in_depth);
    // a plain draw carries no more than itself
    let [of_depth, of_main] = if shape.alone.is_some() {
        [[0; 2]; 2]
    } else {
        CONSTANTS
    };
    let [guessed, added] = [&left.guessed, &left.added].map(|own| kept(own, of_depth));
    let mut all = [guessed.clone(), added.clone()].concat();
    all.sort_unstable();
    let count = all.len();
    all.dedup();
    assert_eq!(all.len(), count, "a triangle was drawn twice");
    if left.main_whole == 0 {
        let main = kept(&left.main, of_main);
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

/// What stands in the place of a triangle that is left out where the others
/// keep their number. It has no area, so the card drops it at once.
const NOTHING: [u16; 3] = [0; 3];

/// The triangles the check looks at together, which a command draws.
const PIECE: usize = 256;

/// Whether each triangle of a command has the number it has in its piece of
/// the model, with nothing in the places between them, or where they need not
/// stay, whether there is no such place.
fn keeps_numbers((command, corners): &OwnCommand, shape: &Shape, stay: bool) -> bool {
    let (triangles, _) = corners.as_chunks::<3>();
    let mut places = triangles.iter().enumerate();
    if !stay {
        return places.all(|(_, own)| *own != NOTHING);
    }
    let from = counted_from(command, shape);
    places.all(|(place, own)| {
        *own == NOTHING || shape.triangle_at(from + u32::from(own[0])) % PIECE == place
    }) && triangles.last().is_some_and(|last| *last != NOTHING)
}

/// The number the check's list of a command counts from, which is nought but
/// where the game's has numbers of 32 bits.
fn counted_from([.., base, _, _]: &[u32; 8], shape: &Shape) -> u32 {
    if matches!(shape.alone, Some(Alone::Wide(_))) {
        base - shape.before[0]
    } else {
        0
    }
}

fn kept(
    own: &[OwnCommand],
    shape: &Shape,
    eyes: u32,
    constants: [u32; 2],
    first_thing: u32,
) -> Vec<(usize, usize)> {
    let mut kept = Vec::new();
    for (command, corners) in own {
        let [first, second, count, times, _, base, thing, _] = *command;
        assert_eq!([first, second], constants);
        let from = counted_from(command, shape);
        let base = base - from;
        assert_eq!((times, base), (eyes, shape.before[0]));
        assert_eq!(count as usize, corners.len());
        let thing = (thing - first_thing) as usize;
        assert!(thing < shape.things.len());
        let (triangles, rest) = corners.as_chunks::<3>();
        assert_eq!(rest, []);
        for &[a, b, c] in triangles.iter().filter(|own| **own != NOTHING) {
            assert_eq!((a % 3, b, c), (0, a + 1, a + 2), "a triangle's own corners");
            kept.push((thing, shape.triangle_at(from + u32::from(a))));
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
