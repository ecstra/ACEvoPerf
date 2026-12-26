//! The check the mod ships, run on Windows' software graphics card with the
//! very lists and recording it has in the game.

mod nothing_seen_is_lost;
mod scene;

use acevo_hook::software_gpu::triangles::Checker;
use acevo_hook::visible_triangles::{Rest, Room, Shaders, Totals};

use super::CHECK;
use scene::{Depth, Drawn, HERE, PLENTY, Point, Shape, Thing, Triangle, WIND_ENDS, World, checker};

/// A triangle that faces the camera, 2 m wide and high, with its middle here.
fn plate([x, y, z]: Point) -> Triangle {
    sized([x, y, z], 1.0)
}

/// One that reaches this far to each side.
fn sized([x, y, z]: Point, half: f32) -> Triangle {
    [
        [x - half, y - half, z],
        [x + half, y - half, z],
        [x, y + half, z],
    ]
}

const DRAWN: bool = true;
const LEFT_OUT: bool = false;

#[track_caller]
fn holds(name: &str, world: &World, drawn: bool) {
    let expected: &[usize] = if drawn { &[0] } else { &[] };
    let [own] = &world.check()[..] else {
        panic!("{name} has one shape");
    };
    assert!(own.is_only(expected), "{name}, {own:?}");
}

#[test]
fn a_triangle_is_left_out_behind_what_the_depth_pass_drew() {
    // 10 m away the plate covers the pixels 142 to 178 across, 72 to 108 down
    let there = plate([0.0, 0.0, -10.0]);
    let cases = [
        ("nothing in front", Depth::sky(), DRAWN),
        ("a wall in front", Depth::everywhere(5.0), LEFT_OUT),
        ("a wall behind", Depth::everywhere(20.0), DRAWN),
        (
            "a wall that covers all but its right end",
            Depth::sky().wall([0, 175], [0, 180], 5.0),
            DRAWN,
        ),
        (
            "a wall over the one texel of its level it lies in",
            Depth::sky().wall([128, 192], [64, 128], 5.0),
            LEFT_OUT,
        ),
        (
            "the same less a row of pixels",
            Depth::sky().wall([128, 192], [64, 127], 5.0),
            DRAWN,
        ),
        (
            "a wall with a hole of one pixel",
            Depth::sky()
                .wall([0, 160], [0, 180], 5.0)
                .wall([161, 320], [0, 180], 5.0)
                .wall([160, 161], [0, 90], 5.0)
                .wall([160, 161], [91, 180], 5.0),
            DRAWN,
        ),
    ];
    for (name, depth, drawn) in cases {
        holds(name, &World::new(depth, vec![Shape::of(&[there])]), drawn);
    }
}

#[test]
fn a_hole_shows_a_triangle_in_each_of_the_four_texels_it_lies_in() {
    // its middle is the pixel 192 across and 64 down, where four of them meet
    let own = Shape::of(&[plate([1.852, 1.505, -10.0])]);
    let wall = Depth::everywhere(5.0);
    let world = World::new(wall.clone(), vec![own.clone()]);
    holds("no hole", &world, LEFT_OUT);
    for (across, down) in [(190, 62), (194, 62), (190, 66), (194, 66)] {
        let depth = wall.clone().hole(across, down);
        let world = World::new(depth, vec![own.clone()]);
        holds(&format!("a hole at {across}, {down}"), &world, DRAWN);
    }
}

#[test]
fn a_triangle_is_left_out_beside_the_picture() {
    // the picture ends 9.26 m to each side at 10 m and 5.2 m up and down
    let cases = [
        ("in the middle", [0.0, 0.0, -10.0], DRAWN),
        ("over the left edge", [-9.5, 0.0, -10.0], DRAWN),
        ("left of it", [-11.0, 0.0, -10.0], LEFT_OUT),
        ("right of it", [11.0, 0.0, -10.0], LEFT_OUT),
        ("above it", [0.0, 7.0, -10.0], LEFT_OUT),
        ("below it", [0.0, -7.0, -10.0], LEFT_OUT),
        ("over the upper edge", [0.0, 5.8, -10.0], DRAWN),
        ("near enough to sway in", [10.4, 0.0, -10.0], DRAWN),
    ];
    for (name, at, drawn) in cases {
        let world = World::new(Depth::sky(), vec![Shape::of(&[plate(at)])]);
        holds(name, &world, drawn);
    }
}

