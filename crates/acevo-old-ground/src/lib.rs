//! Keeps a frame from waiting while the game cleans up behind the car
//! (BUILD-048). Some twice a minute of a drive it drops a square of ground
//! that is no longer near, and the job every frame waits for gave the
//! square's file back to Windows right there, tens of megabytes at once,
//! which took 7 to 24 ms. Here a thread of the mod's own does.

pub mod summary;

use std::sync::OnceLock;

use acevo_core::aside::Aside;
use acevo_core::log::Feature;
use acevo_hook::old_ground::{self, File};

use crate::summary::summary;

/// The name this crate's lines carry in the mod's log.
const LOG: Feature = Feature::new("old-ground");

/// How many files may wait for the thread. The game keeps far fewer squares
/// at once.
const WAITING: usize = 64;

/// Set before the game hands anything over.
static ASIDE: OnceLock<Aside<File>> = OnceLock::new();

/// Has the files of old ground given back aside, where the build is one the
/// mod holds the place of.
pub fn install() {
    match Aside::start("acevo old ground", WAITING) {
        Ok(aside) => {
            if ASIDE.set(aside).is_err() {
                LOG.warning("the old ground is already looked after");
                return;
            }
        }
        Err(error) => {
            LOG.warning(&format!(
                "could not start the thread for old ground, {error}, so a frame waits now and then while its memory is given back"
            ));
            return;
        }
    }
    match old_ground::install(take) {
        Ok(()) => LOG.info("the memory of ground left behind is given back beside the frame"),
        Err(error) => LOG.warning(&format!(
            "{error}, so a frame waits now and then while the memory of old ground is given back"
        )),
    }
}

/// The game is done with a square's file.
fn take(file: File) {
    match ASIDE.get() {
        Some(aside) => aside.take(file),
        None => drop(file),
    }
}

/// Writes the session's totals, for the summary at the end of the log.
pub fn write_summary() {
    if let Some(aside) = ASIDE.get() {
        LOG.info(&summary(&aside.totals()));
    }
}
