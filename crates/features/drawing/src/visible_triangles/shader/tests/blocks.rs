//! The box around each 32 triangles, which goes before them. With the ones the
//! mod makes the check has to keep the very triangles it keeps without any,
//! and made up ones show which triangles each of them speaks for.

use acevo_hook::model_lists::{Around, BLOCK, Model};
use acevo_hook::software_gpu::triangles::Checker;

use super::nothing_seen_is_lost::{Dice, a_part, add, stands_once, walls};
use super::scene::{Alone, Depth, Drawn, HERE, PLENTY, Shape, Thing, Triangle, World, checker};
use super::wind::{Air, Bending};
use super::{all_of_them, many, sized, totals};
use crate::visible_triangles::boxes;

/// One in the middle of the picture, and one far beside it.
const SEEN: Around = [[-0.1, -0.1, -10.1], [0.1, 0.1, -10.0]];
const BESIDE: Around = [[1_000.0, -0.1, -10.1], [1_000.2, 0.1, -10.0]];

/// A check whose models have a box in the picture around these blocks and one
/// beside it around all others, wherever their triangles are.
fn only(open: &'static [usize]) -> Checker {
    checker(PLENTY).with_boxes(|model: &Model<u32>| {
        let blocks = (model.list.len() / 3).div_ceil(BLOCK);
        let own = |block| if open.contains(&block) { SEEN } else { BESIDE };
        Some((0..blocks).map(own).collect())
    })
}

/// A thousand triangles in view, with so many corners and numbers before them.
fn in_view(before: [u32; 2]) -> Shape {
    Shape {
        before,
        ..Shape::of(&many())
    }
}

fn run_twice(world: &World, checker: &mut Checker) -> Vec<Drawn> {
    world.run(checker);
    world.run(checker).0
}

#[test]
fn a_box_speaks_for_its_32_triangles_from_the_start_of_the_list() {
    let sky = |shape| World::new(Depth::sky(), vec![shape]);
    let kinds = [
        None,
        Some(Alone::Short),
        Some(Alone::Wide([90_000, 90_000])),
    ];
    let open: [&[usize]; 5] = [
        &[0],
        &[1, 7, 8],
        &[2, 3, 4, 5, 6, 9, 10],
        &[31, 32, 33, 34],
        &[],
    ];
    for numbers in [0, 3, 6, 93, 96, 99, 288] {
        for open in open {
            let block_of = |triangle: usize| (triangle + numbers / 3) / BLOCK;
            let expected: Vec<usize> = (0..1_000)
                .filter(|&triangle| open.contains(&block_of(triangle)))
                .collect();
            let checker = &mut only(open);
            for alone in kinds {
                let before = [0, u32::try_from(numbers).unwrap()];
                let shape = Shape {
                    alone,
                    ..in_view(before)
                };
                let drawn = run_twice(&sky(shape), checker);
                assert!(
                    drawn[0].is_only(&expected),
                    "{numbers} numbers before, open {open:?}, {alone:?}"
                );
            }
        }
    }
}

#[test]
fn a_box_that_may_not_hold_its_triangles_is_not_asked() {
    let world = |shape| World::new(Depth::sky(), vec![shape]);
    // corners of others before its own, and a part that starts within a triangle
    for before in [[5, 0], [5, 96], [0, 7], [0, 8]] {
        for alone in [None, Some(Alone::Short)] {
            let shape = Shape {
                alone,
                ..in_view(before)
            };
            let drawn = run_twice(&world(shape), &mut only(&[]));
            assert!(drawn[0].is_only(&all_of_them()), "{before:?}, {alone:?}");
        }
    }
    // one that turns to the camera is drawn whole
    let follows = Thing {
        follows: true,
        ..HERE
    };
    let shape = in_view([0, 0]).standing(&[follows]);
    let drawn = run_twice(&world(shape), &mut only(&[]));
    assert!(drawn[0].is_only(&all_of_them()));
}

#[test]
fn every_thing_of_a_model_has_the_same_boxes() {
    let things = [
        [0.0; 3],
        [0.0, 0.0, -20.0],
        [1.0, 0.0, 0.0],
        [-1_000.0, 0.0, 0.0],
    ];
    let shape = in_view([0, 0]).standing(&things.map(Thing::at));
    let world = World::new(Depth::sky(), vec![shape]);
    let checker = &mut only(&[1]);
    let drawn = run_twice(&world, checker);
    // the last has all other boxes in the picture, and its triangles beside it
    let kept: Vec<(usize, usize)> = (0..3)
        .flat_map(|thing| (32..64).map(move |triangle| (thing, triangle)))
        .collect();
    assert_eq!(drawn[0].kept, kept);
    let told = totals(&world, checker);
    assert_eq!((told.draws, told.boxed, told.once), (1, 1, 0));
}

/// A thousand triangles, 32 at a time close to each other.
fn clusters(dice: &mut Dice) -> Vec<Triangle> {
    let mut triangles = Vec::new();
    while triangles.len() < 1_000 {
        let away = dice.between(0.5, 80.0);
        let wide = away * 1.1;
        let middle = [
            dice.between(-wide, wide),
            dice.between(-wide, wide) * 0.6,
            -away,
        ];
        let far = dice.roll().powi(2) * 4.0;
        let size = dice.roll().powi(3) * 2.0;
        triangles.extend((0..BLOCK).map(|_| {
            let own = add(middle, dice.offset(far));
            [(); 3].map(|()| add(own, dice.offset(size)))
        }));
    }
    triangles.truncate(1_000);
    triangles
}

