//! Plants in the wind. Where the game's programs put a corner is worked out
//! here a second time, with twice the digits, as
//! the documentation has it, and the
//! check has to hold a leaf against the depth right there.

use std::f64::consts::TAU;

use super::scene::{CAMERA, Depth, PLENTY, Point, Shape, Thing, Triangle, World, checker, pixel};
use super::{DRAWN, LEFT_OUT, holds_with, plate, sized};
use acevo_hook::software_gpu::triangles::Checker;

/// The game's wind, but for how strong it and its gusts are.
#[derive(Clone, Copy, Debug)]
pub(super) struct Air {
    /// Where it blows to, one long.
    pub(super) towards: Point,
    pub(super) time: f32,
    /// How often gusts come, how far it turns, and how many metres before its
    /// end it starts to fade.
    pub(super) often: f32,
    pub(super) turns: f32,
    pub(super) fades: f32,
}

impl Default for Air {
    fn default() -> Air {
        Air {
            towards: [0.0, 0.0, 1.0],
            time: 0.0,
            often: 0.0,
            turns: 0.0,
            fades: 50.0,
        }
    }
}

/// What the wind does to a material, with the channel of the corner's colour
/// each part goes by, and 4 for none.
#[derive(Clone, Copy, Debug)]
pub(super) struct Bending {
    pub(super) strength: f32,
    pub(super) often: f32,
    pub(super) sways: (i32, f32),
    pub(super) starts: (i32, f32),
    pub(super) flutters: (i32, f32),
    pub(super) stiffness: f32,
    pub(super) by_height: f32,
    pub(super) between: [f32; 2],
}

/// One that goes 1 m with a wind of 1, all of it at once.
const REED: Bending = Bending {
    strength: 1.0,
    often: 1.0,
    sways: (4, 1.0),
    starts: (4, 0.0),
    flutters: (4, 0.0),
    stiffness: 1.0,
    by_height: 0.0,
    between: [0.0, 0.0],
};

impl Bending {
    /// As the game has it on the card.
    pub(super) fn bytes(&self) -> Vec<u8> {
        let [strength, often] = [self.strength, self.often].map(f32::to_le_bytes);
        let mut bytes = [strength, often].concat();
        for (by, much) in [self.sways, self.starts, self.flutters] {
            bytes.extend(by.to_le_bytes());
            bytes.extend(much.to_le_bytes());
        }
        let [from, to] = self.between;
        let rest = [self.stiffness, self.by_height, from, to];
        bytes.extend(rest.into_iter().flat_map(f32::to_le_bytes));
        bytes
    }
}

fn wide(point: Point) -> [f64; 3] {
    point.map(f64::from)
}

