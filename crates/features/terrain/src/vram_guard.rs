//! Keeps the free roam ground from running the texture pool over. Near a new
//! square of the ground the game loads its finer levels whole, without a look
//! at the pool, where the texture streamer keeps 64 MB free. The finest is
//! 72 MB. Here the square waits until its level fits, and the streamer keeps
//! that much more free until then.
//!
//! With `streaming` the two finest levels come in parts, which fit. They
//! come whole where that one is switched off or has stepped aside, and there
//! this is what keeps the pool from running over.

pub mod rule;

use std::sync::{Mutex, MutexGuard, TryLockError};
use std::time::Instant;

use acevo_core::log::Feature;
use acevo_hook::ground_loads::{self, GroundLoad, Policy};

use self::rule::{Ask, MARGIN, Room};

/// The name this fix's lines carry in the mod's log.
const LOG: Feature = Feature::new("terrain/vram-guard");

/// The squares that wait. The thread that builds the game's frame asks for
/// them and one of its loading threads for the margin, and neither ever
/// waits for the other.
static ROOM: Mutex<Room> = Mutex::new(Room::new());

/// Has the ground ask before it loads, where the build is one the mod holds
/// the places of.
pub fn install() {
    match ground_loads::install(Policy { may_load, margin }) {
        Ok(()) => LOG.info(
            "the free roam ground loads its finer levels only once the texture pool has room for them",
        ),
        Err(error) => LOG.warning(&format!(
            "{error}, so the free roam ground may run the texture pool over"
        )),
    }
}

/// Writes the session's totals, for the summary at the end of the log.
pub fn write_summary() {
    if let Some(room) = room() {
        LOG.info(&room.summary());
    }
}

/// The lock, or nothing where the other thread holds it right now.
fn room() -> Option<MutexGuard<'static, Room>> {
    match ROOM.try_lock() {
        Ok(room) => Some(room),
        Err(TryLockError::Poisoned(poisoned)) => Some(poisoned.into_inner()),
        Err(TryLockError::WouldBlock) => None,
    }
}

/// The game is about to load a square's finer level. It asks again on the
/// next frame for one that waits, so a lock that is taken costs a frame.
fn may_load(load: &GroundLoad) -> bool {
    let Some(mut room) = room() else {
        return false;
    };
    let answer = room.ask(
        Instant::now(),
        &Ask {
            square: load.texture,
            first: load.first,
            needs: load.needs,
            free: load.free,
            frame: load.frame,
        },
    );
    drop(room);
    if let Some(waited) = answer.waits_long {
        LOG.warning(&format!(
            "a square of the ground has waited {:.0} s for {} MB in the texture pool, which has {} MB free, so it stays at its coarser level until there is room",
            waited.as_secs_f64(),
            load.needs / 16,
            load.free / 16
        ));
    }
    answer.may_load
}

fn margin(frame: u32) -> u32 {
    room().map_or(MARGIN, |room| room.margin(frame))
}
