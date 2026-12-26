//! Shares the game's drawing among more threads (BUILD-047). The game gives
//! it 5 of 16 and cuts a pass into 4 pieces at most, so its own thread, which
//! the whole frame waits for, does twice as much of it as any other and caps
//! a drive at some 70 fps.

pub mod share;

use std::sync::atomic::{AtomicBool, Ordering};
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

/// Whether the cut could not be changed, which is said once.
static CUT_FAILED: AtomicBool = AtomicBool::new(false);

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
            "{ours} threads are to draw on {processors} logical processors, in up to twice as many pieces"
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
    let order = share.frame(group.threads, group.pieces, group.rests);
    if let Err(error) = draw_threads::cut(order.cut)
        && !CUT_FAILED.swap(true, Ordering::Relaxed)
    {
        LOG.warning(&format!("{error}, so a pass is cut as the game has it"));
    }
    if let Some(threads) = order.threads
        && share.changes == 1
    {
        LOG.info(&format!(
            "{threads} threads draw now, where the game had {}",
            group.threads
        ));
    }
    order.threads
}

/// Writes the session's totals, for the summary at the end of the log.
pub fn write_summary() {
    let share = *SHARE.lock().unwrap_or_else(PoisonError::into_inner);
    let Some((share, games)) = share.and_then(|share| Some((share, share.games()?))) else {
        return;
    };
    LOG.info(&format!(
        "{} threads drew where the game has {games}, they were started anew {} times, and a frame had {} pieces at most",
        share.ours(),
        share.changes,
        share.most_pieces
    ));
}
