//! The testbench, which plays the same drive back in the game for each
//! version of the mod. It has the game record free roam as it records the
//! other modes, and one key asks for the save, since free roam has no button
//! for it. Another key jumps about in a replay the same way each time. Only
//! the entry crate depends on this one, behind its `diag` feature, so a
//! player build never carries it.

pub mod jump_test;
pub mod save_key;

use std::sync::{Mutex, TryLockError};
use std::time::Instant;

use acevo_core::log::Feature;
use acevo_hook::pools;
use acevo_hook::replays::{self, Playing, Recording, Wish};
use acevo_hook::window::{self, Key, Sound};

use crate::jump_test::JumpTest;
use crate::save_key::SaveKey;

/// The name this crate's lines carry in the mod's log.
const LOG: Feature = Feature::new("testbench");

/// The keys that together save the drive, and the ones that start and stop
/// the jump test.
const SAVE_KEYS: [Key; 3] = [Key::Control, Key::Shift, Key::F9];
const JUMP_KEYS: [Key; 3] = [Key::Control, Key::Shift, Key::F8];

struct Bench {
    save: SaveKey,
    jumps: JumpTest,
}

/// What is under way, looked at by the game's thread alone, so the lock is
/// never waited on.
static BENCH: Mutex<Bench> = Mutex::new(Bench {
    save: SaveKey::new(),
    jumps: JumpTest::new(),
});

/// Watches the keys, where the build is one the mod holds the places of.
pub fn install() {
    match replays::install(step) {
        Ok(()) => {
            LOG.info(
                "the game records free roam too, Ctrl+Shift+F9 has it save the drive as a replay, and Ctrl+Shift+F8 starts the jump test in one",
            );
        }
        Err(error) => LOG.warning(&format!(
            "{error}, so no drive can be saved and no replay tested"
        )),
    }
}

/// Once a frame, on the game's own thread.
fn step(recording: &Recording, playing: Option<Playing>) -> Wish {
    let mut bench = match BENCH.try_lock() {
        Ok(bench) => bench,
        Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
        Err(TryLockError::WouldBlock) => return Wish::Nothing,
    };
    let now = Instant::now();
    let (wish, saved) = bench
        .save
        .step(now, window::keys_held(&SAVE_KEYS), recording);
    let (jump, jumped) =
        bench
            .jumps
            .step(now, window::keys_held(&JUMP_KEYS), playing, open_loads());
    drop(bench);
    let sounds = [
        saved.and_then(|news| {
            tell_of_save(news);
            sound_of_save(news)
        }),
        jumped.and_then(|news| {
            tell_of_jumps(news);
            sound_of_jumps(news)
        }),
    ];
    for sound in sounds.into_iter().flatten() {
        window::play(sound);
    }
    match (wish, jump) {
        (Wish::Nothing, Some(to)) => Wish::JumpTo(seconds(to)),
        (wish, _) => wish,
    }
}

/// The game takes a moment as a 32 bit float, which is exact to a
/// thousandth of a second over the 1,000 s a replay is long at most.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a rounding far below a frame"
)]
fn seconds(moment: f64) -> f32 {
    moment as f32
}

/// The loads the game has open, where the diagnostics hold its pools.
fn open_loads() -> Option<u32> {
    Some(pools::captured()?.texture_streamer()?.unfinished_jobs)
}

/// What the driver hears of a save, since nothing on the screen shows it.
fn sound_of_save(news: save_key::News) -> Option<Sound> {
    match news {
        save_key::News::TakenUp => Some(Sound::Done),
        save_key::News::NothingRecorded | save_key::News::TakenBack => Some(Sound::Refused),
        save_key::News::Asked { .. } | save_key::News::AlreadyAsked => None,
    }
}

/// What the driver hears of a jump test, its start and its end.
fn sound_of_jumps(news: jump_test::News) -> Option<Sound> {
    match news {
        jump_test::News::Started { .. } | jump_test::News::Done { .. } => Some(Sound::Done),
        jump_test::News::NoReplay | jump_test::News::Stopped { .. } => Some(Sound::Refused),
        jump_test::News::Jump { .. } => None,
    }
}

fn tell_of_save(news: save_key::News) {
    match news {
        save_key::News::Asked { seconds } => LOG.info(&format!(
            "asking the game to save the last {seconds:.0} s as a replay"
        )),
        save_key::News::NothingRecorded => {
            LOG.warning("the game has recorded nothing here, so there is nothing to save");
        }
        save_key::News::AlreadyAsked => {
            LOG.info("the game has a replay of its own to save, so this key press is left out");
        }
        save_key::News::TakenUp => {
            LOG.info("the game took the save up, and its own log says whether it was written");
        }
        save_key::News::TakenBack => LOG.warning(
            "the game did not save the replay in 5 s, so the mod takes the save back, and the game's own log says why",
        ),
    }
}

/// Each jump has its line before it is made, so the last line names the one
/// a crash came with.
fn tell_of_jumps(news: jump_test::News) {
    match news {
        jump_test::News::Started { length } => LOG.info(&format!(
            "the jump test starts, {} jumps in a replay of {length:.0} s",
            jump_test::JUMPS
        )),
        jump_test::News::NoReplay => {
            LOG.warning("no replay is playing, so there is nothing to jump about in");
        }
        jump_test::News::Jump {
            number,
            to,
            waited,
            open,
        } => {
            let open = open.map_or_else(|| "an unknown number of".to_owned(), |n| n.to_string());
            LOG.info(&format!(
                "jump {number} of {} to {to:.1} s, {:.1} s after the last, with {open} loads open",
                jump_test::JUMPS,
                waited.as_secs_f64()
            ));
        }
        jump_test::News::Stopped { jumps } => {
            LOG.warning(&format!("the jump test was stopped after {jumps} jumps"));
        }
        jump_test::News::Done { jumps } => {
            LOG.info(&format!("the jump test is done, {jumps} jumps made"));
        }
    }
}
