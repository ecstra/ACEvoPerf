//! The sums behind everything that moves. For every car, person, wheel and
//! box around them the game multiplies matrices, tens of thousands of times
//! in a frame, and fetches and stores each of their numbers one by one, so
//! that most of the time goes by waiting for its own memory. Here the same
//! sums are done four numbers at a time, with the same result to the last
//! bit.

pub mod hook;
pub mod places;
pub mod sums;

use base::log::Feature;

/// The name this fix's lines carry in the mod's log.
const LOG: Feature = Feature::new("rendering/fast-math");

/// Does the game's sums for it, where the build is one the mod holds the
/// places of.
pub fn install() {
    match hook::install() {
        Ok(tried) => LOG.info(&format!(
            "two matrices are multiplied in {:.0} ns, where the game takes {:.0}, with the same result",
            tried.ours, tried.theirs
        )),
        Err(error) => LOG.warning(&format!(
            "{error}, so the game multiplies its matrices one number at a time"
        )),
    }
}