/// Any wind and what it does to any plant.
fn blow(dice: &mut Dice, world: &mut World) {
    let blows = dice.between(-3.0, 3.0);
    world.air = Air {
        towards: [blows.sin(), 0.0, blows.cos()],
        time: dice.between(0.0, 3_000.0),
        often: dice.between(0.0, 2.0),
        turns: dice.roll(),
        fades: dice.between(20.0, 300.0),
    };
    let mut by_channel = |most: f32| {
        // by a channel of 255 a corner takes a 255th of it
        let by = i32::try_from(dice.below(5)).unwrap();
        let least = if by == 4 { 1.0 } else { 255.0 };
        (by, dice.between(-most, most) * least)
    };
    let (sways, starts, flutters) = (by_channel(1.0), by_channel(1.0), by_channel(3.0));
    let own = &mut world.shapes[0];
    own.colour = [(); 4].map(|()| u8::try_from(dice.below(256)).unwrap());
    own.heights = [-5.0, 5.0];
    own.bending = Some(Bending {
        strength: dice.between(0.0, 2.0),
        often: dice.between(0.0, 3.0),
        sways,
        starts,
        flutters,
        stiffness: dice.between(-5.0, 6.0),
        by_height: dice.between(-1.0, 3.0),
        between: [dice.between(0.0, 0.5), dice.roll()],
    });
}

/// Holds the check with the boxes the mod makes against one without any, over
/// so many worlds, each changed first.
fn keeps_the_same(rounds: usize, change: impl Fn(usize, &mut Dice, &mut World)) {
    let mut dice = Dice(20_261_228);
    let mut plain = checker(PLENTY);
    let mut boxed = checker(PLENTY).with_boxes(boxes::around);
    let (mut left_out, mut others) = (0, 0);
    for round in 0..rounds {
        let shape = Shape {
            before: [0, [0, 6, 93, 300][round % 4]],
            ..Shape::of(&clusters(&mut dice))
        };
        let mut world = World {
            wind: dice.between(0.0, 2.0),
            gusts: dice.roll(),
            ..World::new(walls(&mut dice), vec![shape])
        };
        change(round, &mut dice, &mut world);
        let before = world.before(walls(&mut dice), dice.offset(3.0));
        for world in [&before, &world] {
            let both = [&mut plain, &mut boxed].map(|checker| world.run(checker).0.remove(0));
            let [own, other] = &both;
            for drawn in &both {
                assert_eq!((drawn.whole, drawn.main_whole), (0, 0));
            }
            let looked = both.each_ref().map(|drawn| {
                let mut added = drawn.added.clone();
                added.retain(|one| !own.guessed.contains(one) && !other.guessed.contains(one));
                added
            });
            assert_eq!(looked[0], looked[1], "round {round}");
            // two pieces that want one place for what they showed may cost one of them its guess,
            // and which places those are goes by where the card has the model
            others += usize::from(own != other);
            left_out += 1_000 - own.kept.len();
        }
    }
    assert!(others * 6 <= rounds, "another guess in {others} frames");
    let share = left_out / rounds / 2;
    assert!((250..900).contains(&share), "{share} of 1,000 left out");
    let world = World::new(Depth::sky(), vec![Shape::of(&clusters(&mut dice))]);
    assert_eq!(totals(&world, &mut plain).boxed, 0);
}

#[test]
fn a_plant_keeps_the_same_triangles_with_its_boxes() {
    keeps_the_same(12, |_, _, _| {});
}

#[test]
fn so_does_one_the_wind_bends() {
    keeps_the_same(24, |_, dice, world| blow(dice, world));
}

#[test]
fn so_does_a_house() {
    keeps_the_same(12, |round, dice, world| {
        let before = world.shapes[0].before;
        stands_once(round, dice, world);
        world.shapes[0].before = before;
    });
}

#[test]
fn so_does_each_of_them_with_several_samples_or_for_both_eyes() {
    keeps_the_same(24, |round, dice, world| {
        let before = world.shapes[0].before;
        match round % 3 {
            0 => {}
            1 => blow(dice, world),
            _ => stands_once(round, dice, world),
        }
        world.shapes[0].before = before;
        world.shapes[0].by_number = round % 5 == 0;
        world.samples = if round % 4 == 0 { 1 } else { 4 };
        world.right = (round % 4 != 1).then(|| walls(dice));
        world.lies = (round % 6 == 0).then(|| a_part(dice));
        world.holes = (0..40)
            .map(|_| [dice.below(320), dice.below(180), 0])
            .collect();
    });
}

#[test]
fn a_box_at_the_camera_hides_nothing() {
    // its triangles are 10 m ahead and in view, a wall stands all around
    let around = |low: f32, high: f32| {
        move |_: &Model<u32>| Some(vec![[[-0.1, -0.1, low], [0.1, 0.1, high]]; 32])
    };
    let triangles = vec![sized([0.0, 0.0, -10.0], 0.5); 1_000];
    let shape = Shape {
        before: [0, 0],
        ..Shape::of(&triangles).alone(Alone::Short)
    };
    let world = World::new(Depth::everywhere(12.0), vec![shape]);
    for (low, high, drawn) in [
        // all of it before the camera, a part of it, and none
        (-10.0, -9.0, true),
        (-13.5, -12.5, false),
        (-13.5, 1.0, true),
        (-13.5, -0.01, true),
        (0.5, 1.0, false),
    ] {
        let checker = &mut checker(PLENTY).with_boxes(around(low, high));
        let kept = run_twice(&world, checker)[0].kept.len();
        assert_eq!(kept, if drawn { 1_000 } else { 0 }, "{low} to {high}");
    }
}
