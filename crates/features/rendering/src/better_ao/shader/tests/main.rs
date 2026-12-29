//! The three shaders the mod ships, run on Windows' software graphics card.

#![cfg(test)]

mod scene;

use engine::software_gpu::painter::Picture;

use rendering::better_ao::shader::SHADERS;
use scene::{
    GROUND, HALF, HEIGHT, HIGH, Point, Shading, Thing, WIDTH, depth, depth_at, distances, dot,
    enlarge, float, keep, picture, shade, wall, way, whole,
};

/// How high the camera is over the ground.
const EYES: Point = [0.0, 1.5, 0.0];

/// The least and the most of the light in a part of a picture as large as the
/// screen, from the first column and row up to before the last.
fn light(picture: &Picture, [left, right]: [u32; 2], [top, bottom]: [u32; 2]) -> [f32; 2] {
    let rows = (top..bottom).flat_map(|down| {
        (left..right).map(move |across| (down * picture.width + across) * picture.floats)
    });
    rows.map(|at| picture.texels[at as usize].abs())
        .fold([f32::INFINITY, 0.0], |[least, most], value| {
            [least.min(value), most.max(value)]
        })
}

const ALL: ([u32; 2], [u32; 2]) = ([0, WIDTH], [0, HEIGHT]);

/// The row in which the ground this far away lies.
fn row_of(distance: f32) -> u32 {
    let down = (0..HEIGHT).find(|&down| {
        let [_, upwards, _] = way([WIDTH, HEIGHT], 0, down);
        upwards < 0.0 && -EYES[1] / upwards <= distance
    });
    down.unwrap()
}

#[track_caller]
fn is_unshaded(name: &str, [least, most]: [f32; 2]) {
    assert!(least > 0.99 && most <= 1.0, "{name}, {least} to {most}");
}

#[test]
fn a_flat_surface_has_no_shade_however_it_lies() {
    let leaning = |x: f32, y: f32, z: f32| {
        let length = dot([x, y, z], [x, y, z]).sqrt();
        Thing::Surface([0.0, 0.0, -20.0], [x / length, y / length, z / length])
    };
    let cases = [
        ("the ground", GROUND),
        ("a wall", wall(10.0)),
        ("a wall far away", wall(300.0)),
        ("a wall beside the road", leaning(1.0, 0.0, 0.3)),
        ("a roof", leaning(0.3, 1.0, 0.8)),
        ("a steep hill", leaning(-0.5, 0.6, 0.5)),
    ];
    for (name, thing) in cases {
        let light_of = whole(&depth(EYES, &[thing]), HIGH);
        is_unshaded(name, light(&light_of, ALL.0, ALL.1));
    }
}

#[test]
fn the_sky_has_no_shade() {
    let light_of = whole(&depth(EYES, &[]), HIGH);
    assert_eq!(light(&light_of, ALL.0, ALL.1), [1.0, 1.0]);
}

#[test]
fn a_corner_is_dark_and_a_metre_and_a_half_beside_it_is_not() {
    let light_of = whole(&depth(EYES, &[GROUND, wall(6.0)]), HIGH);
    let corner = row_of(6.0);
    let [least, _] = light(&light_of, [20, 300], [corner - 2, corner + 3]);
    assert!((0.2..0.8).contains(&least), "the corner has {least}");
    let near = row_of(4.5);
    is_unshaded("the ground", light(&light_of, ALL.0, [near, HEIGHT]));
    is_unshaded("the wall", light(&light_of, ALL.0, [0, corner - 40]));
}

#[test]
fn a_thing_far_before_a_wall_leaves_no_shade_on_it() {
    // each stands some metres before the wall, with its edge in the middle of
    // the picture, and the wall is looked at right beside it
    for (thing, before) in [(8.0, 12.0), (40.0, 45.0), (100.0, 110.0), (150.0, 170.0)] {
        let post = Thing::Cuboid([-1.0, -99.0, -thing - 0.2], [0.0, 99.0, -thing]);
        let light_of = whole(&depth(EYES, &[post, wall(before)]), HIGH);
        let beside = light(&light_of, [WIDTH / 2 + 1, WIDTH], ALL.1);
        is_unshaded(&format!("a wall {before} m away"), beside);
    }
}

#[test]
fn a_thing_against_a_wall_leaves_its_shade_there() {
    let post = Thing::Cuboid([-0.5, -99.0, -8.0], [0.0, 99.0, -7.8]);
    let light_of = whole(&depth(EYES, &[post, wall(8.0)]), HIGH);
    let [least, _] = light(&light_of, [WIDTH / 2, WIDTH / 2 + 6], [40, 140]);
    assert!((0.2..0.8).contains(&least), "beside it there is {least}");
    is_unshaded("farther off", light(&light_of, [200, WIDTH], [40, 140]));
}

