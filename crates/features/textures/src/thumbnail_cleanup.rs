//! Gives the texture memory of the car selection back. The game loads a
//! picture for each of its car models as that page opens and keeps them in a
//! store, 278 MB. It empties the store before a race and forgets it before
//! free roam, and there the vehicle picker of a garage and the map fill it
//! again, so the world went without that memory until the game was quit. Here
//! the game empties it before every world and as every drive begins or goes
//! on, with its own function for it. The map shows none of them and had its
//! own pieces wait for seconds behind them, so for it they are left out.
//!
//! In free roam the pictures wait for room the world's textures have, and the
//! game takes two seconds to give that up once it has decided to. As the
//! store fills it is given up at once.

pub mod tally;

use std::sync::{Mutex, MutexGuard, TryLockError};
use std::time::Duration;

use acevo_core::log::Feature;
use acevo_hook::car_pictures::{self, Emptied, Policy};
use acevo_hook::texture_loads;

use self::tally::Tally;

/// The name this fix's lines carry in the mod's log.
const LOG: Feature = Feature::new("textures/thumbnail-cleanup");

/// For how long after a picture was asked for the world's textures give their
/// room up at once. It is as long as the game has them keep it, so after that
/// its own time makes no difference.
const ROOM_FOR: Duration = Duration::from_secs(2);

/// Counted by the one thread that runs the game's loop, and read once as the
/// game exits.
static TALLY: Mutex<Tally> = Mutex::new(Tally::new());

/// Has the store emptied before every world and as every drive begins, where
/// the build is one the mod holds the places of.
pub fn install() {
    let policy = Policy {
        emptied,
        left_out,
        loads,
    };
    if let Err(error) = car_pictures::install(policy) {
        LOG.warning(&format!(
            "{error}, so the car selection's pictures stay in texture memory once it was opened"
        ));
        return;
    }
    LOG.info(
        "the pictures of the car selection are let go of before every world loads and as every drive begins, as the game does before a race",
    );
    if let Err(error) = texture_loads::listen() {
        LOG.warning(&format!(
            "{error}, so in free roam the pictures wait two seconds for the room of the world's textures"
        ));
    }
}

/// Writes the session's totals, for the summary at the end of the log.
pub fn write_summary() {
    if let Some(tally) = tally() {
        LOG.info(&tally.summary());
    }
}

/// The lock, or nothing where another thread holds it right now.
fn tally() -> Option<MutexGuard<'static, Tally>> {
    match TALLY.try_lock() {
        Ok(tally) => Some(tally),
        Err(TryLockError::Poisoned(poisoned)) => Some(poisoned.into_inner()),
        Err(TryLockError::WouldBlock) => None,
    }
}

/// The map was not given a picture it asked for.
fn left_out() {
    if let Some(line) = tally().and_then(|mut tally| tally.leave_out()) {
        LOG.info(line);
    }
}

/// The game loads one of the pictures, as it does for all cars in a row.
fn loads() {
    if texture_loads::free_at_once(ROOM_FOR) != Some(true) {
        return;
    }
    if let Some(line) = tally().and_then(|mut tally| tally.make_room()) {
        LOG.info(line);
    }
}

/// The game emptied its store.
fn emptied(emptied: Emptied) {
    let line = tally().and_then(|mut tally| tally.count(emptied));
    if let Some(line) = line {
        LOG.info(&line);
    }
}
