//! Keeps a frame from waiting while a car is removed. On a server cars come
//! and go all the time, and the game took out all of one within a frame, which
//! took 17 ms and up to 30. Half of that is its animations and a good quarter
//! the small blocks of its materials, thousands of each. Here a thread of the
//! mod's own gives those back. Most of the rest was that the game copied every
//! car behind the one that went, and that all its materials went at once. Now
//! one car is copied, and the materials go over the next frames.

pub mod hook;
pub mod places;
pub mod summary;

use std::sync::OnceLock;

use base::aside::Aside;
use base::log::Feature;

use self::hook::{Part, sets};
use self::summary::{over_frames, summary};

/// The name this fix's lines carry in the mod's log.
const LOG: Feature = Feature::new("loading/async-car-unload");

/// How many parts may wait for the thread. A car has some hundred materials,
/// and a world that ends lets go of all its cars at once.
const WAITING: usize = 16_384;

/// Set before the game hands anything over.
static ASIDE: OnceLock<Aside<Part>> = OnceLock::new();

/// Has the parts of cars given back aside, where the build is one the mod
/// holds the places of.
pub fn install() {
    match Aside::start("acevo async car unload", WAITING) {
        Ok(aside) => {
            if ASIDE.set(aside).is_err() {
                LOG.warning("the cars that go are already looked after");
                return;
            }
        }
        Err(error) => {
            LOG.warning(&format!(
                "could not start the thread for cars that go, {error}, so a frame waits for each"
            ));
            return;
        }
    }
    match hook::install(take) {
        Ok(()) => LOG.info("a car that goes is given back beside the game"),
        Err(error) => LOG.warning(&format!("{error}, so a frame waits for each car that goes")),
    }
}

/// The game is done with a part of a car.
fn take(part: Part) {
    match ASIDE.get() {
        Some(aside) => aside.take(part),
        None => drop(part),
    }
}

/// Writes the session's totals, for the summary at the end of the log.
pub fn write_summary() {
    if let Some(aside) = ASIDE.get() {
        LOG.info(&summary(&aside.totals()));
        let (sets, longest) = sets::let_go();
        if let Some(line) = over_frames(sets, longest) {
            LOG.info(&line);
        }
    }
}
