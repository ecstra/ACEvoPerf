//! Has each frame show its own moment (BUG-028). The physics works in whole
//! steps of 3 ms, and the game showed whichever was the last, so the world
//! shook by up to a step against the car. The traffic moved by a clock the
//! game reads before it waits for the card, so it shook against the road.
//! Here the clock is read after the wait, the traffic goes by that, and the
//! physics' cars and with them the camera are moved to that same moment.

pub mod carry;
pub mod moments;

use std::sync::{Mutex, MutexGuard, TryLockError};

use acevo_core::log::Feature;
use acevo_hook::frame_moment::{self, Policy};

use crate::carry::carried;
use crate::moments::Moments;

/// The name this crate's lines carry in the mod's log.
const LOG: Feature = Feature::new("own-moment");

/// Used by the one thread that draws the game's frames, and read once as the
/// game exits.
static MOMENTS: Mutex<Moments> = Mutex::new(Moments::new());

/// Has every frame show its own moment, where the build is one the mod holds
/// the places of.
pub fn install() {
    let policy = Policy {
        frame: |frame| moments()?.frame(frame),
        step: |step| moments()?.step(step),
        car: carried,
    };
    match frame_moment::install(policy) {
        Ok(()) => LOG.info("each frame shows the cars and the road at its own moment"),
        Err(error) => LOG.warning(&format!(
            "{error}, so the road and the traffic shake by up to a step of the physics"
        )),
    }
}

/// Writes the session's totals, for the summary at the end of the log.
pub fn write_summary() {
    if let Some(moments) = moments() {
        LOG.info(&moments.summary());
        if let Some(stalls) = moments.stalls() {
            LOG.info(&stalls);
        }
    }
}

/// The lock, or nothing where another thread holds it right now.
fn moments() -> Option<MutexGuard<'static, Moments>> {
    match MOMENTS.try_lock() {
        Ok(moments) => Some(moments),
        Err(TryLockError::Poisoned(poisoned)) => Some(poisoned.into_inner()),
        Err(TryLockError::WouldBlock) => None,
    }
}
