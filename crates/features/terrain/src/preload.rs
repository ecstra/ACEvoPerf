//! Has the free roam ground complete as the drive begins. The game lays it
//! out with its plants in about a thousand pieces and works on four of them at
//! once, whatever the threads it has. That takes six seconds, and a load that
//! has its car there after two let the player see the rest of it come. Now
//! and then the game waited for all of it, and the load took four seconds
//! longer. Here sixteen are at work until all of it was there once, and the
//! game's own four after that.

pub mod hurry;

use std::sync::{Mutex, MutexGuard, TryLockError};
use std::time::Instant;

use acevo_core::log::Feature;
use acevo_hook::ground_pieces::{self, Policy};

use self::hurry::Grounds;

/// The name this fix's lines carry in the mod's log.
const LOG: Feature = Feature::new("terrain/preload");

/// Used by the thread that lays the ground out right then, and read once as
/// the game exits.
static GROUNDS: Mutex<Grounds> = Mutex::new(Grounds::new());

/// Has a new ground laid out in a hurry, where the build is one the mod holds
/// the places of.
pub fn install() {
    match ground_pieces::install(Policy { made, hurries }) {
        Ok(()) => LOG.info("a new ground is laid out sixteen pieces at once until it is complete"),
        Err(error) => LOG.warning(&format!(
            "{error}, so the ground is still laid out as the drive begins"
        )),
    }
}

/// Writes how long each ground took, for the summary at the end of the log.
pub fn write_summary() {
    if let Some(grounds) = grounds() {
        LOG.info(&grounds.summary(Instant::now()));
    }
}

fn made() {
    if let Some(mut grounds) = grounds() {
        grounds.made(Instant::now());
    }
}

fn hurries() -> bool {
    grounds().is_some_and(|mut grounds| grounds.hurry.hurries(Instant::now()))
}

/// The lock, or nothing where another thread holds it right now.
fn grounds() -> Option<MutexGuard<'static, Grounds>> {
    match GROUNDS.try_lock() {
        Ok(grounds) => Some(grounds),
        Err(TryLockError::Poisoned(poisoned)) => Some(poisoned.into_inner()),
        Err(TryLockError::WouldBlock) => None,
    }
}