#[test]
fn a_triangle_that_reaches_behind_the_camera_is_drawn() {
    let long = [[-1.0, -1.0, -10.0], [1.0, -1.0, -10.0], [0.0, 1.0, 2.0]];
    let world = World::new(Depth::everywhere(0.5), vec![Shape::of(&[long])]);
    holds("through the camera", &world, DRAWN);
    // with the room for a sway a triangle this near may still reach the front
    for (behind, drawn) in [(0.2, DRAWN), (0.4, LEFT_OUT)] {
        let own = Shape::of(&[plate([0.0, 0.0, behind])]);
        let world = World::new(Depth::sky(), vec![own]);
        holds("all of it behind", &world, drawn);
    }
}

#[test]
fn a_triangle_between_the_middles_of_the_pixels_is_left_out() {
    // at 345.6 m a pixel is 2 m wide, and its middles lie at odd metres
    let far = |x: f32, half: f32| {
        let own = Shape::of(&[sized([0.0; 3], half)]);
        let own = own.standing(&[Thing::at([x, x, -345.6])]);
        World::new(Depth::sky(), vec![own])
    };
    holds("between four middles", &far(4.0, 0.8), LEFT_OUT);
    holds("over one", &far(5.0, 0.8), DRAWN);
    holds("over four", &far(4.0, 1.2), DRAWN);
}

#[test]
fn what_the_wind_may_move_has_room_in_the_second_look_alone() {
    let behind_by = |distance: f32, wind: f32, gusts: f32| {
        let depth = Depth::everywhere(10.0);
        let own = Shape::of(&[plate([0.0, 0.0, -10.0 - distance])]);
        World {
            wind,
            gusts,
            ..World::new(depth, vec![own])
        }
    };
    // 0.3 m on a calm day
    holds("calm and near", &behind_by(0.25, 0.0, 0.0), DRAWN);
    holds("calm", &behind_by(0.4, 0.0, 0.0), LEFT_OUT);
    holds("calm in gusts", &behind_by(0.4, 0.0, 1.0), LEFT_OUT);
    // 0.75 times 2 times 1 and twice 0.5, so 3 m
    holds("stormy and near", &behind_by(2.9, 2.0, 0.5), DRAWN);
    holds("stormy", &behind_by(3.2, 2.0, 0.5), LEFT_OUT);
    // the guess draws none of them
    let near = &behind_by(2.9, 2.0, 0.5).check()[0];
    assert_eq!((near.guessed.len(), near.added.len()), (0, 1));
}

#[test]
fn beyond_the_wind_a_triangle_has_no_room_and_still_lies_on_its_own_depth() {
    let at = |thing: f32, distance: f32| {
        let own = Shape::of(&[plate([0.0, 0.0, 0.0])]);
        let own = own.standing(&[Thing::at([0.0, 0.0, -thing])]);
        World::new(Depth::everywhere(distance), vec![own])
    };
    let far = WIND_ENDS + 10.0;
    holds("on its own depth", &at(far, far), DRAWN);
    holds("a metre behind", &at(far, far - 1.0), LEFT_OUT);
    let near = WIND_ENDS - 10.0;
    holds("on its own depth in the wind", &at(near, near), DRAWN);
}

#[test]
fn a_thing_that_turns_to_the_camera_by_itself_is_drawn_whole() {
    let own = Shape::of(&[plate([0.0, 0.0, -10.0]), plate([50.0, 0.0, -10.0])]);
    let follows = Thing {
        follows: true,
        ..HERE
    };
    let world = World::new(Depth::everywhere(5.0), vec![own.standing(&[HERE, follows])]);
    let drawn = &world.check()[0];
    assert_eq!((&drawn.kept[..], drawn.whole), (&[(1, 0), (1, 1)][..], 0));
}

