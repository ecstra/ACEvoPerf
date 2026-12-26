//! Whole frames of the sun's shadows with the rule and the shaders the mod
//! ships, against a stand in for the game.

use std::sync::Mutex;

use acevo_hook::still_shadows::rehearsal::{FARTHEST, Frame, Game, PICTURES, SHARES, Seen};
use acevo_hook::still_shadows::{self, News, Policy, Unfit};

use crate::rule::Turns;
use crate::shader::TOGETHER;

static TURNS: Mutex<Turns> = Mutex::new(Turns::new());

/// What was told, in the words of the log.
static TOLD: Mutex<Vec<String>> = Mutex::new(Vec::new());

const POLICY: Policy = Policy {
    choose: |look| TURNS.lock().unwrap().choose(look),
    news: |news| {
        let line = match news {
            News::Ready {
                pictures,
                size,
                bytes,
            } => format!("{pictures} of {size}, {bytes} bytes"),
            News::Unfit(why) if TURNS.lock().unwrap().tells(why) => why.to_string(),
            News::Unfit(_) => return,
            News::Stopped(why) => why.to_string(),
        };
        TOLD.lock().unwrap().push(line);
    },
};

const USUAL: Frame = Frame {
    camera: [3000.0, 20.0, -5000.0],
    light: 40.0,
    eyes: 1,
    size: 128.0,
    goes: true,
    ends_lists: true,
};

/// Which pictures left out what stands still, and which were drawn whole
/// with room to spare.
fn ways(seen: &[Seen]) -> ([bool; PICTURES], [bool; PICTURES]) {
    let of = |own: fn(&Seen) -> bool| {
        let mut ways = [false; PICTURES];
        for (way, seen) in ways.iter_mut().zip(seen) {
            *way = own(seen);
        }
        ways
    };
    (
        of(|seen| seen.left_out),
        of(|seen| seen.reaches > seen.serves),
    )
}

/// Holds what is true of every picture of every frame.
#[track_caller]
fn holds(frame: &Frame, seen: &[Seen]) {
    for (own, share) in seen.iter().zip(SHARES) {
        // a picture serves as far as the game says, whatever it holds
        assert_eq!(own.serves.to_bits(), (FARTHEST * share).to_bits());
        // and the lighting finds it where it was drawn, whatever the frame's own space is
        for (found, drawn) in own.middle.iter().zip(own.drawn_from) {
            assert!((found - drawn).abs() < 0.01, "{own:?}");
        }
        let [x, y, z] = [0, 1, 2].map(|axis| own.drawn_from[axis] - frame.camera[axis]);
        // the boxes are turned like the light, around the first direction
        let (sine, cosine) = frame.light.to_radians().sin_cos();
        let turned = [x, y * cosine - z * sine, y * sine + z * cosine];
        let [spare_x, spare_y, spare_z] = turned.map(f32::abs);
        let spare = own.reaches - own.serves + 0.01;
        // its box holds the one the camera needs now
        assert!(
            spare_x <= spare && spare_y <= spare && spare_z <= spare,
            "{own:?}"
        );
        // what the camera did not see is left out by the game's own way alone
        assert_eq!(own.unseen, own.reaches <= own.serves, "{own:?}");
    }
}

#[track_caller]
fn play(game: &Game, frame: &Frame) -> ([bool; PICTURES], [bool; PICTURES]) {
    let seen = game.play(frame).unwrap();
    holds(frame, &seen);
    ways(&seen)
}

const NONE: [bool; PICTURES] = [false; PICTURES];
const ALL: [bool; PICTURES] = [true; PICTURES];

/// Plays the usual frame until every picture was drawn anew and is kept, and
/// one more has begun its turns.
#[track_caller]
fn settle(game: &Game, frame: &Frame) {
    for _ in 0..3 {
        play(game, frame);
        game.wait().unwrap();
    }
    let (_, kept) = play(game, frame);
    assert_eq!(kept, ALL);
}