/// The mean light in a part of a large picture, laid out as in `light`.
fn mean(large: &Picture, [left, right]: [u32; 2], [top, bottom]: [u32; 2]) -> f32 {
    let texels = (top..bottom).flat_map(|down| (left..right).map(move |across| (down, across)));
    let light = texels.map(|(down, across)| large.texels[(down * WIDTH + across) as usize]);
    light.sum::<f32>() / float((right - left) * (bottom - top))
}

#[test]
fn every_level_of_the_setting_and_every_frame_shades_alike() {
    let depth = depth(EYES, &[GROUND, wall(6.0)]);
    let corner = row_of(6.0);
    let of_corner = |samples, jitter| {
        let shading = Shading {
            samples,
            jitter,
            ..HIGH
        };
        let large = whole(&depth, shading);
        mean(&large, ALL.0, [corner - 4, corner + 5])
    };
    let best = of_corner(32, 0.0);
    for samples in [2, 3, 4, 6] {
        for jitter in [0.0, 0.3, 0.618, 0.95] {
            let own = of_corner(samples, jitter);
            assert!(
                (own - best).abs() < 0.03,
                "{samples} at {jitter} give {own}, {best}"
            );
        }
    }
}

/// What the first step leaves where half of the light is missing, in dots of
/// all and none, so what was kept is seen in the result.
fn dots() -> Picture {
    let texels = (0..HALF[1]).flat_map(|down| {
        (0..HALF[0]).map(move |across| if (across + down) % 2 == 0 { -2.0 } else { -3.0 })
    });
    picture(HALF, 1, texels.collect())
}

const KEPT: f32 = 0.9;

/// What the second step kept a frame ago, the same light everywhere and the
/// distances as a camera there saw them.
fn kept(camera: Point, things: &[Thing]) -> Picture {
    let distances = distances([WIDTH, HEIGHT], camera, things);
    let texels = (0..HALF[1]).flat_map(|down| {
        let distances = &distances;
        (0..HALF[0]).flat_map(move |across| {
            let at = (down * 2 * WIDTH + across * 2) as usize;
            [-KEPT, distances[at].min(15_000.0)]
        })
    });
    picture(HALF, 2, texels.collect())
}

/// How far the camera goes in a frame at 74 a second.
const SPEEDS: [(f32, f32); 5] = [
    (0.0, 0.0),
    (60.0, 0.225),
    (100.0, 0.375),
    (150.0, 0.563),
    (300.0, 1.126),
];

/// Without anything kept half of the light is there, and with it nearly as
/// much as was kept.
const FORGOTTEN: std::ops::Range<f32> = 0.45..0.55;
const REMEMBERED: std::ops::Range<f32> = 0.8..0.91;

#[test]
fn the_shade_of_the_road_is_kept_at_every_speed() {
    let things = [GROUND, wall(60.0)];
    for (speed, metres) in SPEEDS {
        let before = [0.0, EYES[1], metres];
        let depth = depth(EYES, &things);
        let after = keep(
            [EYES, before],
            &dots(),
            &kept(before, &things),
            &depth,
            true,
        );
        // from 3 to 30 m ahead, and the wall
        for rows in [[row_of(30.0) / 2, row_of(3.0) / 2], [5, 30]] {
            let [least, most] = light(&after, [30, HALF[0] - 30], rows);
            assert!(
                REMEMBERED.contains(&least) && REMEMBERED.contains(&most),
                "at {speed} km/h {least} to {most} is left"
            );
        }
    }
}

/// The player's own car as the camera behind it sees it.
fn own_car(camera: Point) -> Thing {
    let [_, _, z] = camera;
    Thing::Cuboid([-0.9, 0.2, z - 9.0], [0.9, 1.2, z - 5.0])
}

#[test]
fn the_shade_of_the_player_s_own_car_is_kept_as_it_drives() {
    for (speed, metres) in SPEEDS {
        let before = [0.0, EYES[1], metres];
        let depth = depth(EYES, &[GROUND, own_car(EYES)]);
        let kept = kept(before, &[GROUND, own_car(before)]);
        let after = keep([EYES, before], &dots(), &kept, &depth, true);
        // its tail is 5 m away, from 0.3 to 1.3 m below the camera
        let [left, right] = [-0.8, 0.8].map(|x| screen(x / 5.0, 0.0)[0] / 2);
        let [top, bottom] = [-0.4, -1.2].map(|y| screen(0.0, y / 5.0)[1] / 2);
        let [least, most] = light(&after, [left, right], [top, bottom]);
        assert!(
            REMEMBERED.contains(&least) && REMEMBERED.contains(&most),
            "at {speed} km/h {least} to {most} is left"
        );
    }
}

