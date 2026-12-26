//! Shares the game's drawing among more threads (BUILD-047). The game gives
//! it 5 of 16, so its own thread, which the whole frame waits for, does
//! twice as much of it as any other and caps a drive at some 70 fps.
//!
//! The game also cuts a pass into 4 pieces at most, and that has to stay. A
//! pass has a record with room for four, and the name of the pass right
//! behind the fifth, so a sixth piece ends the game.

pub mod share;

use std::sync::{Mutex, PoisonError, TryLockError};

use acevo_core::log::Feature;
use acevo_hook::draw_threads::{self, Group};
use acevo_hook::process;

use crate::share::{Share, threads};

/// The name this crate's lines carry in the mod's log.
const LOG: Feature = Feature::new("draw-threads");

/// The group from frame to frame, looked at by the game's own thread alone
/// until the summary.
static SHARE: Mutex<Option<Share>> = Mutex::new(None);

/// Has more threads draw, where the build is one the mod holds the places
/// of and the processor has room for them.
pub fn install() {
    let Some(processors) = process::processors() else {
        LOG.warning(
            "the number of processors could not be read, so as many threads draw as the game says",
        );
        return;
    };
    let Some(ours) = threads(processors) else {
        LOG.info(&format!(
            "{processors} logical processors have no room for more threads that draw, so the game's number stays"
        ));
        return;
    };
    *SHARE.lock().unwrap_or_else(PoisonError::into_inner) = Some(Share::new(ours));
    match draw_threads::install(frame) {
        Ok(()) => LOG.info(&format!(
            "{ours} threads are to draw on {processors} logical processors"
        )),
        Err(error) => LOG.warning(&format!(
            "{error}, so as many threads draw as the game says"
        )),
    }
}

/// Once a frame, on the game's own thread.
fn frame(group: Group) -> Option<usize> {
    let mut share = match SHARE.try_lock() {
        Ok(share) => share,
        Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
        Err(TryLockError::WouldBlock) => return None,
    };
    let share = share.as_mut()?;
    let threads = share.frame(group.threads, group.rests)?;
    if share.changes == 1 {
        LOG.info(&format!(
            "{threads} threads draw now, where the game had {}",
            group.threads
        ));
    }
    Some(threads)
}

/// Writes the session's totals, for the summary at the end of the log.
pub fn write_summary() {
    let share = *SHARE.lock().unwrap_or_else(PoisonError::into_inner);
    let Some((share, games)) = share.and_then(|share| Some((share, share.games()?))) else {
        return;
    };
    LOG.info(&format!(
        "{} threads drew where the game has {games}, and they were started anew {} times",
        share.ours(),
        share.changes
    ));
}
