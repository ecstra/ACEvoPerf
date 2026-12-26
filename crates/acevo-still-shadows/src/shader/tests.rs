//! The shaders the mod ships, run on Windows' software graphics card with the
//! very steps and recording they have in the game.

use acevo_hook::software_gpu::shadows::{Keeper, Plate, Way};

use super::TOGETHER;

const SIZE: u32 = 64;

static PLATE: &[u8] = include_bytes!("tests/plate.dxil");

fn keeper(pictures: u32) -> Keeper {
    Keeper::new(&TOGETHER, PLATE, pictures, SIZE).unwrap()
}

/// One at a step of the picture's own 65,535, so no card rounds it its own
/// way.
fn still(covers: [u32; 4], step: u16) -> Plate {
    Plate {
        covers,
        depth: f32::from(step) / 65535.0,
        moves: false,
    }
}

fn moves(covers: [u32; 4], step: u16) -> Plate {
    Plate {
        moves: true,
        ..still(covers, step)
    }
}

/// What a picture holds once these are drawn, the nearest to the sun at each
/// texel.
fn drawn(plates: &[Plate]) -> Vec<u16> {
    let texels = (0..SIZE).flat_map(|y| (0..SIZE).map(move |x| [x, y]));
    texels
        .map(|[x, y]| {
            let covers = |plate: &&Plate| {
                let [left, top, right, bottom] = plate.covers;
                (left..right).contains(&x) && (top..bottom).contains(&y)
            };
            let nearest = plates.iter().filter(covers);
            let depth = nearest.map(|plate| plate.depth).fold(0.0, f32::max);
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "a depth between nought and one"
            )]
            let texel = (depth * 65535.0 + 0.5) as u16;
            texel
        })
        .collect()
}

#[track_caller]
fn same(name: &str, held: &[u16], plates: &[Plate]) {
    let expected = drawn(plates);
    let other = held.iter().zip(&expected).position(|(a, b)| a != b);
    if let Some(other) = other {
        let (x, y) = (other % SIZE as usize, other / SIZE as usize);
        panic!(
            "{name}, {} for {} at {x}, {y}",
            held[other], expected[other]
        );
    }
    assert_eq!(held.len(), expected.len(), "{name}");
}

/// A house, a tree in front of a part of it, and a wall no other covers.
fn world() -> [Plate; 3] {
    [
        still([4, 4, 40, 40], 20_000),
        still([30, 10, 50, 30], 40_000),
        still([0, 56, 64, 64], 8_091),
    ]
}

/// A car behind the tree, before the house and on open ground at once.
fn car(left: u32) -> Plate {
    moves([left, 20, left + 16, 36], 30_001)
}

#[test]
fn a_kept_picture_with_what_moves_on_top_is_the_one_drawn_whole() {
    let keeper = keeper(3);
    let [house, tree, wall] = world();
    let first = [house, car(20), tree, wall];
    for (name, way) in [("whole", Way::Whole), ("anew", Way::Anew)] {
        let held = keeper.draw(1, way, &[&first]).unwrap();
        same(name, &held, &first);
    }
    // the car drives on and the rest is not drawn again
    for left in [28, 40, 0] {
        let next = [house, tree, car(left), wall];
        let held = keeper.draw(1, Way::Kept, &[&next]).unwrap();
        same("kept", &held, &next);
    }
}

#[test]
fn what_stands_still_is_not_drawn_into_a_kept_picture() {
    let keeper = keeper(1);
    let [house, tree, wall] = world();
    keeper.draw(0, Way::Anew, &[&[house, wall]]).unwrap();
    let held = keeper.draw(0, Way::Kept, &[&[tree, car(20)]]).unwrap();
    same("without the tree", &held, &[house, wall, car(20)]);
    // drawn anew it starts from nothing
    let held = keeper.draw(0, Way::Anew, &[&[tree]]).unwrap();
    same("the tree alone", &held, &[tree]);
}

#[test]
fn a_pass_in_pieces_gives_the_same_picture() {
    let keeper = keeper(2);
    let [house, tree, wall] = world();
    let all = [house, tree, wall, car(20), car(44)];
    let pieces: [&[Plate]; 4] = [&[house, car(20)], &[tree], &[car(44)], &[wall]];
    for way in [Way::Whole, Way::Anew, Way::Kept] {
        let held = keeper.draw(1, way, &pieces).unwrap();
        same(&format!("{way:?}"), &held, &all);
    }
    // a piece without a draw is still the first or the last one
    let pieces: [&[Plate]; 3] = [&[], &[house, tree, wall, car(20), car(44)], &[]];
    for way in [Way::Anew, Way::Kept] {
        let held = keeper.draw(1, way, &pieces).unwrap();
        same(&format!("{way:?} between empty pieces"), &held, &all);
    }
}

#[test]
fn each_picture_is_kept_by_itself() {
    let keeper = keeper(4);
    let [house, tree, wall] = world();
    let own: [&[Plate]; 4] = [&[house], &[tree], &[wall], &[house, tree]];
    for (picture, plates) in (0..).zip(own) {
        keeper.draw(picture, Way::Anew, &[plates]).unwrap();
    }
    for (picture, plates) in (0..).zip(own) {
        let held = keeper.draw(picture, Way::Kept, &[&[]]).unwrap();
        same(&format!("picture {picture}"), &held, plates);
    }
}

#[test]
fn every_depth_comes_back_as_it_was() {
    let keeper = keeper(1);
    // one texel for each of so many steps from the far end to the near one
    let plates: Vec<Plate> = (0..SIZE * SIZE)
        .map(|number| {
            let (x, y) = (number % SIZE, number / SIZE);
            let step = u16::try_from(number * 16 + number / 256).unwrap();
            still([x, y, x + 1, y + 1], step)
        })
        .collect();
    keeper.draw(0, Way::Anew, &[&plates]).unwrap();
    let held = keeper.draw(0, Way::Kept, &[&[]]).unwrap();
    same("a depth", &held, &plates);
}

/// What is left of a file's FNV-1a digest once the one recorded for it is
/// taken off, zero where the file is the recorded one. Prints the line that
/// belongs in `together.digests` for the file as it is.
#[expect(
    clippy::print_stdout,
    reason = "a failing test shows the lines the record needs"
)]
fn digest((name, bytes): (&str, &[u8])) -> u64 {
    let digest = bytes.iter().fold(0xCBF2_9CE4_8422_2325, |digest, &byte| {
        (digest ^ u64::from(byte)).wrapping_mul(0x100_0000_01B3)
    });
    println!("{name} {digest:016x}");
    let recorded = include_str!("../together.digests")
        .lines()
        .find_map(|line| line.strip_prefix(name))
        .and_then(|digest| u64::from_str_radix(digest.trim(), 16).ok())
        .unwrap_or_default();
    digest ^ recorded
}

/// Fails where a source was changed and not compiled again. After a compile,
/// the lines this prints go into `together.digests`.
#[test]
fn the_compiled_shaders_belong_to_their_source() {
    // git may have written the sources with Windows line ends
    let plain = |source: &str| source.replace("\r\n", "\n");
    let together = plain(include_str!("../together.hlsl"));
    let plate = plain(include_str!("tests/plate.hlsl"));
    let files = [
        ("together.hlsl", together.as_bytes()),
        ("corners.dxil", TOGETHER.corners),
        ("depth.dxil", TOGETHER.depth),
        ("plate.hlsl", plate.as_bytes()),
        ("plate.dxil", PLATE),
    ];
    assert_eq!(files.map(digest), [0; 5]);
}