#[test]
fn a_thing_stands_turned_and_sized_as_the_game_places_it() {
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
    let plain = Thing::at([0.0, 0.0, -2.0]);
    let own = Shape::of(&[along]).standing(&[plain, turned, large]);
    // beside the picture as it stands, 10 m ahead turned, 30 m ahead larger
    let kept = |depth| World::new(depth, vec![own.clone()]).check().remove(0).kept;
    assert_eq!(kept(Depth::everywhere(20.0)), [(1, 0)]);
    assert_eq!(kept(Depth::sky()), [(1, 0), (2, 0)]);
}

/// Runs a frame with this depth before the other one, from where the camera
/// had yet to move this far, and answers what is drawn of its one shape.
fn after(before: Depth, moved: Point, world: &World) -> Drawn {
    let mut checker = checker(PLENTY);
    world.before(before, moved).run(&mut checker);
    world.run(&mut checker).0.remove(0)
}

#[test]
fn the_guess_draws_what_showed_before_and_the_second_look_what_came_into_view() {
    let (wall, sky) = (Depth::everywhere(5.0), Depth::sky());
    let own = vec![Shape::of(&[plate([0.0, 0.0, -10.0])])];
    // before, so far, and the triangles of the guess and of the second look
    let cases = [
        (&sky, &sky, [1, 0]),
        (&wall, &sky, [0, 1]),
        (&sky, &wall, [1, 0]),
        (&wall, &wall, [0, 0]),
    ];
    for (number, (before, so_far, expected)) in cases.into_iter().enumerate() {
        let world = World::new(so_far.clone(), own.clone());
        let drawn = after(before.clone(), [0.0; 3], &world);
        let counts = [drawn.guessed.len(), drawn.added.len()];
        assert_eq!(counts, expected, "the case {number}");
        assert_eq!((drawn.whole, drawn.main_whole), (0, 0));
    }
}

#[test]
fn the_guess_looks_where_a_triangle_was_for_the_camera_before() {
    // a wall over the left half of the picture, in both frames
    let world = |x: f32| World::new(half_a_wall(), vec![Shape::of(&[plate([x, 0.0, -10.0])])]);
    let after = |x: f32, moved: Point| after(half_a_wall(), moved, &world(x));
    let still = [0.0; 3];
    assert_eq!(after(3.0, still).guessed.len(), 1);
    assert_eq!(after(-3.0, still).guessed.len(), 0);
    // one that was behind the wall and has come out, and the other way round
    let out = after(3.0, [-6.0, 0.0, 0.0]);
    assert_eq!((out.guessed.len(), out.added.len()), (0, 1));
    let behind = after(-3.0, [6.0, 0.0, 0.0]);
    assert_eq!((behind.guessed.len(), behind.added.len()), (1, 0));
}

#[test]
fn a_thing_that_was_out_of_view_for_a_while_is_guessed_as_it_left() {
    let mut checker = checker(PLENTY);
    let own = Shape::of(&[plate([0.0, 0.0, -10.0])]);
    let there = World::new(Depth::sky(), vec![own.clone(), own]);
    let mut gone = there.clone();
    gone.shapes[1].things.clear();
    let mut run = |world: &World| world.run(&mut checker).0.remove(1);
    let counts = |drawn: Drawn| (drawn.guessed.len(), drawn.added.len());
    assert_eq!(counts(run(&there)), (0, 1));
    for _ in 0..3 {
        assert_eq!(counts(run(&gone)), (0, 0));
    }
    assert_eq!(counts(run(&there)), (1, 0));
}