/// The mod takes the game's functions over once a process, so all of it is
/// one test, step by step.
#[test]
fn shadows_are_kept_from_frame_to_frame() {
    let game = Game::new(TOGETHER, POLICY, 128).unwrap();
    // nothing is known of the first frame, and the pictures are made in the second
    assert_eq!(play(&game, &USUAL), (NONE, NONE));
    assert_eq!(play(&game, &USUAL), (NONE, NONE));
    game.wait().unwrap();
    // then all are drawn anew at once, and what stands still is still drawn
    assert_eq!(play(&game, &USUAL), (NONE, ALL));
    assert_eq!(*TOLD.lock().unwrap(), ["3 of 128, 98304 bytes"]);

    // while the camera drives on, no two are drawn in one frame and each has its turn
    let mut frame = USUAL;
    let mut drawn = [0; PICTURES];
    for _ in 0..12 {
        frame.camera[0] += 0.4;
        frame.camera[2] -= 0.3;
        let (left_out, spare) = play(&game, &frame);
        assert_eq!(spare, ALL);
        assert!(left_out.iter().filter(|kept| !**kept).count() <= 1);
        for (drawn, kept) in drawn.iter_mut().zip(left_out) {
            *drawn += u32::from(!kept);
        }
    }
    assert_eq!(drawn, [4, 2, 2]);

    // a jump of 12 m is too far for the two nearer boxes alone, one of a kilometre for all
    settle(&game, &frame);
    frame.camera[1] += 12.0;
    let (left_out, _) = play(&game, &frame);
    assert_eq!(left_out[..2], [false, false]);
    settle(&game, &frame);
    frame.camera[1] += 1000.0;
    assert_eq!(play(&game, &frame), (NONE, ALL));

    // so is a turn of the light
    settle(&game, &frame);
    frame.light += 0.2;
    assert_eq!(play(&game, &frame), (NONE, ALL));

    // pictures whose lists never reached the card are drawn once more
    settle(&game, &frame);
    frame.light += 0.2;
    frame.goes = false;
    assert_eq!(play(&game, &frame), (NONE, ALL));
    frame.goes = true;
    assert_eq!(play(&game, &frame), (NONE, ALL));

    the_game_has_its_own_way(&game, frame);
}

#[track_caller]
fn the_game_has_its_own_way(game: &Game, usual: Frame) {
    // in a test that asks for it, and then all start over
    settle(game, &usual);
    still_shadows::rest(true);
    assert_eq!(play(game, &usual), (NONE, NONE));
    still_shadows::rest(false);
    assert_eq!(play(game, &usual), (NONE, ALL));

    // for two eyes and for pictures that are too large
    for (own, why) in [
        (Frame { eyes: 2, ..usual }, Unfit::Eyes(2)),
        (
            Frame {
                size: 4096.0,
                ..usual
            },
            Unfit::Size(4096.0),
        ),
    ] {
        settle(game, &usual);
        for _ in 0..3 {
            assert_eq!(play(game, &own), (NONE, NONE));
        }
        let told = TOLD.lock().unwrap();
        assert!(told.contains(&why.to_string()), "{told:?}");
    }

    // where a list goes on behind the pass, nothing is left out of it
    settle(game, &usual);
    let shared = Frame {
        ends_lists: false,
        ..usual
    };
    for _ in 0..3 {
        let (left_out, _) = play(game, &shared);
        assert_eq!(left_out, NONE);
    }
    let told = TOLD.lock().unwrap();
    assert!(told.contains(&Unfit::SharedList.to_string()), "{told:?}");
    drop(told);

    // another size has its own pictures made
    let smaller = Frame {
        size: 64.0,
        ..usual
    };
    settle(game, &smaller);
    let told = TOLD.lock().unwrap();
    let last = told.last().unwrap();
    assert_eq!(last, "3 of 64, 24576 bytes");
}
