//! Keeps the physics from standing still while it cleans up. Once or twice a
//! minute it is done with a whole group of solid shapes, and it deleted the
//! thousands in there within one step of 3 ms, which took 14 to 22. Here a
//! thread of the mod's own deletes them.

pub mod summary;

use std::sync::OnceLock;

use acevo_core::aside::Aside;
use acevo_core::log::Feature;
use acevo_hook::old_shapes::{self, Group};

use self::summary::summary;

/// The name this fix's lines carry in the mod's log.
const LOG: Feature = Feature::new("physics/async-cleanup");

/// How many groups may wait for the thread. A world that ends leaves far
/// fewer.
const WAITING: usize = 1_024;

/// Set before the physics hands anything over.
static ASIDE: OnceLock<Aside<Group>> = OnceLock::new();

/// Has old shapes deleted aside, where the build is one the mod holds the
/// place of.
pub fn install() {
    match Aside::start("acevo async cleanup", WAITING) {
        Ok(aside) => {
            if ASIDE.set(aside).is_err() {
                LOG.warning("the physics' old shapes are already looked after");
                return;
            }
        }
        Err(error) => {
            LOG.warning(&format!(
                "could not start the thread for old shapes, {error}, so the physics stands still for a moment as it deletes them"
            ));
            return;
        }
    }
    match old_shapes::install(take) {
        Ok(()) => LOG.info("solid shapes the physics is done with are deleted beside it"),
        Err(error) => LOG.warning(&format!(
            "{error}, so the physics stands still for a moment as it deletes old shapes"
        )),
    }
}

/// The physics is done with a group.
fn take(group: Group) {
    match ASIDE.get() {
        Some(aside) => aside.take(group),
        None => drop(group),
    }
}

/// Writes the session's totals, for the summary at the end of the log.
pub fn write_summary() {
    if let Some(aside) = ASIDE.get() {
        LOG.info(&summary(&aside.totals()));
    }
}