#[test]
fn a_picture_that_stands_still_is_all_the_guess_s() {
    // 100 pieces under a name each, and more than the wall leaves in view
    let own = Shape::of(&many()).standing(&[HERE; 25]);
    let mut checker = checker(PLENTY);
    let world = World::new(half_a_wall(), vec![own]);
    let last = (0..9).map(|_| world.run(&mut checker).0.remove(0)).last();
    let drawn = last.unwrap();
    // what only a sway may bring out is the second look's in every frame
    let shows = |&&number: &&usize| across(u16::try_from(number).unwrap()) + 0.1 > 0.0;
    let surely = in_view().iter().filter(shows).count();
    assert_eq!(drawn.guessed.len(), 25 * surely);
    assert_eq!(drawn.added.len(), 25 * (in_view().len() - surely));
}

#[test]
fn a_drive_past_many_things_leaves_room_for_the_ones_in_view() {
    // 8,000 things in view at a time, and as many places as eight times that
    let things = vec![HERE; 2_000];
    let own = Shape::of(&[plate([0.0, 0.0, -10.0])]).standing(&things);
    let world = World::new(Depth::sky(), vec![own; 4]);
    let mut checker = checker(Room {
        draws: 4,
        commands: 65_536,
        words: 20_000,
        masks: 64_000,
    });
    let mut late = 0;
    for stretch in 0..10 {
        let world = World {
            first_thing: stretch * 8_000,
            ..world.clone()
        };
        let last = (0..6).map(|_| world.run(&mut checker).0).last().unwrap();
        assert!(last.iter().all(|own| own.kept.len() == 2_000));
        late = last.iter().map(|own| own.added.len()).sum();
    }
    // a few want two places others are in, and most have one of theirs
    assert!(late < 200, "{late} of 8,000 come late");
}

/// A thousand plates in rows, of which the wall leaves some in view.
fn many() -> Vec<Triangle> {
    (0..1_000)
        .map(|number: u16| {
            let down = f32::from(number / 40) * 0.3 - 3.6;
            sized([across(number), down, -10.0], 0.1)
        })
        .collect()
}

/// How far to the right the one with this number stands.
fn across(number: u16) -> f32 {
    f32::from(number % 40) * 0.4 - 7.8
}

/// A wall over the left half of the picture.
fn half_a_wall() -> Depth {
    Depth::sky().wall([0, 160], [0, 180], 5.0)
}

/// The ones of `many` that stay behind that wall, which ends at 0 m. A plate
/// 0.1 m to each side has 0.3 m of room.
fn in_view() -> Vec<usize> {
    let own = |number: &u16| across(*number) + 0.1 + 0.3 > 0.0;
    (0..1_000).filter(own).map(usize::from).collect()
}

fn all_of_them() -> Vec<usize> {
    (0..1_000).collect()
}

#[test]
fn models_of_many_pieces_keep_the_triangles_in_view_of_every_thing() {
    let first = Shape::of(&many());
    let second = Shape {
        stride: 60,
        ..first.clone()
    }
    .standing(&[HERE, Thing::at([0.0, 0.0, 6.0]), Thing::at([0.0; 3])]);
    // nothing of a third one is there
    let third = first.clone().standing(&[]);
    let world = World::new(half_a_wall(), vec![first, second, third]);
    let drawn = world.check();
    assert!(drawn[0].is_only(&in_view()));
    let of = |thing| {
        let own = drawn[1].kept.iter().filter(move |kept| kept.0 == thing);
        own.map(|kept| kept.1).collect::<Vec<_>>()
    };
    assert_eq!(of(0), in_view());
    assert_eq!(of(2), in_view());
    // the one 4 m away stands before the wall and reaches out of the picture
    let near = of(1);
    assert!(near.iter().any(|number| !in_view().contains(number)));
    assert!(in_view().iter().any(|number| !near.contains(number)));
    assert_eq!((drawn[1].whole, drawn[1].main_whole), (0, 0));
    assert!(drawn[2].is_only(&[]));
}