/// Where a corner of this shape stands in the wind, told from the camera.
fn bent(world: &World, shape: &Shape, thing: &Thing, corner: Point) -> [f64; 3] {
    let (air, own) = (&world.air, shape.bending.unwrap());
    let [wind, gusts, time] = [world.wind, world.gusts, air.time].map(f64::from);
    let ([ox, oy, oz], at, camera) = (wide(corner), wide(thing.at), wide(CAMERA));
    let [x, z] = [0, 2].map(|axis| at[axis] + camera[axis]);
    let less_turns = |angle: f64| angle - (angle / TAU).floor() * TAU;
    let swing = less_turns(0.379 * x + 0.523 * z);

    // where it blows here, and what is right across that
    let turned = 0.6 * (0.11 * swing + 0.149 * time).sin() + 0.4 * (0.317 * time + 1.9).sin();
    let (s, c) = (f64::from(air.turns) * turned).sin_cos();
    let [dx, dy, dz] = wide(air.towards);
    let along = [dx * c + dz * s, dy * c, dz * c - dx * s];
    let beside = [along[2], -dy * s, -along[0]];

    // the gust that has come this far
    let wave = f64::from(air.often) * time - less_turns(0.045 * (dx * x + dz * z));
    let gust = [(0.5, 1.0, 0.0), (0.3, 2.317, 1.3), (0.2, 0.531, 4.1)]
        .map(|(much, often, later)| 0.5 * much * (often * wave + later).sin());
    let gust = 0.5 + gust.iter().sum::<f64>();
    let gust = gust.clamp(0.0, 1.0).powi(3);
    let far = f64::from(own.strength) * wind * (1.0 + gusts * (2.6 * gust - 0.6));

    // how much of it this corner takes
    let [low, high] = shape.heights.map(f64::from);
    let mut height = ((oy - low) / (high - low).max(0.001)).clamp(0.0, 1.0);
    let [from, to] = own.between.map(f64::from);
    if to > from {
        height = ((height - from) / (to - from)).clamp(0.0, 1.0);
    }
    let away = at.iter().map(|own| own * own).sum::<f64>().sqrt();
    let still_blows = (f64::from(super::WIND_ENDS) - away) / f64::from(air.fades);
    let its_own = (1.0 + f64::from(own.by_height) * (height - 1.0)) * still_blows.clamp(0.0, 1.0);
    let by_colour = |(by, much): (i32, f32)| {
        let channel = usize::try_from(by).ok().filter(|&channel| channel < 4);
        let colour = f64::from(shape.colour[channel.unwrap_or(0)]) / 255.0 / 255.0;
        f64::from(much) * if by == 4 { 1.0 } else { colour }
    };
    let (sways, flutters) = (
        by_colour(own.sways) * its_own,
        by_colour(own.flutters) * its_own,
    );

    let beat = swing + f64::from(own.often) * time + TAU * by_colour(own.starts);
    let beat = beat + (1.0 - f64::from(own.stiffness)) * (0.31 * ox + 0.13 * oy + 0.27 * oz);
    let beat = beat + 2.0 * gust * gusts;
    let forth = sways * (0.55 * beat.sin() + 0.45 * (0.731 * beat + 1.3).sin() + 0.35);
    let across = 0.6 * sways * (1.279 * beat + 2.1).sin();
    let quick = 0.6 * (4.271 * beat).sin() + 0.4 * (6.913 * beat + 1.7).sin();
    let quick = 0.25 * flutters * quick;
    let mut moved = [0, 1, 2].map(|axis| {
        let up = if axis == 1 { 0.8 * quick } else { 0.0 };
        far * (along[axis] * forth + beside[axis] * (across + 0.5 * quick) + up)
    });
    // what leans over stands a little lower
    let leaning = moved[0] * moved[0] + moved[2] * moved[2];
    moved[1] -= 0.5 * leaning;
    let stands = [ox + at[0], oy + at[1], oz + at[2]];
    [0, 1, 2].map(|axis| stands[axis] + moved[axis])
}

/// The corners of the first triangle of a world's one shape in the wind.
fn corners(world: &World) -> [[f64; 3]; 3] {
    let [shape] = &world.shapes[..] else {
        panic!("one shape");
    };
    shape.triangles[0].map(|corner| bent(world, shape, &shape.things[0], corner))
}

/// How far ahead of the camera the nearest of them stands.
fn nearest(world: &World) -> f64 {
    let own = corners(world).into_iter();
    own.map(|[.., z]| -z).fold(f64::MAX, f64::min)
}

/// The pixel in the middle of them, and those two pixels beside, above and
/// below all of it, or farther away where it is too large to be held against
/// each pixel alone.
fn on_it_and_around(world: &World) -> ([usize; 2], [[usize; 2]; 4]) {
    #[expect(clippy::cast_possible_truncation, reason = "places of some metres")]
    let pixels = corners(world).map(|corner| pixel(0, corner.map(|own| own as f32)));
    let ends = |axis: usize| {
        let own = pixels.map(|own| own[axis]);
        [f32::min, f32::max].map(|of| own.into_iter().reduce(of).unwrap())
    };
    let sizes = [0, 1].map(ends).map(|[low, high]| high - low);
    let longest = sizes[0].max(sizes[1]);
    // the blocks a larger one is held against are half as wide as it at most
    let beside = 2.0 + if longest < 4.0 { 0.0 } else { longest / 2.0 };
    let along = |axis: usize| {
        let [low, high] = ends(axis);
        let middle = pixels.iter().map(|own| own[axis]).sum::<f32>() / 3.0;
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "pixels of a picture"
        )]
        [low - beside, middle, high + beside].map(|own| own as usize)
    };
    let ([left, across, right], [top, down, bottom]) = (along(0), along(1));
    let around = [[left, down], [right, down], [across, top], [across, bottom]];
    ([across, down], around)
}

