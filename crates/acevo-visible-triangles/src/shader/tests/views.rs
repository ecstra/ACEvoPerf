//! The check where the game smooths edges with several samples a pixel, where
//! a view has a part of the depth alone, and where both eyes of a headset are
//! drawn at once.

use super::scene::{Depth, Lies, PICTURE, PLENTY, Shape, Thing, World, checker};
use super::{DRAWN, LEFT_OUT, holds, holds_with, plate, sized};

/// Several screens or eyes share a depth of this size, and this one's picture
/// starts here. The rest has something near all over, or nothing at all.
fn a_part(around: f32) -> Lies {
    Lies {
        at: [640, 37],
        depth: [970, 220],
        around,
    }
}

#[test]
fn with_several_samples_a_triangle_counts_for_each_pixel_it_touches() {
    // at 345.6 m a pixel is 2 m wide, and its middles lie at odd metres
    let own = Shape::of(&[sized([0.0; 3], 0.3)]).standing(&[Thing::at([0.4, 0.4, -345.6])]);
    let far = World::new(Depth::sky(), vec![own]);
    holds("one sample", &far, LEFT_OUT);
    for samples in [2, 4, 8] {
        let own = World {
            samples,
            ..far.clone()
        };
        holds(&format!("{samples} samples"), &own, DRAWN);
        let hidden = World {
            depth: Depth::everywhere(200.0),
            ..own
        };
        holds("behind a wall", &hidden, LEFT_OUT);
    }
}

#[test]
fn a_hole_in_one_sample_of_a_pixel_shows_what_is_behind() {
    // 10 m away the plate covers the pixels 142 to 178 across, 72 to 108 down
    let behind = |samples, holes| World {
        samples,
        holes,
        ..World::new(
            Depth::everywhere(5.0),
            vec![Shape::of(&[plate([0.0, 0.0, -10.0])])],
        )
    };
    let check = &mut checker(PLENTY);
    for samples in [2, 4, 8] {
        holds_with(check, "no hole", &behind(samples, vec![]), LEFT_OUT);
        let beside = behind(samples, vec![[250, 90, 0]]);
        holds_with(check, "beside", &beside, LEFT_OUT);
        for sample in 0..samples as usize {
            let world = behind(samples, vec![[160, 90, sample]]);
            let name = format!("sample {sample} of {samples}");
            holds_with(check, &name, &world, DRAWN);
        }
    }
}

#[test]
fn a_view_is_checked_by_its_own_part_of_the_depth() {
    let [right, bottom] = PICTURE.map(|side| side as usize - 1);
    let wall = Depth::everywhere(5.0);
    // the first and the last pixel of the picture, seen from 10 m away
    let corners = [
        ([-9.2, 5.1], [0, 0]),
        ([9.2, 5.1], [right, 0]),
        ([-9.2, -5.1], [0, bottom]),
        ([9.2, -5.1], [right, bottom]),
    ];
    let check = &mut checker(PLENTY);
    for samples in [1, 4] {
        for around in [0.0, 1.0] {
            for ([x, y], [across, down]) in corners {
                let world = World {
                    samples,
                    lies: Some(a_part(around)),
                    ..World::new(wall.clone(), vec![Shape::of(&[plate([x, y, -10.0])])])
                };
                holds_with(check, "behind the wall", &world, LEFT_OUT);
                let seen = World {
                    depth: wall.clone().hole(across, down),
                    ..world
                };
                let name = format!("through {across}, {down}");
                holds_with(check, &name, &seen, DRAWN);
            }
        }
    }
}

#[test]
fn both_eyes_at_once_draw_what_either_of_them_sees() {
    let wall = || Depth::everywhere(5.0);
    let world = |x: f32, left, right| World {
        right: Some(right),
        ..World::new(left, vec![Shape::of(&[plate([x, 0.0, -10.0])])])
    };
    let cases = [
        ("hidden from both", 0.0, wall(), wall(), LEFT_OUT),
        ("seen by the left", 0.0, Depth::sky(), wall(), DRAWN),
        ("seen by the right", 0.0, wall(), Depth::sky(), DRAWN),
        // the left eye has its middle at 160 across, the right one at 137
        (
            "through a hole for the left",
            0.0,
            wall().hole(170, 90),
            wall(),
            DRAWN,
        ),
        (
            "through a hole for the right",
            0.0,
            wall(),
            wall().hole(130, 90),
            DRAWN,
        ),
        (
            "past a hole for the left",
            0.0,
            wall().hole(100, 90),
            wall(),
            LEFT_OUT,
        ),
        (
            "past a hole for the right",
            0.0,
            wall(),
            wall().hole(200, 90),
            LEFT_OUT,
        ),
        // the left picture ends at 9.26 m to each side, the right one at -7.93 and 10.59
        (
            "in the right picture alone",
            11.0,
            Depth::sky(),
            Depth::sky(),
            DRAWN,
        ),
        ("there, and hidden", 11.0, Depth::sky(), wall(), LEFT_OUT),
        (
            "in the left picture alone",
            -9.6,
            Depth::sky(),
            wall(),
            DRAWN,
        ),
        ("there, and hidden", -9.6, wall(), Depth::sky(), LEFT_OUT),
        ("beside both", 13.0, Depth::sky(), Depth::sky(), LEFT_OUT),
    ];
    let check = &mut checker(PLENTY);
    for (name, x, left, right, drawn) in cases {
        holds_with(check, name, &world(x, left.clone(), right.clone()), drawn);
        // in the lower part of a larger depth, and with smoothed edges
        let lower = World {
            samples: 2,
            lies: Some(Lies {
                at: [0, 200],
                depth: [640, 400],
                around: 1.0,
            }),
            ..world(x, left, right)
        };
        holds_with(check, &format!("{name}, below"), &lower, drawn);
    }
}

#[test]
fn both_eyes_at_once_have_each_thing_looked_at_once() {
    // three things in a row behind a wall that ends between them
    let things = [-3.0, 0.0, 3.0].map(|x| Thing::at([x, 0.0, -10.0]));
    let half = || Depth::sky().wall([0, 192], [0, 180], 5.0);
    let world = World {
        right: Some(half()),
        ..World::new(
            half(),
            vec![Shape::of(&[plate([0.0; 3])]).standing(&things)],
        )
    };
    let mut checker = checker(PLENTY);
    let told: Vec<_> = (0..5)
        .filter_map(|_| {
            let (drawn, totals) = world.run(&mut checker);
            assert_eq!(drawn[0].kept, [(2, 0)]);
            assert_eq!((drawn[0].whole, drawn[0].main_whole), (0, 0));
            totals
        })
        .collect();
    // the fifth frame hears of the first
    let [first] = told[..] else {
        panic!("{} frames were told of", told.len());
    };
    assert_eq!((first.looked_at, first.alone), (3, 0));
    assert!(!first.undone);
}
