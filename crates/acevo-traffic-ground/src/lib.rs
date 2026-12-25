//! Keeps traffic cars from jumping as they come near (BUG-028). The game
//! sets a car within 50 m of the camera on what a ray found below it, and
//! keeps that when the car leaves. As the car came near again it stood on
//! the ground of its last visit for one frame, up to a metre off on hilly
//! roads. Here an answer only counts for the visit it was asked for in.

pub mod visits;

use std::sync::{LazyLock, Mutex, MutexGuard, TryLockError};

use acevo_core::log::Feature;
use acevo_hook::traffic_ground::{self, Policy};

use crate::visits::Visits;

/// The name this crate's lines carry in the mod's log.
const LOG: Feature = Feature::new("traffic-ground");

/// Used by the thread that draws and the physics' own, for a moment each,
/// and never waited for.
static VISITS: LazyLock<Mutex<Visits>> = LazyLock::new(Mutex::default);

/// Has old answers left aside, where the build is one the mod holds the
/// places of.
pub fn install() {
    let policy = Policy {
        pass: || {
            if let Some(mut visits) = visits() {
                visits.pass();
            }
        },
        counts: |car| visits().is_none_or(|mut visits| visits.counts(car)),
        answered: |car| {
            if let Some(mut visits) = visits() {
                visits.answered(car);
            }
        },
    };
    match traffic_ground::install(policy) {
        Ok(()) => LOG.info("traffic cars that come near again wait for the ground they are on"),
        Err(error) => LOG.warning(&format!(
            "{error}, so traffic cars jump for a frame as they come near again"
        )),
    }
}

/// Writes the session's totals, for the summary at the end of the log.
pub fn write_summary() {
    if let Some(visits) = visits() {
        LOG.info(&visits.summary());
    }
}

/// The lock, or nothing where another thread holds it right now.
fn visits() -> Option<MutexGuard<'static, Visits>> {
    match VISITS.try_lock() {
        Ok(visits) => Some(visits),
        Err(TryLockError::Poisoned(poisoned)) => Some(poisoned.into_inner()),
        Err(TryLockError::WouldBlock) => None,
    }
}