#[test]
fn two_draws_of_one_model_are_told_apart_by_the_things_they_are_for() {
    let own = Shape::of(&many());
    let [near, aside] = [[0.0, 0.0, 6.0], [2.0, 0.0, 0.0]].map(Thing::at);
    let shapes = [&[HERE, near][..], &[near], &[aside, HERE], &[aside; 2]];
    let shapes = shapes.map(|things| own.clone().standing(things)).to_vec();
    let drawn = World::new(half_a_wall(), shapes).check();
    // each run holds the main pass against the depth pass by itself
    let counts = drawn.iter().map(|drawn| drawn.kept.len());
    let counts: Vec<usize> = counts.collect();
    assert!(counts.iter().all(|&count| count > 0));
    assert!(counts[0] != counts[1] && counts[1] != counts[2] && counts[2] != counts[3]);
    assert!(drawn.iter().all(|drawn| drawn.main_whole == 0));
}

#[test]
fn a_draw_of_the_main_pass_without_its_like_before_it_is_the_game_s_own() {
    let own = Shape::of(&many());
    let parted = Shape {
        parted: true,
        ..own.clone()
    };
    let world = World::new(half_a_wall(), vec![parted, own]);
    let mut checker = checker(PLENTY);
    world.run(&mut checker);
    let (drawn, _) = world.run(&mut checker);
    assert_eq!((drawn[0].whole, drawn[0].main_whole), (0, 1));
    assert!(drawn[1].is_only(&in_view()));
    assert_eq!(totals(&world, &mut checker).alone, 1);
}

#[test]
fn a_draw_with_too_few_commands_is_the_game_s_own_until_it_has_its_room() {
    // 1,000 triangles are 4 pieces, and 25 things make 100, where a model
    // nothing is known of gets 16 commands for the guess and 48 for the look
    let small = Shape::of(&many());
    let large = Shape {
        stride: 60,
        ..small.clone()
    };
    let large = large.standing(&[HERE; 25]);
    let world = World::new(Depth::sky(), vec![small, large]);
    let mut checker = checker(Room {
        words: 100_000,
        ..PLENTY
    });
    let (drawn, _) = world.run(&mut checker);
    assert!(drawn[0].is_only(&all_of_them()));
    assert!(drawn[1].is_whole());

    let mut told = Vec::new();
    let last = (0..8).map(|_| {
        let (drawn, totals) = world.run(&mut checker);
        told.extend(totals.map(|totals| totals.sent_back));
        drawn
    });
    let last = last.last().unwrap();
    assert!(last[0].is_only(&all_of_them()));
    assert_eq!((last[1].kept.len(), last[1].whole), (25_000, 0));
    // the frames that were on their way had to do without it
    assert_eq!(told[..4], [1; 4]);
    assert_eq!(told.last(), Some(&0));
}

#[test]
fn what_the_guess_has_no_command_for_is_left_to_the_second_look() {
    // 52 pieces, of which 16 fit into the guess
    let own = Shape::of(&many()).standing(&[HERE; 13]);
    let drawn = World::new(Depth::sky(), vec![own]).check();
    let [own] = &drawn[..] else {
        panic!("one shape");
    };
    assert_eq!((own.whole, own.main_whole), (0, 0));
    assert_eq!(own.kept.len(), 13_000);
    // 36 pieces of 256 triangles, up to 13 of them of the 232 at a model's end
    let added = own.added.len();
    assert!((8_904..=9_216).contains(&added), "{added}");
}

#[test]
fn a_draw_the_room_is_out_for_is_never_taken_from_the_game() {
    let one = Shape::of(&[plate([0.0, 0.0, -10.0])]);
    let world = World::new(Depth::sky(), vec![one.clone(), one.clone(), one]);
    let drawn = |room| world.run(&mut checker(room)).0;
    // three draws of the depth pass come before those of the main pass
    let tight = [
        (Room { draws: 2, ..PLENTY }, [0, 0, 1], [0, 0, 1]),
        (
            Room {
                commands: 150,
                ..PLENTY
            },
            [0, 0, 1],
            [1, 1, 1],
        ),
        (
            Room {
                commands: 270,
                ..PLENTY
            },
            [0, 0, 0],
            [0, 1, 1],
        ),
    ];
    for (room, whole, main_whole) in tight {
        let drawn = drawn(room);
        let of = |count: fn(&Drawn) -> u32| drawn.iter().map(count).collect::<Vec<_>>();
        assert_eq!(of(|drawn| drawn.whole), whole, "{room:?}");
        assert_eq!(of(|drawn| drawn.main_whole), main_whole, "{room:?}");
    }
}