/// Whether the check draws the world's leaf before a wall that is a little
/// farther away than it, and leaves it out behind one that is a little nearer,
/// but for one with a hole where the leaf is and nowhere beside it.
#[track_caller]
fn stands_where_it_should(checker: &mut Checker, name: &str, world: &World) {
    let there = nearest(world);
    // 0.2 percent of the distance is what counts as lying on the wall
    let margin = 0.03 + there * 0.004;
    #[expect(clippy::cast_possible_truncation, reason = "a distance of some metres")]
    let [behind, before] = [there + margin, there - margin].map(|wall| wall as f32);
    let hidden = Depth::everywhere(before);
    let ([across, down], around) = on_it_and_around(world);
    let mut cases = vec![
        ("behind it".to_owned(), Depth::everywhere(behind), DRAWN),
        ("before it".to_owned(), hidden.clone(), LEFT_OUT),
        (
            "with a hole".to_owned(),
            hidden.clone().hole(across, down),
            DRAWN,
        ),
    ];
    for [across, down] in around {
        let hole = format!("with a hole at {across}, {down}");
        cases.push((hole, hidden.clone().hole(across, down), LEFT_OUT));
    }
    for (wall, depth, drawn) in cases {
        let world = World {
            depth,
            ..world.clone()
        };
        holds_with(checker, &format!("{name}, a wall {wall}"), &world, drawn);
    }
}

/// A leaf that faces the camera from 10 m away, 0.2 m wide and high. That is
/// three pixels and a half, so it is held against each of them alone.
fn leaf(bending: Bending) -> Shape {
    let own = Shape {
        bending: Some(bending),
        heights: [-0.1, 0.1],
        ..Shape::of(&[sized([0.0; 3], 0.1)])
    };
    own.standing(&[Thing::at([0.0, 0.0, -10.0])])
}

/// The leaf in a wind of 1 with no gusts, at the 40th second.
fn in_the_wind(shape: Shape) -> World {
    World {
        wind: 1.0,
        air: Air {
            time: 40.0,
            ..Air::default()
        },
        ..World::new(Depth::sky(), vec![shape])
    }
}