/// The pixel in which something lies this far to the right and up, for each
/// metre it is away.
fn screen(right: f32, up: f32) -> [u32; 2] {
    let near = |at: u32, of: fn(Point) -> f32, wanted: f32| {
        (of(way([WIDTH, HEIGHT], at, at)) - wanted).abs()
    };
    let nearest = |last: u32, of: fn(Point) -> f32, wanted: f32| {
        (0..last)
            .min_by(|&one, &other| near(one, of, wanted).total_cmp(&near(other, of, wanted)))
            .unwrap()
    };
    [
        nearest(WIDTH, |[x, _, _]| x, right),
        nearest(HEIGHT, |[_, y, _]| y, up),
    ]
}

#[test]
fn the_shade_of_something_else_is_never_taken() {
    // a frame ago a post stood right before the camera, and now the wall
    // behind it shows
    let post = Thing::Cuboid([-9.0, -9.0, -5.2], [9.0, 9.0, -5.0]);
    let depth = depth(EYES, &[wall(12.0)]);
    let after = keep(
        [EYES; 2],
        &dots(),
        &kept(EYES, &[post, wall(12.0)]),
        &depth,
        true,
    );
    let [least, most] = light(&after, [4, HALF[0] - 4], [4, HALF[1] - 4]);
    assert!(
        FORGOTTEN.contains(&least) && FORGOTTEN.contains(&most),
        "{least} to {most} is left"
    );
}

#[test]
fn what_was_kept_counts_for_nothing_where_the_game_says_so_or_it_is_no_number() {
    let depth = depth(EYES, &[GROUND]);
    let no_number = picture(HALF, 2, vec![f32::NAN; (HALF[0] * HALF[1] * 2) as usize]);
    let right = kept(EYES, &[GROUND]);
    for (name, kept, valid) in [
        ("kept from another drive", &right, false),
        ("no number", &no_number, true),
    ] {
        let after = keep([EYES; 2], &dots(), kept, &depth, valid);
        let rows = [row_of(30.0) / 2, row_of(3.0) / 2];
        let [least, most] = light(&after, [4, HALF[0] - 4], rows);
        assert!(
            FORGOTTEN.contains(&least) && FORGOTTEN.contains(&most),
            "{name}, {least} to {most} is left"
        );
    }
}

/// A shade of the first or the second step, dark up to this pixel of the
/// large picture and light from there on.
fn dark_up_to(edge: u32, added: f32, floats: u32, distance: [f32; 2]) -> Picture {
    let texels = (0..HALF[1]).flat_map(|_| {
        (0..HALF[0]).flat_map(move |across| {
            let (value, metres) = if across * 2 < edge {
                (-0.25 - added, distance[0])
            } else {
                (-1.0 - added, distance[1])
            };
            [value, metres].into_iter().take(floats as usize)
        })
    });
    picture(HALF, floats, texels.collect())
}

#[test]
fn a_thing_s_shade_ends_at_its_edge() {
    for (near, far) in [(5.0, 5.5), (40.0, 44.0), (150.0, 165.0), (400.0, 440.0)] {
        // the near thing ends between two texels of the shade or in one
        for edge in [WIDTH / 2, WIDTH / 2 + 1] {
            let texels = (0..HEIGHT).flat_map(|_| {
                (0..WIDTH).map(move |across| depth_at(if across < edge { near } else { far }))
            });
            let depth = picture([WIDTH, HEIGHT], 1, texels.collect());
            for (name, added, floats) in [("smoothed", 0.0, 2), ("not smoothed", 2.0, 1)] {
                let shade = dark_up_to(edge, added, floats, [near, far]);
                let large = enlarge(&shade, &depth);
                let name = format!("{name}, {near} m before {far} m, up to {edge}");
                let [_, most] = light(&large, [0, edge], ALL.1);
                assert!(most < 0.25_f32.powf(1.4) + 0.01, "{name}, {most}");
                let behind = light(&large, [edge, WIDTH], ALL.1);
                is_unshaded(&name, behind);
            }
        }
    }
}

#[test]
fn what_is_not_smoothed_yet_is_smoothed_as_it_is_made_large() {
    let large = enlarge(&dots(), &depth(EYES, &[wall(10.0)]));
    let [least, most] = light(&large, [8, WIDTH - 8], [8, HEIGHT - 8]);
    let half = 0.5_f32.powf(1.4);
    assert!(least > half - 0.01 && most < half + 0.01, "{least}, {most}");
}