/// What the check says of a frame that was run before, a few frames on.
fn totals(world: &World, checker: &mut Checker) -> Totals {
    (0..8)
        .find_map(|_| world.run(checker).1)
        .expect("the totals come within a few frames")
}

#[test]
fn without_room_for_the_corners_the_game_draws_all_of_a_model() {
    let world = World::new(Depth::sky(), vec![Shape::of(&many())]);
    // 3,000 corners take 1,500 words
    let with = |words| {
        let mut checker = checker(Room { words, ..PLENTY });
        // the guess has nothing to go by in the first frame
        world.run(&mut checker);
        let (drawn, _) = world.run(&mut checker);
        totals(&world, &mut checker);
        (drawn, totals(&world, &mut checker))
    };
    let (drawn, one) = with(1_499);
    assert!(drawn[0].is_whole());
    assert_eq!(one.sent_back, 1);
    // one of its pieces, 384 words or 348 at its end, asked in both looks
    assert!([1_848, 1_884].contains(&one.words), "{one:?}");
    let (drawn, one) = with(1_500);
    assert!(drawn[0].is_only(&all_of_them()));
    let expected = Totals {
        looked_at: 1_000,
        guessed: 1_000,
        words: 1_500,
        masks: 32,
        // 16 for the guess and 48 for the look, in the depth pass and in the main one
        commands: 128,
        ..Totals::default()
    };
    assert_eq!(one, expected);
}

#[test]
fn without_room_to_note_the_guess_the_game_draws_all_of_a_model() {
    // four pieces take eight words each
    let world = World::new(Depth::sky(), vec![Shape::of(&many())]);
    for (masks, whole) in [(31, true), (32, false)] {
        let (drawn, _) = world.run(&mut checker(Room { masks, ..PLENTY }));
        assert_eq!(drawn[0].is_whole(), whole, "{masks} words");
        assert_eq!(drawn[0].is_only(&all_of_them()), !whole, "{masks} words");
    }
}

#[test]
fn the_totals_tell_the_guess_from_the_second_look() {
    let mut checker = checker(PLENTY);
    // what the wall covered before comes into view, and the rest was there
    let own = vec![Shape::of(&many())];
    let world = World::new(Depth::sky(), own.clone());
    let covered = World::new(half_a_wall(), own);
    let mut last = None;
    // each frame's totals come once its place is taken again
    for _ in 0..4 {
        covered.run(&mut checker);
        last = Some(world.run(&mut checker).0.remove(0));
    }
    let drawn = last.unwrap();
    assert!(drawn.is_only(&all_of_them()));
    let told: Vec<Totals> = (0..4).filter_map(|_| world.run(&mut checker).1).collect();
    let counts = |totals: &Totals| (totals.guessed as usize, totals.added as usize);
    let expected = (drawn.guessed.len(), drawn.added.len());
    assert!(expected.0 > 100 && expected.1 > 100, "{expected:?}");
    assert!(told.iter().any(|totals| counts(totals) == expected));
    assert!(told.iter().all(|totals| totals.looked_at == 1_000));
}