#[test]
fn a_leaf_is_held_against_the_depth_where_the_wind_has_it() {
    let own = |change: fn(&mut Bending)| {
        let mut bending = REED;
        change(&mut bending);
        in_the_wind(leaf(bending))
    };
    let toned = |by: i32| {
        let mut world = own(|_| {});
        // each channel has a sway of its own, and 255 of 255 is a 255th of all of it
        world.shapes[0].colour = [20, 160, 60, 250];
        world.shapes[0].bending.as_mut().unwrap().sways = (by, 650.0);
        world
    };
    let mut cases = vec![
        ("no strength", own(|own| own.strength = 0.0)),
        ("twice as strong", own(|own| own.strength = 2.0)),
        ("another beat", own(|own| own.often = 2.3)),
        ("a later start", own(|own| own.starts = (4, 0.4))),
        ("soft", own(|own| own.stiffness = -79.0)),
        ("red", toned(0)),
        ("green", toned(1)),
        ("blue", toned(2)),
        ("alpha", toned(3)),
        ("a channel that is none", toned(7)),
    ];
    let mut aired = |name, change: fn(&mut World)| {
        let mut world = own(|own| own.flutters = (4, 1.0));
        change(&mut world);
        cases.push((name, world));
    };
    aired("only flutters, which goes across the wind", |world| {
        let own = world.shapes[0].bending.as_mut().unwrap();
        (own.sways, own.flutters) = ((4, 0.0), (4, 6.0));
        world.air.towards = [1.0, 0.0, 0.0];
    });
    aired("starts later by its green", |world| {
        world.shapes[0].colour = [0, 160, 0, 0];
        let own = world.shapes[0].bending.as_mut().unwrap();
        own.starts = (1, 150.0);
    });
    aired("flutters by its alpha", |world| {
        world.shapes[0].colour = [0, 0, 0, 200];
        let own = world.shapes[0].bending.as_mut().unwrap();
        (own.sways, own.flutters) = ((4, 0.0), (3, 2_000.0));
        world.air.towards = [1.0, 0.0, 0.0];
    });
    aired("bends at the top", |world| {
        // its highest corner is a fifth of the way up
        world.shapes[0].heights = [-0.1, 0.9];
        let own = world.shapes[0].bending.as_mut().unwrap();
        own.by_height = 0.9;
    });
    aired("bends at the very top", |world| {
        // and here seven tenths, which is half way between the two
        world.shapes[0].heights = [-0.25, 0.25];
        let own = world.shapes[0].bending.as_mut().unwrap();
        (own.by_height, own.between) = (1.0, [0.5, 0.9]);
    });
    aired("from the side", |world| {
        world.air.towards = [1.0, 0.0, 0.0];
    });
    aired("from below", |world| {
        world.air.towards = [0.48, 0.6, 0.64];
    });
    aired("a turning wind", |world| {
        (world.air.turns, world.air.time) = (1.2, 47.0);
    });
    aired("gusts", |world| {
        (world.gusts, world.air.often) = (0.8, 0.7);
    });
    aired("gusts with another wind", |world| {
        (world.gusts, world.air.often, world.wind) = (1.0, 1.9, 0.7);
        world.air.towards = [0.6, 0.0, -0.8];
    });
    aired("half way to the wind's end", |world| {
        world.air.fades = 480.0;
    });
    aired("elsewhere", |world| {
        world.shapes[0].things[0].at = [1.7, -0.6, -9.5];
    });
    let checker = &mut checker(PLENTY);
    let reed = own(|_| {});
    stands_where_it_should(checker, "a reed", &reed);
    for (name, world) in &cases {
        stands_where_it_should(checker, name, world);
        // the walls are 0.07 m from the leaf, so one that stood where the reed does would fail
        let apart = nearest(world) - nearest(&reed);
        assert!(apart.abs() > 0.14, "{name} is {apart} from the reed");
    }
}

/// Numbers that look random and are the same in every run.
fn dice() -> impl FnMut(f32, f32) -> f32 {
    let mut state = 20_261_227_u64;
    move |low, high| {
        state = state
            .wrapping_mul(0x5851_F42D_4C95_7F2D)
            .wrapping_add(0x1405_7B7E_F767_814F);
        let roll = f32::from((state >> 48) as u16) / 65_536.0;
        low + (high - low) * roll
    }
}

#[test]
fn it_is_so_for_any_plant_in_any_wind() {
    let mut roll = dice();
    let checker = &mut checker(PLENTY);
    for round in 0..60 {
        let blows = roll(-3.0, 3.0);
        let bending = Bending {
            strength: roll(0.0, 1.0),
            often: roll(0.0, 3.0),
            sways: (4, roll(0.0, 1.0)),
            starts: (4, roll(0.0, 1.0)),
            flutters: (4, roll(0.0, 2.0)),
            stiffness: roll(-5.0, 6.0),
            by_height: roll(0.0, 1.0),
            between: [roll(0.0, 0.5), roll(0.0, 1.0)],
        };
        let own = leaf(bending);
        let at = Thing::at([roll(-3.0, 3.0), roll(-1.0, 1.0), -roll(9.5, 11.0)]);
        let world = World {
            wind: roll(0.0, 1.5),
            gusts: roll(0.0, 1.0),
            air: Air {
                towards: [blows.sin(), 0.0, blows.cos()],
                time: roll(0.0, 3_000.0),
                often: roll(0.0, 2.0),
                turns: roll(0.0, 1.0),
                fades: roll(20.0, 300.0),
            },
            ..World::new(Depth::sky(), vec![own.standing(&[at])])
        };
        stands_where_it_should(checker, &format!("round {round}"), &world);
    }
}

