//! Keeps a frame from standing still while old textures go back to the card
//! (BUG-034). About once a second the game's streamer makes textures anew in
//! another size, and three frames later the game gave back all the old ones
//! in one frame, which took up to 46 ms while driving. Here they stand in
//! line, and a frame gives back as many as fit in a millisecond.

pub mod shares;

use std::sync::{Mutex, MutexGuard, TryLockError};

use acevo_core::log::Feature;
use acevo_hook::old_memory::{self, Policy};

use crate::shares::Totals;

/// The name this crate's lines carry in the mod's log.
const LOG: Feature = Feature::new("old-memory");

/// Counted by the one thread that draws the game's frames, and read once as
/// the game exits.
static TOTALS: Mutex<Totals> = Mutex::new(Totals::new());

/// Has old textures and buffers stand in line, where the build is one the
/// mod holds the places of.
pub fn install() {
    let policy = Policy {
        go_on: shares::go_on,
        done: |share| {
            if let Some(mut totals) = totals() {
                totals.done(share);
            }
        },
        left_alone: |left| {
            LOG.warning(&format!(
                "the game made a new renderer while {left} textures and buffers of the old one still waited to be given back, so they are left alone"
            ));
        },
    };
    match old_memory::install(policy) {
        Ok(()) => LOG.info("old textures and buffers go back to the card a few in a frame"),
        Err(error) => LOG.warning(&format!(
            "{error}, so about once a second a frame gives back all old textures at once and takes longer"
        )),
    }
}

/// Writes the session's totals, for the summary at the end of the log.
pub fn write_summary() {
    if let Some(totals) = totals() {
        LOG.info(&totals.summary());
    }
}

/// The lock, or nothing where another thread holds it right now.
fn totals() -> Option<MutexGuard<'static, Totals>> {
    match TOTALS.try_lock() {
        Ok(totals) => Some(totals),
        Err(TryLockError::Poisoned(poisoned)) => Some(poisoned.into_inner()),
        Err(TryLockError::WouldBlock) => None,
    }
}
