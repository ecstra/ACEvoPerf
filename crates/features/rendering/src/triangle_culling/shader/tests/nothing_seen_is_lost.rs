//! The one thing the check must never do. A thousand random triangles are
//! drawn pixel by pixel here, and every one with a pixel in view has to be
//! among those the check keeps, wherever the wind has moved it and whatever
//! the frame before looked like.

use rendering::triangle_culling::hook::Room;

use super::scene::{
    Alone, Depth, Lies, PICTURE, Point, Shape, Triangle, WIND_ENDS, World, checker, pixel, rows,
};

/// Numbers that look random and are the same in every run.
pub(super) struct Dice(pub(super) u64);

impl Dice {
    /// Any of the 65,536 smallest numbers.
    fn next(&mut self) -> u16 {
        self.0 = self
            .0
            .wrapping_mul(0x5851_F42D_4C95_7F2D)
            .wrapping_add(0x1405_7B7E_F767_814F);
        (self.0 >> 48) as u16
    }

    pub(super) fn below(&mut self, most: u16) -> usize {
        usize::from(self.next() % most)
    }

    /// One from 0 to 1.
    pub(super) fn roll(&mut self) -> f32 {
        f32::from(self.next()) / 65_536.0
    }

    pub(super) fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.roll()
    }

    /// A place up to this far from the middle, each way.
    pub(super) fn offset(&mut self, far: f32) -> Point {
        [(); 3].map(|()| self.between(-far, far))
    }
}

pub(super) fn add(a: Point, b: Point) -> Point {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// Where the corner of a model stands whose place is this.
fn stands(place: &[[f32; 4]; 3], [x, y, z]: Point) -> Point {
    place.map(|[a, b, c, at]| a * x + b * y + c * z + at)
}

/// Where the samples of a pixel lie, from its corner on, as Direct3D has them.
fn samples_of(world: &World) -> &'static [[f64; 2]] {
    match world.samples {
        1 => &[[0.5, 0.5]],
        4 => &[
            [0.375, 0.125],
            [0.875, 0.375],
            [0.125, 0.625],
            [0.625, 0.875],
        ],
        other => panic!("nobody wrote down where {other} samples lie"),
    }
}

/// Whether a sample of the triangle lies in front of what the depth of an eye
/// has.
fn is_seen(corners: Triangle, world: &World) -> bool {
    if corners.iter().all(|corner| corner[2] > 0.0) {
        return false;
    }
    if corners.iter().any(|corner| corner[2] > -0.05) {
        // it reaches past the camera, and the check draws such a one always
        return true;
    }
    (0..world.eyes().len()).any(|eye| {
        let mut samples = samples_of(world).iter().enumerate();
        samples.any(|sample| is_seen_at(sample, eye, corners, world))
    })
}

/// The same for one sample of all pixels of an eye.
fn is_seen_at(
    (sample, lies): (usize, &[f64; 2]),
    eye: usize,
    corners: Triangle,
    world: &World,
) -> bool {
    let [a, b, c] = corners.map(|corner| pixel(eye, corner).map(f64::from));
    let side = |from: [f64; 2], to: [f64; 2], at: [f64; 2]| {
        (to[0] - from[0]) * (at[1] - from[1]) - (to[1] - from[1]) * (at[0] - from[0])
    };
    let all = side(a, b, c);
    if all.abs() < 1e-9 {
        return false;
    }
    let near = corners.map(|corner| 1.0 / f64::from(-corner[2]));
    // the samples of the pixels between its ends
    let between = |axis: usize| {
        let own = [a[axis], b[axis], c[axis]];
        let low = own.into_iter().fold(f64::MAX, f64::min);
        let high = own.into_iter().fold(f64::MIN, f64::max);
        (0..PICTURE[axis])
            .map(move |pixel| f64::from(pixel) + lies[axis])
            .enumerate()
            .filter(move |&(_, own)| low <= own && own <= high)
    };
    between(1).any(|(row, y)| {
        between(0).any(|(column, x)| {
            let at = [x, y];
            let part = [side(b, c, at), side(c, a, at), side(a, b, at)].map(|part| part / all);
            if part.iter().any(|&part| part < 0.0) {
                return false;
            }
            let near: f64 = part.iter().zip(near).map(|(part, near)| part * near).sum();
            let depth = world.depth_of(eye, [column, row, sample]);
            0.1 * near - 1e-5 >= f64::from(depth)
        })
    })
}

/// Walls of all sizes in front of the sky.
pub(super) fn walls(dice: &mut Dice) -> Depth {
    let mut depth = Depth::sky();
    for _ in 0..25 {
        let (across, down) = (dice.below(300), dice.below(170));
        let size = 3 + dice.below(147);
        let ends = [(across + size).min(320), (down + size).min(180)];
        let distance = dice.between(2.0, 60.0);
        depth = depth.wall([across, ends[0]], [down, ends[1]], distance);
    }
    depth
}

/// A world of walls with triangles of all sizes around them.
fn world(dice: &mut Dice) -> World {
    let depth = walls(dice);
    let triangles: Vec<Triangle> = (0..1_000)
        .map(|_| {
            let away = dice.between(0.5, 80.0);
            let wide = away * 1.1;
            let middle = [
                dice.between(-wide, wide),
                dice.between(-wide, wide) * 0.6,
                -away,
            ];
            let size = dice.roll().powi(3) * 4.0;
            [(); 3].map(|()| add(middle, dice.offset(size)))
        })
        .collect();
    World {
        wind: dice.between(0.0, 2.0),
        gusts: dice.roll(),
        ..World::new(depth, vec![Shape::of(&triangles)])
    }
}