/// The moment of an hour at which the wind has the leaf of a world farthest
/// along this axis from where it stands, one way or the other, and how far
/// along each.
fn farthest(world: &World, axis: usize) -> (f32, Point) {
    let thing = world.shapes[0].things[0];
    let mut world = world.clone();
    let mut most = (0.0, [0.0_f32; 3]);
    for moment in 0..20_000_u16 {
        let time = f32::from(moment) * 0.17;
        world.air.time = time;
        let [corner, ..] = world.shapes[0].triangles[0];
        let stands = bent(&world, &world.shapes[0], &thing, corner);
        #[expect(clippy::cast_possible_truncation, reason = "a few metres")]
        let far =
            [0, 1, 2].map(|axis| (stands[axis] - f64::from(corner[axis] + thing.at[axis])) as f32);
        // only what comes towards the camera is held against a wall
        if far[axis].abs() > most.1[axis].abs() && (axis != 2 || far[2] > 0.0) {
            most = (time, far);
        }
    }
    most
}

/// A box is around the leaf where it stands, so it has to grow by all the wind
/// may do to it. Each of these leaves goes far by one thing alone. It comes to
/// a wall from behind, or into the picture from above or below.
#[test]
fn a_leaf_is_found_as_far_from_its_box_as_the_wind_takes_it() {
    let still = Bending {
        sways: (4, 0.0),
        ..REED
    };
    let sways = |much| Bending {
        sways: (4, much),
        ..still
    };
    let by_its_foot = Bending {
        by_height: 6.0,
        ..sways(-0.1)
    };
    let by_its_green = Bending {
        sways: (1, 0.35 * 255.0),
        ..still
    };
    let flutters = |flutters| Bending { flutters, ..still };
    // what it is, the wind's gusts, the axis it goes far along and how far away it stands
    let cases = [
        ("sways", sways(0.35), 0.0, (2, 5.0)),
        ("sways the other way", sways(-0.35), 0.0, (2, 5.0)),
        ("leans over far", sways(4.0), 0.0, (1, 50.0)),
        ("sways in gusts", sways(0.2), 1.0, (2, 5.0)),
        ("sways by its foot", by_its_foot, 0.0, (2, 5.0)),
        ("sways by its green", by_its_green, 0.0, (2, 5.0)),
        ("flutters", flutters((4, 1.5)), 0.0, (1, 2.5)),
        (
            "flutters by its alpha",
            flutters((3, -1.5 * 255.0)),
            0.0,
            (1, 2.5),
        ),
    ];
    let plain = &mut checker(PLENTY);
    let boxed = &mut checker(PLENTY).with_boxes(crate::boxes::around);
    for (name, bending, gusts, (axis, away)) in cases {
        // three pixels wide, with its foot at the lowest of its model, and all 64 in one place
        let half = away * 0.0075;
        let shape = Shape {
            before: [0, 0],
            bending: Some(bending),
            heights: [0.0, 100.0],
            ..Shape::of(&[sized([0.0, -half, 0.0], half); 64])
        };
        let mut world = World {
            wind: 1.0,
            gusts,
            air: Air {
                towards: match name {
                    // to the side, so it stays about as far away
                    "leans over far" => [1.0, 0.0, 0.0],
                    // and this one comes nearer in a wind that blows away
                    "sways the other way" => [0.0, 0.0, -1.0],
                    _ => [0.0, 0.0, 1.0],
                },
                often: 1.0,
                ..Air::default()
            },
            ..World::new(
                Depth::sky(),
                vec![shape.standing(&[Thing::at([0.0, 0.0, -away])])],
            )
        };
        let (time, [_, up, nearer]) = farthest(&world, axis);
        let far = [up, nearer][axis - 1];
        assert!(far.abs() > 0.25, "{name} goes {far} m");
        world.air.time = time;
        if axis == 2 {
            world.depth = Depth::everywhere(away - nearer + 0.02);
        } else {
            // the picture ends 90 pixels from its middle, and the wind has all of it just inside
            let edge = 90.0 / 172.8 * (away - nearer);
            let ends = if up < 0.0 { edge } else { 2.0 * half - edge };
            world.shapes[0].things[0].at[1] = ends - up;
        }
        for (boxes, checker) in [("no", &mut *plain), ("its", &mut *boxed)] {
            world.run(checker);
            let kept = world.run(checker).0[0].kept.len();
            assert_eq!(kept, 64, "{name} by {far} m with {boxes} boxes");
        }
    }
}

