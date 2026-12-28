//! The things that stand once, houses above all, which the game draws by
//! numbers of its own and whose pieces the processor hands out.

use super::scene::{
    Alone, Depth, Drawn, HERE, PLENTY, Point, Shape, Thing, WIND_ENDS, World, checker,
};
use super::{CHECK, DRAWN, LEFT_OUT, across, half_a_wall, holds_with, many, plate, totals};
use acevo_hook::software_gpu::triangles::Checker;
use acevo_hook::visible_triangles::{Room, Shaders};

/// The ways the list of such a thing may number its corners.
const NUMBERS: [Alone; 3] = [
    Alone::Short,
    Alone::Wide([0, 0]),
    // far beyond 16 bits, and the two kinds of triangle 60,000 apart
    Alone::Wide([90_000, 150_000]),
];

/// One with a single plate that may show.
fn house(at: Point, numbers: Alone) -> Shape {
    Shape::of(&[plate(at)]).alone(numbers)
}

#[test]
fn a_house_is_left_out_behind_what_the_depth_pass_drew() {
    // 10 m away the plate covers the pixels 142 to 178 across, 72 to 108 down
    let wall = || Depth::everywhere(5.0);
    let cases = [
        ("nothing in front", Depth::sky(), DRAWN),
        ("a wall in front", wall(), LEFT_OUT),
        ("a wall behind", Depth::everywhere(20.0), DRAWN),
        ("on its own depth", Depth::everywhere(10.0), DRAWN),
        ("a hole of a pixel", wall().hole(160, 90), DRAWN),
        ("a hole beside it", wall().hole(190, 90), LEFT_OUT),
    ];
    let check = &mut checker(PLENTY);
    for numbers in NUMBERS {
        for (name, depth, drawn) in &cases {
            let world = World::new(depth.clone(), vec![house([0.0, 0.0, -10.0], numbers)]);
            holds_with(check, &format!("{name}, {numbers:?}"), &world, *drawn);
        }
    }
}

#[test]
fn it_never_sways_however_strong_the_wind_is() {
    let world = |shape| World {
        wind: 4.0,
        gusts: 1.0,
        ..World::new(Depth::everywhere(10.0), vec![shape])
    };
    let check = &mut checker(PLENTY);
    let near = [0.0, 0.0, -10.1];
    holds_with(check, "a plant", &world(Shape::of(&[plate(near)])), DRAWN);
    let own = world(house(near, Alone::Short));
    holds_with(check, "a house", &own, LEFT_OUT);
    // nor is there room for it beside the picture, which ends at 9.26 m
    let beside = World::new(Depth::sky(), vec![house([10.4, 0.0, -10.0], Alone::Short)]);
    holds_with(check, "beside the picture", &beside, LEFT_OUT);
}

#[test]
fn it_stands_turned_and_sized_by_its_own_matrix() {
    // a quarter turn about the upright, so what points along x points along -z
    let quarter = [0.0, 0.5_f32.sqrt(), 0.0, 0.5_f32.sqrt()];
    let along = [[10.0, -1.0, 0.0], [10.0, 1.0, 0.0], [10.0, 0.0, 1.0]];
    let turned = Thing {
        turned: quarter,
        ..HERE
    };
    let large = Thing {
        size: [3.0, 1.0, 1.0],
        ..turned
    };
    let check = &mut checker(PLENTY);
    // beside the picture as it stands, 10 m ahead turned, 30 m ahead larger
    for (name, thing, before_a_wall, before_the_sky) in [
        ("plain", Thing::at([0.0, 0.0, -2.0]), LEFT_OUT, LEFT_OUT),
        ("turned", turned, DRAWN, DRAWN),
        ("large", large, LEFT_OUT, DRAWN),
    ] {
        let own = Shape::of(&[along]).standing(&[thing]).alone(Alone::Short);
        let world = |depth| World::new(depth, vec![own.clone()]);
        let wall = world(Depth::everywhere(20.0));
        holds_with(check, name, &wall, before_a_wall);
        holds_with(check, name, &world(Depth::sky()), before_the_sky);
    }
}

#[test]
fn a_house_of_many_pieces_keeps_the_triangles_in_view() {
    // the wall over the left half ends at 0 m, and a plate is 0.1 m to each side
    let shows = |number: &u16| across(*number) + 0.1 > 0.0;
    let in_view: Vec<usize> = (0..1_000).filter(shows).map(usize::from).collect();
    for numbers in NUMBERS {
        for stride in [44, 60] {
            let own = Shape {
                stride,
                ..Shape::of(&many()).alone(numbers)
            };
            let drawn = World::new(half_a_wall(), vec![own]).check();
            assert!(drawn[0].is_only(&in_view), "{numbers:?}, {stride} bytes");
            // a picture that stands still is all the guess's
            assert_eq!(drawn[0].added, [], "{numbers:?}, {stride} bytes");
        }
    }
}

