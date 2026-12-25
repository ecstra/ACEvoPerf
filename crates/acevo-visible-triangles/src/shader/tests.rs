//! The check the mod ships, run on Windows' software graphics card with the
//! very lists and recording it has in the game.

mod nothing_seen_is_lost;
mod scene;

use acevo_hook::visible_triangles::{Rest, Room, Shaders};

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
    let expected = if drawn {
        Drawn::only(&[0])
    } else {
        Drawn::only(&[])
    };
    assert_eq!(world.check(), [expected], "{name}");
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
fn what_the_wind_may_move_has_room() {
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
    let expected = Drawn {
        kept: vec![(1, 0), (1, 1)],
        whole: 0,
    };
    assert_eq!(world.check(), [expected]);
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
    let expected = Drawn {
        kept: vec![(1, 0)],
        whole: 0,
    };
    let world = World::new(Depth::everywhere(20.0), vec![own.clone()]);
    assert_eq!(world.check(), [expected]);
    let expected = Drawn {
        kept: vec![(1, 0), (2, 0)],
        whole: 0,
    };
    assert_eq!(World::new(Depth::sky(), vec![own]).check(), [expected]);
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
    assert_eq!(drawn[0], Drawn::only(&in_view()));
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
    assert_eq!(drawn[1].whole, 0);
    assert_eq!(drawn[2], Drawn::only(&[]));
}

#[test]
fn a_draw_with_too_few_commands_is_the_game_s_own_until_it_has_its_room() {
    // 1,000 triangles are 4 pieces, and 13 things make 52, where a model
    // nothing is known of gets 48 commands
    let small = Shape::of(&many());
    let large = Shape {
        stride: 60,
        ..small.clone()
    };
    let large = large.standing(&[HERE; 13]);
    let world = World::new(Depth::sky(), vec![small, large]);
    let mut checker = checker(PLENTY);
    let all: Vec<usize> = (0..1_000).collect();
    let (drawn, _) = world.run(&mut checker);
    assert_eq!(drawn, [Drawn::only(&all), Drawn::whole()]);

    let mut told = Vec::new();
    let last = (0..8).map(|_| {
        let (drawn, totals) = world.run(&mut checker);
        told.extend(totals.map(|totals| totals.sent_back));
        drawn
    });
    let last = last.last().unwrap();
    assert_eq!(last[0], Drawn::only(&all));
    assert_eq!((last[1].kept.len(), last[1].whole), (13_000, 0));
    // the frames that were on their way had to do without it
    assert_eq!(told[..4], [1; 4]);
    assert_eq!(told.last(), Some(&0));
}

#[test]
fn a_draw_the_room_is_out_for_is_never_taken_from_the_game() {
    let one = Shape::of(&[plate([0.0, 0.0, -10.0])]);
    let world = World::new(Depth::sky(), vec![one.clone(), one.clone(), one]);
    let drawn = |room| world.run(&mut checker(room)).0;
    let expected = [Drawn::only(&[0]), Drawn::only(&[0]), Drawn::whole()];
    assert_eq!(drawn(Room { draws: 2, ..PLENTY }), expected);
    assert_eq!(
        drawn(Room {
            commands: 100,
            ..PLENTY
        }),
        expected
    );
}

/// What the check says of a frame that was run before, a few frames on.
fn totals(
    world: &World,
    checker: &mut acevo_hook::software_gpu::triangles::Checker,
) -> acevo_hook::visible_triangles::Totals {
    (0..8)
        .find_map(|_| world.run(checker).1)
        .expect("the totals come within a few frames")
}

#[test]
fn without_room_for_the_corners_the_game_draws_all_of_it() {
    let world = World::new(
        Depth::sky(),
        vec![Shape::of(&many()), Shape::of(&[plate([0.0, 0.0, -10.0])])],
    );
    // 3,000 corners take 1,500 words and the last three two more
    let with = |words| {
        let mut checker = checker(Room { words, ..PLENTY });
        let (drawn, _) = world.run(&mut checker);
        (drawn, totals(&world, &mut checker))
    };
    let (drawn, one) = with(1_501);
    assert_eq!(drawn, [Drawn::whole(), Drawn::whole()]);
    assert_eq!((one.sent_back, one.words), (2, 1_502));
    let (drawn, one) = with(1_502);
    assert_eq!(drawn[1], Drawn::only(&[0]));
    assert_eq!((one.sent_back, one.looked_at, one.kept), (0, 1_001, 1_001));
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
                picture: [320, 181],
                ..plain.clone()
            },
        ),
    ];
    for (rest, world) in cases {
        let mut checker = checker(PLENTY);
        assert_eq!(world.run(&mut checker).0, [Drawn::whole()], "{rest:?}");
        let own = totals(&world, &mut checker);
        assert_eq!((own.rest, own.sent_back, own.undone), (rest, 1, false));
        // and it goes on once it can
        assert_eq!(plain.run(&mut checker).0, [Drawn::only(&[])], "{rest:?}");
    }
}

#[test]
fn a_driver_that_leaves_the_work_out_leaves_all_of_it_to_the_game() {
    // a shader that looks at nothing stands in for the one never run
    let shaders = Shaders {
        check: CHECK.settle,
        ..CHECK
    };
    let mut checker = acevo_hook::software_gpu::triangles::Checker::new(&shaders, PLENTY).unwrap();
    let world = World::new(
        Depth::sky(),
        vec![Shape::of(&many()), Shape::of(&[plate([0.0, 0.0, -10.0])])],
    );
    let (drawn, _) = world.run(&mut checker);
    assert_eq!(drawn, [Drawn::whole(), Drawn::whole()]);
    assert!(totals(&world, &mut checker).undone);
}

#[test]
fn each_frame_starts_anew() {
    let mut checker = checker(PLENTY);
    let one = World::new(half_a_wall(), vec![Shape::of(&many())]);
    let hidden = World::new(Depth::everywhere(1.0), one.shapes.clone());
    for _ in 0..6 {
        assert_eq!(one.run(&mut checker).0, [Drawn::only(&in_view())]);
        assert_eq!(hidden.run(&mut checker).0, [Drawn::only(&[])]);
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
        .expect("check.digests names the file");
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
        ("levels.dxil", CHECK.levels),
        ("prepare.dxil", CHECK.prepare),
        ("check.dxil", CHECK.check),
        ("settle.dxil", CHECK.settle),
    ];
    assert_eq!(files.map(digest), [0; 5]);
}