#[test]
fn the_check_rests_where_it_cannot_tell_what_shows() {
    let plain = World::new(
        Depth::everywhere(5.0),
        vec![Shape::of(&[plate([0.0, 0.0, -10.0])])],
    );
    let cases = [
        (
            Some(Rest::Samples),
            World {
                samples: 4.0,
                ..plain.clone()
            },
        ),
        (
            Some(Rest::TwoEyes),
            World {
                two_eyes: 1,
                ..plain.clone()
            },
        ),
        (
            Some(Rest::OtherPicture),
            World {
                size_named: [320, 181],
                ..plain.clone()
            },
        ),
    ];
    for (rest, world) in cases {
        let mut checker = checker(PLENTY);
        let (drawn, _) = world.run(&mut checker);
        assert!(drawn[0].is_whole() && drawn[0].kept.is_empty(), "{rest:?}");
        let own = totals(&world, &mut checker);
        assert_eq!((own.rest, own.sent_back, own.undone), (rest, 1, false));
        // and it goes on once it can
        plain.run(&mut checker);
        assert!(plain.run(&mut checker).0[0].is_only(&[]), "{rest:?}");
    }
}

#[test]
fn a_driver_that_leaves_the_work_out_leaves_all_of_it_to_the_game() {
    // a shader that looks at no triangle stands in for the one never run
    let nothing = CHECK.settle;
    let left_out = [
        Shaders {
            guess: nothing,
            look: nothing,
            ..CHECK
        },
        Shaders {
            look: nothing,
            ..CHECK
        },
        Shaders {
            guess: nothing,
            ..CHECK
        },
    ];
    for shaders in left_out {
        let mut checker = Checker::new(&shaders, PLENTY).unwrap();
        let world = World::new(
            Depth::sky(),
            vec![Shape::of(&many()), Shape::of(&[plate([0.0, 0.0, -10.0])])],
        );
        let (drawn, _) = world.run(&mut checker);
        assert!(drawn.iter().all(Drawn::is_whole));
        assert!(totals(&world, &mut checker).undone);
    }
}

#[test]
fn each_frame_starts_anew() {
    let mut checker = checker(PLENTY);
    let one = World::new(half_a_wall(), vec![Shape::of(&many())]);
    let hidden = World::new(Depth::everywhere(1.0), one.shapes.clone());
    one.run(&mut checker);
    for _ in 0..6 {
        assert!(one.run(&mut checker).0[0].is_only(&in_view()));
        // the guess goes by the frame before, so the first of these draws some
        hidden.run(&mut checker);
        assert!(hidden.run(&mut checker).0[0].is_only(&[]));
        one.run(&mut checker);
    }
}

/// What is left of a file's FNV-1a digest once the one recorded for it is
/// taken off, zero where the file is the recorded one. Prints the line that
/// belongs in `check.digests` for the file as it is.
#[expect(
    clippy::print_stdout,
    reason = "a failing test shows the lines the record needs"
)]
fn digest((name, bytes): (&str, &[u8])) -> u64 {
    let digest = bytes.iter().fold(0xCBF2_9CE4_8422_2325, |digest, &byte| {
        (digest ^ u64::from(byte)).wrapping_mul(0x100_0000_01B3)
    });
    println!("{name} {digest:016x}");
    let recorded = include_str!("../check.digests")
        .lines()
        .find_map(|line| line.strip_prefix(name))
        .and_then(|digest| u64::from_str_radix(digest.trim(), 16).ok())
        .unwrap_or_default();
    digest ^ recorded
}

/// Fails where the source was changed and not compiled again. After a
/// compile, the lines this prints go into `check.digests`.
#[test]
fn the_compiled_shaders_belong_to_their_source() {
    // git may have written the source with Windows line ends
    let plain_ends = include_str!("../check.hlsl").replace("\r\n", "\n");
    let files = [
        ("check.hlsl", plain_ends.as_bytes()),
        ("start.dxil", CHECK.start),
        ("prepare.dxil", CHECK.prepare),
        ("guess.dxil", CHECK.guess),
        ("levels.dxil", CHECK.levels),
        ("look.dxil", CHECK.look),
        ("settle.dxil", CHECK.settle),
        ("carry.dxil", CHECK.carry),
    ];
    assert_eq!(files.map(digest), [0; 8]);
}
