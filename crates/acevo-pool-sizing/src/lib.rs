//! Keeps the texture pool and the mesh budget through a graphics change
//! (BUG-002). The game counts the memory in use while the old renderer still
//! waits to be freed, and sets memory aside for a world that is already
//! loaded, so it halved both pools for the rest of the session. This crate
//! corrects that count and frees nothing itself (BUG-006). The game's own
//! sizing does the rest. Where that needs a texture pool of another size, the
//! old one makes room first, so the card never holds both.

pub mod rule;

use std::sync::{Mutex, MutexGuard, PoisonError};

use acevo_core::log::Feature;
use acevo_hook::pool_remake;
use acevo_hook::renderer_remake::{self, Policy};

use crate::rule::Count;

/// The name this crate's lines carry in the mod's log.
const LOG: Feature = Feature::new("pool-sizing");

/// What the changes so far have shown. Only the game's thread that remakes
/// the renderer comes here, so the lock is never waited on.
static COUNT: Mutex<Count> = Mutex::new(Count::new());

/// Watches the game remake its renderer, where the build is one the mod
/// holds the places of.
pub fn install() {
    match renderer_remake::install(Policy {
        renderer_comes: |remainder| count().renderer_comes(remainder),
        remainder,
        settled,
    }) {
        Ok(()) => {
            LOG.info(
                "a graphics change keeps the texture pool and the mesh budget, since the old renderer and the loaded world are no longer counted against them",
            );
            if let Err(error) = pool_remake::make_room_first() {
                LOG.warning(&format!(
                    "{error}, so where a graphics change needs a texture pool of another size, the card holds the old one and the new one for a moment"
                ));
            }
        }
        Err(error) => LOG.warning(&format!(
            "{error}, so a graphics change may shrink the texture pool as the game does it"
        )),
    }
}

fn count() -> MutexGuard<'static, Count> {
    COUNT.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A new renderer has all it needs by now, and the old one is gone.
fn settled(remainder: i64) {
    let beyond = count().settled(remainder);
    if let Some(beyond) = beyond {
        LOG.info(&format!(
            "the new renderer has settled, {beyond:+} MB against the one at startup, which the next graphics change will not take for the world's"
        ));
    }
}

/// The game asks what it may share between its meshes and its textures.
fn remainder(own: i64) -> i64 {
    let sizing = count().sized(own, renderer_remake::world_reserve_mb());
    if let Some(change) = sizing.change {
        LOG.info(&rule::change_line(own, sizing.remainder, change));
    }
    sizing.remainder
}
