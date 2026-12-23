//! Keeps a deleted texture from taking the graphics card down (BUG-015).
//! Shaders find a texture by its number in one long list. The game gives a
//! deleted texture's number back and leaves its entry standing, so whoever
//! still names it has the card read memory that is gone, which ends the game
//! and at times hangs the whole machine. Here the entry is emptied first, as
//! the game itself fills the list when it starts, and reads as black.

pub mod tally;

use std::sync::{Mutex, MutexGuard, TryLockError};
use std::time::Instant;

use acevo_core::log::Feature;
use acevo_hook::texture_entries::{self, GivenBack, Policy};

use crate::tally::Tally;

/// The name this crate's lines carry in the mod's log.
const LOG: Feature = Feature::new("texture-entries");

/// Counted by the one thread that starts the game's frames, and read once as
/// the game exits.
static TALLY: Mutex<Tally> = Mutex::new(Tally::new());

/// Has each deleted texture's entry emptied, where the build is one the mod
/// holds the places of.
pub fn install() {
    match texture_entries::install(Policy { given_back }) {
        Ok(()) => LOG.info(
            "a deleted texture's entry is emptied, so a shader that still names it reads black and the graphics card does not fault",
        ),
        Err(error) => LOG.warning(&format!(
            "{error}, so the graphics card may fault on a texture the game has deleted"
        )),
    }
}

/// Writes the session's totals, for the summary at the end of the log.
pub fn write_summary() {
    if let Some(tally) = tally() {
        LOG.info(&tally.summary());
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

/// The game is about to give a number back.
fn given_back(entry: &GivenBack) {
    let start = Instant::now();
    entry.empty();
    let took = start.elapsed();
    let first = tally().is_some_and(|mut tally| tally.count(entry.frame, took));
    if first {
        LOG.info("the first deleted texture's entry was emptied");
    }
}
