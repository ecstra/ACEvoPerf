//! Has the car's mirrors drawn less often where hardly anything of them can
//! be seen. From behind the car each is some 25 pixels wide, and for that the
//! card drew all of the world behind it 60 times a second, which took 0.9 ms
//! of every frame. The game plans how often by itself and smooths the frames
//! between, so all that changes is its number.

pub mod hook;
pub mod places;
pub mod rule;

use std::sync::{Mutex, MutexGuard, TryLockError};

use base::log::Feature;

use self::hook::Policy;
use self::rule::{News, Tally};

/// The name this fix's lines carry in the mod's log.
const LOG: Feature = Feature::new("rendering/cheaper-mirrors");

/// Counted by the game's own thread alone, and read once as the game exits.
static TALLY: Mutex<Tally> = Mutex::new(Tally::new());

/// Has far mirrors take turns, where the build is one the mod holds the
/// place of.
pub fn install() {
    let policy = Policy {
        rate: rule::rate,
        planned: |look, drawn| {
            match tally().and_then(|mut tally| tally.frame(look, drawn)) {
                Some(News::Far(distance)) => LOG.info(&format!(
                    "the mirrors are {distance:.1} m from the camera, so they are drawn 20 times a second while they are that far"
                )),
                Some(News::Strange(distance)) => LOG.warning(&format!(
                    "the mirrors are said to be {distance:.1} m from the camera, which makes no sense, so they are drawn as the game has them while that is so"
                )),
                None => {}
            }
        },
    };
    match hook::install(policy) {
        Ok(()) => LOG.info("mirrors that are far from the camera are to be drawn less often"),
        Err(error) => LOG.warning(&format!(
            "{error}, so the mirrors are drawn as often from behind the car as from its seat"
        )),
    }
}

/// Writes the session's totals, for the summary at the end of the log.
pub fn write_summary() {
    if let Some(summary) = tally().and_then(|tally| tally.summary()) {
        LOG.info(&summary);
    }
}

/// The lock, or nothing where another thread holds it right now.
fn tally() -> Option<MutexGuard<'static, Tally>> {
    match TALLY.try_lock() {
        Ok(tally) => Some(tally),
        Err(TryLockError::Poisoned(poisoned)) => Some(poisoned.into_inner()),
        Err(TryLockError::WouldBlock) => None,
    }
}
