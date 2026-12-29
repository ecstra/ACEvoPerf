//! Has the cars load as quickly as the track. For a load the game borrows
//! threads from the drawing and the physics, so 3 for loading become 12 on a
//! processor with 16. It gave them back once the track was there, while the
//! player's car still had five seconds to go on the other three, in line
//! with the ground's own work. Here they stay until the load is complete.

use acevo_core::log::Feature;
use acevo_hook::load_threads;

/// The name this fix's lines carry in the mod's log.
const LOG: Feature = Feature::new("loading/multithreading");

/// Keeps the threads, where the build is one the mod holds the places of.
pub fn install() {
    match load_threads::keep_until_complete() {
        Ok(()) => LOG.info("the threads the game borrows for a load stay until the cars are there"),
        Err(error) => LOG.warning(&format!(
            "{error}, so the cars load on a few threads once the track is there"
        )),
    }
}
