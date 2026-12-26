//! Has the physics' thread sleep while it waits (BUILD-047). The game has it
//! go round in a loop that reads the clock, which takes 99 percent of a core
//! in a drive for 0.8 ms of work in every 3. On a laptop that heat comes out
//! of the graphics card's clock.

pub mod naps;

use std::sync::{Mutex, MutexGuard, PoisonError, TryLockError};

use acevo_core::log::Feature;
use acevo_hook::physics_wait::{self, Policy, Slept};

use crate::naps::Naps;

/// The name this crate's lines carry in the mod's log.
const LOG: Feature = Feature::new("physics-rest");

/// The sleeps so far, looked at by the physics' thread alone until the
/// summary.
static NAPS: Mutex<Naps> = Mutex::new(Naps::new());

/// Has the physics sleep, where the build is one the mod holds the places
/// of and Windows has a timer fine enough.
pub fn install() {
    let policy = Policy {
        waits: |left| naps()?.plan(left),
        slept: woke,
        starts: |late| {
            if let Some(mut naps) = naps() {
                naps.starts(late);
            }
        },
    };
    match physics_wait::install(policy) {
        Ok(()) => LOG.info("the physics sleeps while it waits for its next step"),
        Err(error) => LOG.warning(&format!(
            "{error}, so the physics takes a whole core to wait, as the game has it"
        )),
    }
}

/// The sleeps, or nothing while the summary reads them.
fn naps() -> Option<MutexGuard<'static, Naps>> {
    match NAPS.try_lock() {
        Ok(naps) => Some(naps),
        Err(TryLockError::Poisoned(poisoned)) => Some(poisoned.into_inner()),
        Err(TryLockError::WouldBlock) => None,
    }
}

/// A sleep ended, on the physics' thread.
fn woke(slept: Slept) {
    let ends = naps().is_some_and(|mut naps| naps.woke(slept.asked, slept.took, slept.left));
    if ends {
        LOG.warning(
            "too many sleeps of the physics ended late on this machine, so it waits as the game has it from here on",
        );
    }
}

/// Writes the session's totals, for the summary at the end of the log.
pub fn write_summary() {
    let naps = *NAPS.lock().unwrap_or_else(PoisonError::into_inner);
    if naps.steps == 0 {
        return;
    }
    LOG.info(&format!(
        "the physics made {} steps and slept {} times for {:.0} s in all, {} sleeps ended behind their step, {} steps started over 0.1 ms late and {:.1} ms at most{}",
        naps.steps,
        naps.naps,
        naps.slept / 1e3,
        naps.late,
        naps.behind,
        naps.most_behind,
        if naps.stands_down() {
            ", and it stopped sleeping for that"
        } else {
            ""
        }
    ));
}
