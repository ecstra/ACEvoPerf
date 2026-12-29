//! Has textures load while a few other loads are open. About once a second a
//! pass of the game's texture streamer loads what came into view, and only
//! where not one load of any kind is open. A third of the passes came with two
//! or three open, so textures that had their room stayed blurry for another
//! second. Here a few open loads no longer count, and the passes come four
//! times as often, since most blurry textures only waited for the next one.

pub mod passes;

use std::sync::{Mutex, MutexGuard, TryLockError};

use acevo_core::log::Feature;
use acevo_hook::texture_loads::{self, Policy};

use self::passes::Passes;

/// The name this fix's lines carry in the mod's log.
const LOG: Feature = Feature::new("textures/faster-streaming");

/// How many milliseconds after the end of a pass the next one is due, in
/// place of the game's 1,000. A pass keeps one of the loading threads busy
/// for some 15 ms, so more of them would win a tenth of a second at most for
/// more than twice the work.
const EVERY: u32 = 250;

/// Counted by the one thread that draws the game's frames, and read once as
/// the game exits.
static PASSES: Mutex<Passes> = Mutex::new(Passes::new());

/// Puts the rule in, where the build is one the mod holds the place of.
pub fn install() {
    let policy = Policy {
        may_load,
        every: EVERY,
    };
    match texture_loads::install(policy) {
        Ok(()) => LOG.info(&format!(
            "textures load while a few other loads are open, and the game looks for the ones that need more detail every {EVERY} ms in place of once a second"
        )),
        Err(error) => LOG.warning(&format!(
            "{error}, so the game looks for textures that need more detail once a second, and one open load of any kind holds them all up"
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
