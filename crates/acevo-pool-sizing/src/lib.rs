//! Keeps the texture pool and the mesh budget through a graphics change
//! (BUG-002). The game counts the memory in use while the old renderer still
//! waits to be freed, and sets memory aside for a world that is already
//! loaded, so it halved both pools for the rest of the session. The hook
//! frees the old renderer first, and this crate lowers the reserve by what
//! the world holds. The game's own sizing does the rest.

pub mod rule;

use std::sync::{Mutex, MutexGuard, PoisonError};

use acevo_core::log::Feature;
use acevo_hook::renderer_remake::{self, Coming, Policy};

use crate::rule::World;

/// The name this crate's lines carry in the mod's log.
const LOG: Feature = Feature::new("pool-sizing");

/// What the changes so far have shown. Only the game's thread that remakes
/// the renderer comes here, so the lock is never waited on.
static STATE: Mutex<State> = Mutex::new(State {
    world: World::new(),
    sizing_told: false,
});

struct State {
    world: World,
    /// Whether this change's sizing has its line, since the game sizes the
    /// meshes and the textures one after the other from the same number.
    sizing_told: bool,
}

/// Watches the game remake its renderer, where the build is one the mod
/// holds the places of.
pub fn install() {
    match renderer_remake::install(Policy {
        renderer_comes,
        remainder,
    }) {
        Ok(()) => LOG.info(
            "a graphics change frees the old renderer before the game sizes its texture pool and mesh budget",
        ),
        Err(error) => LOG.warning(&format!(
            "{error}, so a graphics change may shrink the texture pool as the game does it"
        )),
    }
}

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The game is about to build a renderer.
fn renderer_comes(coming: Coming) {
    let mut state = state();
    state.sizing_told = false;
    let Some(before_freeing) = coming.before_freeing else {
        state.world.first_renderer_comes(coming.remainder);
        return;
    };
    state.world.old_renderer_gone(coming.remainder);
    let held = state.world.held();
    drop(state);
    LOG.info(&rule::change_line(
        rule::freed(before_freeing, coming.remainder),
        held,
        renderer_remake::world_reserve_mb(),
    ));
}

/// The game asks what it may share between its meshes and its textures.
fn remainder(own: i64) -> i64 {
    let reserve = renderer_remake::world_reserve_mb().unwrap_or(0);
    let mut state = state();
    let corrected = state.world.corrected(own, reserve);
    let told = std::mem::replace(&mut state.sizing_told, true);
    drop(state);
    if !told && let Some(line) = rule::sizing_line(own, corrected) {
        LOG.info(&line);
    }
    corrected
}