#[test]
fn numbers_too_far_apart_have_the_house_drawn_whole() {
    let own = |second| {
        let own = Shape::of(&many()).alone(Alone::Wide([0, second]));
        World::new(Depth::sky(), vec![own]).check().remove(0)
    };
    // a piece starts with an even triangle, and the last corner of its last one,
    // an odd one, stands 767 and what lies between the two kinds further on
    let near = own(65_535 - 768);
    assert_eq!(
        (near.whole, near.main_whole, near.kept.len()),
        (0, 0, 1_000)
    );
    assert!(own(65_535 - 765).is_whole());
}

#[test]
fn two_of_one_model_are_told_apart_by_where_they_stand() {
    let own = Shape::of(&many()).alone(Alone::Short);
    let places = [[0.0; 3], [0.0, 0.0, 6.0], [2.0, 0.0, 0.0], [2.0, 0.0, 1e-3]];
    let shapes = places.map(|at| own.clone().standing(&[Thing::at(at)]));
    let drawn = World::new(half_a_wall(), shapes.to_vec()).check();
    // each run holds the main pass against the depth pass by itself
    let counts: Vec<usize> = drawn.iter().map(|drawn| drawn.kept.len()).collect();
    assert!(counts.iter().all(|&count| count > 0));
    assert!(counts[0] != counts[1] && counts[0] != counts[2]);
    assert!(drawn.iter().all(|drawn| drawn.main_whole == 0));
}

#[test]
fn a_part_the_depth_passes_never_had_is_drawn_whole_in_the_main_one() {
    let own = Shape::of(&many()).alone(Alone::Short);
    let parted = Shape {
        parted: true,
        ..own.clone()
    };
    let world = World::new(Depth::sky(), vec![parted, own]);
    let mut checker = checker(PLENTY);
    world.run(&mut checker);
    let (drawn, _) = world.run(&mut checker);
    assert_eq!((drawn[0].whole, drawn[0].main_whole), (0, 1));
    assert_eq!((drawn[1].whole, drawn[1].main_whole), (0, 0));
    assert_eq!(totals(&world, &mut checker).alone, 1);
}

#[test]
fn houses_and_plants_of_one_frame_do_not_mix() {
    let plants = Shape::of(&many()).standing(&[HERE, Thing::at([0.0, 0.0, 6.0])]);
    let house = Shape::of(&many()).alone(Alone::Wide([300, 9_000]));
    let alone = World::new(half_a_wall(), vec![house.clone()]).check();
    let without = World::new(half_a_wall(), vec![plants.clone()]).check();
    let shapes = vec![house.clone(), plants.clone(), house];
    let world = World::new(half_a_wall(), shapes);
    let drawn = world.check();
    assert_eq!(drawn[0], alone[0]);
    assert_eq!(drawn[1], without[0]);
    assert_eq!(drawn[2], alone[0]);
    let told = totals(&world, &mut checker(PLENTY));
    assert_eq!((told.looked_at, told.once, told.undone), (4_000, 2, false));
    // four pieces of each, two things among the plants, and eight words each
    assert_eq!(told.masks, 16 * 8);
}

#[test]
fn what_showed_of_a_house_is_guessed_while_it_stands_there() {
    let world = |x: f32, depth| {
        let own = Shape::of(&[plate([0.0; 3])]).alone(Alone::Short);
        World::new(depth, vec![own.standing(&[Thing::at([x, 0.0, -10.0])])])
    };
    let counts = |drawn: &Drawn| (drawn.guessed.len(), drawn.added.len());
    let mut checker = checker(PLENTY);
    let mut run = |world: &World| counts(&world.run(&mut checker).0[0]);
    assert_eq!(run(&world(0.0, Depth::sky())), (0, 1));
    assert_eq!(run(&world(0.0, Depth::sky())), (1, 0));
    // moved by a rounding, as the camera's own way does
    assert_eq!(run(&world(1e-4, Depth::sky())), (1, 0));
    assert_eq!(run(&world(-1e-4, Depth::sky())), (1, 0));
    // one that drove on is found by the second look
    assert_eq!(run(&world(4.0, Depth::sky())), (0, 1));
    assert_eq!(run(&world(4.0, Depth::everywhere(5.0))), (1, 0));
    assert_eq!(run(&world(4.0, Depth::everywhere(5.0))), (0, 0));
}