#[test]
fn both_eyes_and_several_samples_see_a_leaf_where_the_wind_has_it() {
    let calm = in_the_wind(leaf(Bending {
        strength: 1.5,
        ..REED
    }));
    let checker = &mut checker(PLENTY);
    let there = nearest(&calm);
    #[expect(clippy::cast_possible_truncation, reason = "a distance of some metres")]
    let [behind, before] = [there + 0.07, there - 0.07].map(|wall| wall as f32);
    for samples in [1, 4] {
        for (left, right, drawn) in [
            (before, before, LEFT_OUT),
            (behind, before, DRAWN),
            (before, behind, DRAWN),
        ] {
            let world = World {
                samples,
                depth: Depth::everywhere(left),
                right: Some(Depth::everywhere(right)),
                ..calm.clone()
            };
            let name = format!("{samples} samples, {left} and {right}");
            holds_with(checker, &name, &world, drawn);
        }
    }
}

#[test]
fn a_plant_the_check_knows_the_wind_of_has_no_room_beside_its_place() {
    // a wall 0.1 m before a plate hides it only where nothing can bring it forward
    let own = |bending| Shape {
        bending,
        ..Shape::of(&[plate([0.0, 0.0, -10.1])])
    };
    let world = |bending| World::new(Depth::everywhere(10.0), vec![own(bending)]);
    let checker = &mut checker(PLENTY);
    holds_with(checker, "nobody knows", &world(None), DRAWN);
    holds_with(checker, "a calm day", &world(Some(REED)), LEFT_OUT);
}

/// A sliver 6 m long and as wide as this, 10 m away, from the lower left to
/// the upper right.
fn sliver(wide: f32) -> Triangle {
    let [x, y] = [-3.0, -2.0];
    [
        [x, y, -10.0],
        [-x, -y, -10.0],
        [-x - wide * 0.55, -y + wide * 0.83, -10.0],
    ]
}

#[test]
fn a_sliver_shows_only_through_the_pixels_it_covers() {
    let still = Bending {
        strength: 0.0,
        ..REED
    };
    let own = |wide, depth| {
        let shape = Shape {
            bending: Some(still),
            ..Shape::of(&[sliver(wide)])
        };
        World::new(depth, vec![shape])
    };
    let wall = || Depth::everywhere(5.0);
    let checker = &mut checker(PLENTY);
    // 10 m away a metre is 17.28 pixels, so its middle is the pixel 160 across and 90 down
    holds_with(checker, "no hole", &own(0.5, wall()), LEFT_OUT);
    holds_with(checker, "on it", &own(0.5, wall().hole(180, 74)), DRAWN);
    // both lie in the box around it, and neither on it
    holds_with(checker, "above", &own(0.5, wall().hole(130, 60)), LEFT_OUT);
    holds_with(checker, "below", &own(0.5, wall().hole(190, 115)), LEFT_OUT);
}
