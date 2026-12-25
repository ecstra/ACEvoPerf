//! Has textures load while a few other loads are open (BUG-023). About once
//! a second a pass of the game's texture streamer loads what came into view,
//! and only where not one load of any kind is open. A third of the passes
//! came with two or three open, so textures that had their room stayed blurry
//! for another second. Here a few open loads no longer count.

pub mod passes;

use std::sync::{Mutex, MutexGuard, TryLockError};

use acevo_core::log::Feature;
use acevo_hook::texture_loads::{self, Policy};

use crate::passes::Passes;

/// The name this crate's lines carry in the mod's log.
const LOG: Feature = Feature::new("texture-loads");

/// Counted by the one thread that draws the game's frames, and read once as
/// the game exits.
static PASSES: Mutex<Passes> = Mutex::new(Passes::new());

/// Puts the rule in, where the build is one the mod holds the place of.
pub fn install() {
    match texture_loads::install(Policy { may_load }) {
        Ok(()) => LOG.info("textures load while a few other loads are open"),
        Err(error) => LOG.warning(&format!(
            "{error}, so one open load of any kind holds up all textures for a second"
        )),
    }
}

/// Writes the session's totals, for the summary at the end of the log.
pub fn write_summary() {
    if let Some(passes) = passes() {
        LOG.info(&passes.summary());
    }
}

/// The lock, or nothing where another thread holds it right now.
fn passes() -> Option<MutexGuard<'static, Passes>> {
    match PASSES.try_lock() {
        Ok(passes) => Some(passes),
        Err(TryLockError::Poisoned(poisoned)) => Some(poisoned.into_inner()),
        Err(TryLockError::WouldBlock) => None,
    }
}

/// A pass came due with so many loads open.
fn may_load(open: u32) -> bool {
    if let Some(mut passes) = passes() {
        passes.count(open);
    }
    passes::may_load(open)
}