/// Runs so many worlds, each changed first, and fails where one loses a
/// triangle that is in view.
fn loses_nothing(rounds: usize, change: impl Fn(usize, &mut Dice, &mut World)) {
    let mut dice = Dice(20_251_225);
    let mut checker = checker(Room {
        draws: 1,
        commands: 160,
        words: 3_000,
        masks: 32,
    });
    let (mut seen, mut left_out) = (0, 0);
    let (mut guessed, mut added) = (0, 0);
    for round in 0..rounds {
        let mut world = world(&mut dice);
        change(round, &mut dice, &mut world);
        // the frame before had other walls, none, or one that hides all, and another camera
        let before = match round % 4 {
            0 => Depth::sky(),
            1 => Depth::everywhere(0.2),
            _ => walls(&mut dice),
        };
        let moved = dice.offset(3.0);
        // the thing stands beyond the wind in half of the rounds, so it does not sway
        let still = round % 8 >= 4 && world.shapes[0].alone.is_none();
        if still {
            let away = [0.0, 0.0, -WIND_ENDS - 1.0];
            world.shapes[0].things[0].at = away;
            for corner in world.shapes[0].triangles.as_flattened_mut() {
                *corner = add(*corner, [0.0, 0.0, WIND_ENDS + 1.0]);
            }
        }
        let sway = (0.75 * world.wind * (1.0 + 2.0 * world.gusts)).max(0.3);
        world.before(before, moved).run(&mut checker);
        let drawn = world.run(&mut checker).0.remove(0);
        assert_eq!((drawn.whole, drawn.main_whole), (0, 0));
        left_out += 1_000 - drawn.kept.len();
        guessed += drawn.guessed.len();
        added += drawn.added.len();
        let shape = &world.shapes[0];
        let place = rows(&shape.things[0]);
        // what stands once never sways
        let still = still || shape.alone.is_some();
        for (number, own) in shape.triangles.iter().enumerate() {
            // the length of a sway this far each way stays below the room
            let far = if still { 0.0 } else { sway / 1.8 };
            let moved = own.map(|corner| add(stands(&place, corner), dice.offset(far)));
            if is_seen(moved, &world) {
                seen += 1;
                assert!(
                    drawn.kept.contains(&(0, number)),
                    "round {round} lost the triangle {number}, {moved:?}"
                );
            }
        }
    }
    // a check that keeps everything or sees nothing would prove nothing
    assert!(seen > 150 * rounds, "{seen} in view");
    assert!(left_out > 250 * rounds, "{left_out} left out");
    assert!(guessed > 100 * rounds, "{guessed} by the guess");
    assert!(added > 100 * rounds, "{added} by the second look");
}

/// A part of a larger depth, with something near all around it or nothing.
pub(super) fn a_part(dice: &mut Dice) -> Lies {
    let at = [dice.below(700), dice.below(200)];
    Lies {
        at: at.map(|side| u32::try_from(side).unwrap()),
        depth: [1_400, 400],
        around: dice.roll().round(),
    }
}

#[test]
fn every_triangle_in_view_is_drawn() {
    loses_nothing(20, |_, _, _| {});
}

#[test]
fn nor_is_one_lost_with_several_samples_a_pixel() {
    loses_nothing(8, |round, dice, world| {
        world.samples = 4;
        world.holes = (0..40)
            .map(|_| [dice.below(320), dice.below(180), dice.below(4)])
            .collect();
        world.lies = (round % 2 == 1).then(|| a_part(dice));
    });
}

#[test]
fn nor_in_a_part_of_the_depth_or_for_both_eyes_at_once() {
    loses_nothing(12, |round, dice, world| {
        world.lies = (round % 4 != 3).then(|| a_part(dice));
        world.right = (round % 3 != 0).then(|| walls(dice));
        world.samples = if round % 2 == 0 { 1 } else { 4 };
    });
}

/// Has the shape stand once, turned any way about its middle and a little
/// larger or smaller, with numbers of either kind.
pub(super) fn stands_once(round: usize, dice: &mut Dice, world: &mut World) {
    let shape = world.shapes.remove(0);
    let middle = [0.0, 0.0, -30.0];
    let mut thing = shape.things[0];
    let turned = [(); 4].map(|()| dice.between(-1.0, 1.0));
    let long = turned.iter().map(|part| part * part).sum::<f32>().sqrt();
    thing.turned = turned.map(|part| part / long);
    thing.size = [(); 3].map(|()| dice.between(0.8, 1.25));
    thing.at = middle;
    // the triangles lie close around its middle, so most stay in view once it is turned
    let mut shape = shape.standing(&[thing]);
    for triangle in &mut shape.triangles {
        let [own, _, _] = *triangle;
        let closer = [0, 1, 2].map(|axis| (own[axis] - middle[axis]) * 0.3 - own[axis]);
        *triangle = triangle.map(|corner| add(corner, closer));
    }
    let numbers = match round % 3 {
        0 => Alone::Short,
        1 => Alone::Wide([0, 3_000]),
        _ => Alone::Wide([75_000, 69_000]),
    };
    world.shapes.push(shape.alone(numbers));
}

#[test]
fn nor_is_one_of_a_house() {
    loses_nothing(12, stands_once);
}

#[test]
fn nor_of_a_house_with_several_samples_or_for_both_eyes() {
    loses_nothing(8, |round, dice, world| {
        stands_once(round, dice, world);
        world.samples = if round % 4 == 0 { 1 } else { 4 };
        world.right = (round % 2 == 0).then(|| walls(dice));
        world.lies = (round % 3 == 0).then(|| a_part(dice));
    });
}
