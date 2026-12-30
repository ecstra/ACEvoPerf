//! Keeps the road there as the player gets back into the car. The game lets go
//! of the finer shapes of each model the camera has not shown for two seconds,
//! and of all of them at once as the camera jumps. What is left of a road then
//! lies below the ground. So after a walk the road around the car was missing
//! until it had loaded again. Here a piece of road keeps the shapes it has for
//! as long as the game knows of it, which is about a kilometre around the
//! camera.

pub mod hook;
pub mod places;

use std::sync::atomic::{AtomicU64, Ordering};

use base::log::Feature;

/// The name this fix's lines carry in the mod's log.
const LOG: Feature = Feature::new("terrain/road-cache");

/// How often a road was to lose a shape, counted on the thread that draws.
static KEPT: AtomicU64 = AtomicU64::new(0);

/// Has roads keep their shapes, where the build is one the mod holds the
/// places of.
pub fn install() {
    match hook::install(kept) {
        Ok(()) => LOG.info("roads keep their detail while the camera looks elsewhere"),
        Err(error) => LOG.warning(&format!(
            "{error}, so the road is missing for a moment as you get back into the car"
        )),
    }
}

fn kept() {
    KEPT.fetch_add(1, Ordering::Relaxed);
}

/// Writes the session's totals, for the summary at the end of the log.
pub fn write_summary() {
    LOG.info(&line(KEPT.load(Ordering::Relaxed)));
}

fn line(kept: u64) -> String {
    format!("the game went to drop the detail of a road {kept} times, and it was kept")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_counts_what_was_kept() {
        kept();
        kept();
        let line = line(KEPT.load(Ordering::Relaxed));
        assert!(line.contains("a road 2 times"), "{line}");
    }
}
