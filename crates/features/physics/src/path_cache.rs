//! Keeps the paths people walk on. The game knows how far somebody has walked
//! and looks for the place by walking the path from the start of its piece,
//! point by point, twice in each frame for each of them. The path never
//! changes, so the lengths of those steps are kept from the first time.

pub mod hook;
pub mod places;
pub mod steps;

use std::sync::{LazyLock, Mutex, MutexGuard, TryLockError};

use base::log::Feature;

use self::hook::Policy;
use self::steps::Kept;

/// The name this fix's lines carry in the mod's log.
const LOG: Feature = Feature::new("physics/path-cache");

/// Used by the frame's own thread, and read once as the game exits.
static KEPT: LazyLock<Mutex<Kept>> = LazyLock::new(Mutex::default);

/// Has the steps of each path kept, where the build is one the mod holds the
/// places of.
pub fn install() {
    let policy = Policy {
        part: |path, way| kept()?.part(path, way.piece, &way.print, way.before, way.wanted),
        measured: |path, way, steps, same| {
            if !same {
                hook::stand_down();
                LOG.warning(
                    "a place on a path is not where the game has it, so the game walks its paths step by step again",
                );
            } else if let Some(mut kept) = kept() {
                kept.keep(path, way.piece, way.print, steps);
            }
        },
    };
    match hook::install(policy) {
        Ok(()) => LOG.info("the paths people walk on are measured once"),
        Err(error) => LOG.warning(&format!(
            "{error}, so the paths people walk on are measured anew in every frame"
        )),
    }
}

/// Writes the session's totals, for the summary at the end of the log.
pub fn write_summary() {
    if let Some(kept) = kept() {
        LOG.info(&format!(
            "somebody on a path was looked for {} times, and {} pieces of paths were measured for it",
            kept.asked, kept.measured
        ));
    }
}

/// The lock, or nothing where another thread holds it right now.
fn kept() -> Option<MutexGuard<'static, Kept>> {
    match KEPT.try_lock() {
        Ok(kept) => Some(kept),
        Err(TryLockError::Poisoned(poisoned)) => Some(poisoned.into_inner()),
        Err(TryLockError::WouldBlock) => None,
    }
}
