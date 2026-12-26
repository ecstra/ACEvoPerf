//! The one thing the check must never do. A thousand random triangles are
//! drawn pixel by pixel here, and every one with a pixel in view has to be
//! among those the check keeps, wherever the wind has moved it and whatever
//! the frame before looked like.

use super::scene::{Depth, PICTURE, Point, Shape, Triangle, WIND_ENDS, World, checker, pixel};
use acevo_hook::visible_triangles::Room;

/// Numbers that look random and are the same in every run.
struct Dice(u64);

impl Dice {
    /// Any of the 65,536 smallest numbers.
    fn next(&mut self) -> u16 {
        self.0 = self
            .0
            .wrapping_mul(0x5851_F42D_4C95_7F2D)
            .wrapping_add(0x1405_7B7E_F767_814F);
        (self.0 >> 48) as u16
    }

    fn below(&mut self, most: u16) -> usize {
        usize::from(self.next() % most)
    }

    /// One from 0 to 1.
    fn roll(&mut self) -> f32 {
        f32::from(self.next()) / 65_536.0
    }

    fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.roll()
    }

    /// A place up to this far from the middle, each way.
    fn offset(&mut self, far: f32) -> Point {
        [(); 3].map(|()| self.between(-far, far))
    }
}

fn add(a: Point, b: Point) -> Point {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// Whether a pixel of the triangle lies in front of what the depth has.
fn is_seen(corners: Triangle, depth: &Depth) -> bool {
    if corners.iter().all(|corner| corner[2] > 0.0) {
        return false;
    }
    if corners.iter().any(|corner| corner[2] > -0.05) {
        // it reaches past the camera, and the check draws such a one always
        return true;
    }
    let [a, b, c] = corners.map(|corner| pixel(corner).map(f64::from));
    let side = |from: [f64; 2], to: [f64; 2], at: [f64; 2]| {
        (to[0] - from[0]) * (at[1] - from[1]) - (to[1] - from[1]) * (at[0] - from[0])
    };
    let all = side(a, b, c);
    if all.abs() < 1e-9 {
        return false;
    }
    let near = corners.map(|corner| 1.0 / f64::from(-corner[2]));
    // the middles of the pixels between its ends
    let middles = |axis: usize| {
        let own = [a[axis], b[axis], c[axis]];
        let low = own.into_iter().fold(f64::MAX, f64::min);
        let high = own.into_iter().fold(f64::MIN, f64::max);
        (0..PICTURE[axis])
            .map(|pixel| f64::from(pixel) + 0.5)
            .enumerate()
            .filter(move |&(_, middle)| low <= middle && middle <= high)
    };
    middles(1).any(|(row, y)| {
        middles(0).any(|(column, x)| {
            let at = [x, y];
            let part = [side(b, c, at), side(c, a, at), side(a, b, at)].map(|part| part / all);
            if part.iter().any(|&part| part < 0.0) {
                return false;
            }
            let near: f64 = part.iter().zip(near).map(|(part, near)| part * near).sum();
            0.1 * near - 1e-5 >= f64::from(depth.at(column, row))
        })
    })
}

/// Walls of all sizes in front of the sky.
fn walls(dice: &mut Dice) -> Depth {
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

#[test]
fn every_triangle_in_view_is_drawn() {
    let mut dice = Dice(20_251_225);
    let mut checker = checker(Room {
        draws: 1,
        commands: 160,
        words: 3_000,
        masks: 32,
    });
    let (mut seen, mut left_out) = (0, 0);
    let (mut guessed, mut added) = (0, 0);
    for round in 0..20 {
        let mut world = world(&mut dice);
        // the frame before had other walls, none, or one that hides all, and another camera
        let before = match round % 4 {
            0 => Depth::sky(),
            1 => Depth::everywhere(0.2),
            _ => walls(&mut dice),
        };
        let moved = dice.offset(3.0);
        // the thing stands beyond the wind in half of the rounds, so it does not sway
        let still = round % 8 >= 4;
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
        let at = world.shapes[0].things[0].at;
        for (number, own) in world.shapes[0].triangles.iter().enumerate() {
            // the length of a sway this far each way stays below the room
            let far = if still { 0.0 } else { sway / 1.8 };
            let moved = own.map(|corner| add(add(corner, at), dice.offset(far)));
            if is_seen(moved, &world.depth) {
                seen += 1;
                assert!(
                    drawn.kept.contains(&(0, number)),
                    "round {round} lost the triangle {number}, {moved:?}"
                );
            }
        }
    }
    // a check that keeps everything or sees nothing would prove nothing
    assert!(seen > 3_000, "{seen} in view");
    assert!(left_out > 5_000, "{left_out} left out");
    assert!(guessed > 2_000, "{guessed} by the guess");
    assert!(added > 2_000, "{added} by the second look");
}