/// The depth of several views side by side, each of this world as a camera of
/// its own sees it.
fn side_by_side(views: &[(Point, &[Thing])]) -> Picture {
    let count = u32::try_from(views.len()).unwrap();
    let width = WIDTH / count;
    let views: Vec<_> = views
        .iter()
        .map(|&(camera, things)| distances([width, HEIGHT], camera, things))
        .collect();
    let texels = (0..HEIGHT).flat_map(|down| {
        let views = &views;
        views.iter().flat_map(move |view| {
            let row = (down * width) as usize;
            view[row..row + width as usize]
                .iter()
                .map(|&metres| depth_at(metres))
        })
    });
    picture([WIDTH, HEIGHT], 1, texels.collect())
}

#[test]
fn each_view_of_a_headset_or_of_several_screens_has_its_own_shade() {
    let corner = [GROUND, wall(6.0)];
    let flat = [wall(5.9)];
    for count in [2, 4] {
        let width = WIDTH / count;
        let several = Shading {
            views: count,
            ..HIGH
        };
        let views: Vec<(Point, &[Thing])> = (0..count)
            .map(|view| (EYES, if view == 1 { &flat[..] } else { &corner[..] }))
            .collect();
        let depth = side_by_side(&views);
        // no second step runs with more than one view
        let light_of = enlarge(&shade(&depth, several), &depth);
        let row = row_of(6.0);
        for view in 0..count {
            let columns = [view * width, (view + 1) * width];
            if view == 1 {
                // the views beside it have a corner right at the edge
                let inside = [columns[0] + 4, columns[1] - 4];
                is_unshaded("the flat view", light(&light_of, inside, ALL.1));
            } else {
                let [least, _] = light(&light_of, columns, [row - 2, row + 3]);
                // four views leave each few pixels across, and a thing's
                // shade fades where it is that small
                assert!((0.2..0.9).contains(&least), "{count} views, {least}");
                let near = [row_of(4.5), HEIGHT];
                is_unshaded("the ground of a view", light(&light_of, columns, near));
            }
        }
    }
}

#[test]
fn a_view_is_shaded_as_the_same_one_alone() {
    // a box to the right of the middle of each view, so a view taken for the
    // whole picture has its sides wrong
    let post = Thing::Cuboid([0.3, -9.0, -8.0], [0.9, 9.0, -7.85]);
    let things = [post, wall(8.0)];
    let rows = [40, 140];
    let alone = depth(EYES, &things);
    let alone = enlarge(&shade(&alone, HIGH), &alone);
    let both = side_by_side(&[(EYES, &things), (EYES, &things)]);
    let both = enlarge(&shade(&both, Shading { views: 2, ..HIGH }), &both);
    // the wall in the 0.4 m right of the box
    let [from, to] = [0.92, 1.3].map(|x| screen(x / 8.0, 0.0)[0]);
    let wanted = mean(&alone, [from, to], rows);
    assert!(wanted < 0.95, "alone it has {wanted}");
    for view in 0..2 {
        let columns = [from, to].map(|at| view * WIDTH / 2 + at / 2);
        let own = mean(&both, columns, rows);
        assert!(
            (own - wanted).abs() < 0.03,
            "view {view} has {own}, alone {wanted}"
        );
    }
}

/// What is left of a file's FNV-1a digest once the one recorded for it is
/// taken off, zero where the file is the recorded one. Prints the line that
/// belongs in `corners.digests` for the file as it is.
#[expect(
    clippy::print_stdout,
    reason = "a failing test shows the lines the record needs"
)]
fn digest((name, bytes): (&str, &[u8])) -> u64 {
    let digest = bytes.iter().fold(0xCBF2_9CE4_8422_2325, |digest, &byte| {
        (digest ^ u64::from(byte)).wrapping_mul(0x100_0000_01B3)
    });
    println!("{name} {digest:016x}");
    let recorded = include_str!("../../corners.digests")
        .lines()
        .find_map(|line| line.strip_prefix(name))
        .and_then(|digest| u64::from_str_radix(digest.trim(), 16).ok())
        .expect("corners.digests names the file");
    digest ^ recorded
}

/// Fails where a source was changed and not compiled again. After a compile,
/// the lines this prints go into `corners.digests`.
#[test]
fn the_compiled_shaders_belong_to_their_sources() {
    let sources = [
        ("shade.hlsl", include_str!("../../shade.hlsl")),
        ("keep.hlsl", include_str!("../../keep.hlsl")),
        ("enlarge.hlsl", include_str!("../../enlarge.hlsl")),
    ];
    // git may have written a source with Windows line ends
    let sources = sources.map(|(name, text)| (name, text.replace("\r\n", "\n")));
    let of_sources = sources.map(|(name, text)| digest((name, text.as_bytes())));
    let [shade, keep, enlarge] = SHADERS;
    let of_compiled = [
        ("shade.dxil", shade),
        ("keep.dxil", keep),
        ("enlarge.dxil", enlarge),
    ]
    .map(digest);
    assert_eq!((of_sources, of_compiled), ([0; 3], [0; 3]));
}