#[test]
fn with_several_samples_its_leaves_keep_their_numbers() {
    let own = |by_number| Shape {
        by_number,
        ..Shape::of(&many()).alone(Alone::Wide([90_000, 95_001]))
    };
    let check = &mut checker(PLENTY);
    for samples in [1, 2, 4, 8] {
        for by_number in [false, true] {
            let world = World {
                samples,
                ..World::new(half_a_wall(), vec![own(by_number)])
            };
            world.run(check);
            // where each stands in its command is held by the scene itself
            let drawn = world.run(check).0.remove(0);
            assert_eq!((drawn.whole, drawn.main_whole), (0, 0));
            assert!((400..600).contains(&drawn.kept.len()), "{samples} samples");
            assert_eq!(drawn.added, []);
        }
    }
}

#[test]
fn both_eyes_at_once_draw_what_either_of_them_sees_of_it() {
    let wall = || Depth::everywhere(5.0);
    let cases = [
        ("hidden from both", wall(), wall(), LEFT_OUT),
        ("seen by the left", Depth::sky(), wall(), DRAWN),
        ("seen by the right", wall(), Depth::sky(), DRAWN),
        // the left eye has its middle at 160 across, the right one at 137
        ("a hole for the left", wall().hole(170, 90), wall(), DRAWN),
        ("a hole for the right", wall(), wall().hole(130, 90), DRAWN),
        (
            "past one for the right",
            wall(),
            wall().hole(200, 90),
            LEFT_OUT,
        ),
    ];
    let check = &mut checker(PLENTY);
    for (name, left, right, drawn) in cases {
        for samples in [1, 4] {
            let world = World {
                samples,
                right: Some(right.clone()),
                ..World::new(
                    left.clone(),
                    vec![house([0.0, 0.0, -10.0], Alone::Wide([90_000, 90_000]))],
                )
            };
            holds_with(check, name, &world, drawn);
        }
    }
}

#[test]
fn without_room_the_game_draws_all_of_a_house() {
    let world = World::new(Depth::sky(), vec![Shape::of(&many()).alone(Alone::Short)]);
    // 3,000 corners take 1,500 words, and four pieces eight words of notes each
    for (room, whole) in [
        (
            Room {
                words: 1_499,
                ..PLENTY
            },
            true,
        ),
        (
            Room {
                words: 1_500,
                ..PLENTY
            },
            false,
        ),
        (
            Room {
                masks: 31,
                ..PLENTY
            },
            true,
        ),
        (
            Room {
                masks: 32,
                ..PLENTY
            },
            false,
        ),
        // four commands for each of the looks, in both passes
        (
            Room {
                commands: 7,
                ..PLENTY
            },
            true,
        ),
        (
            Room {
                commands: 16,
                ..PLENTY
            },
            false,
        ),
    ] {
        let mut checker = checker(room);
        world.run(&mut checker);
        let (drawn, _) = world.run(&mut checker);
        assert_eq!(drawn[0].is_whole(), whole, "{room:?}");
        assert_eq!(drawn[0].kept.len() == 1_000, !whole, "{room:?}");
    }
}

#[test]
fn a_driver_that_leaves_the_work_out_leaves_the_house_to_the_game() {
    let nothing = CHECK.settle;
    for shaders in [
        Shaders {
            guess_alone: nothing,
            ..CHECK
        },
        Shaders {
            look_alone: nothing,
            ..CHECK
        },
    ] {
        let mut checker = Checker::new(&shaders, PLENTY).unwrap();
        let world = World::new(Depth::sky(), vec![house([0.0, 0.0, -10.0], Alone::Short)]);
        let (drawn, _) = world.run(&mut checker);
        assert!(drawn[0].is_whole());
        assert!(totals(&world, &mut checker).undone);
    }
}

#[test]
fn beyond_the_wind_it_is_checked_as_anywhere() {
    let far = WIND_ENDS + 10.0;
    let own = |wall| {
        let own = house([0.0; 3], Alone::Short).standing(&[Thing::at([0.0, 0.0, -far])]);
        World::new(Depth::everywhere(wall), vec![own])
    };
    let check = &mut checker(PLENTY);
    holds_with(check, "on its own depth", &own(far), DRAWN);
    holds_with(check, "a metre behind", &own(far - 1.0), LEFT_OUT);
}
