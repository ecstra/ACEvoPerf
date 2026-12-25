//! Keeps a frame from waiting while a texture loads (BUG-034). A loading
//! thread of the game's hands the graphics driver all tiles of a texture in
//! one call, for which the driver keeps a lock, and a frame that needed the
//! driver meanwhile stood still for up to 50 ms. Here they go in parts of
//! some half a millisecond each.

pub mod parts;

use acevo_core::log::Feature;
use acevo_hook::tile_placing::{self, Policy};

use crate::parts::Totals;

/// The name this crate's lines carry in the mod's log.
const LOG: Feature = Feature::new("tile-parts");

/// Counted by the game's loading threads, and read once as the game exits.
static TOTALS: Totals = Totals::new();

/// Has textures placed in parts, where the build is one the mod holds the
/// place of.
pub fn install() {
    let policy = Policy {
        next: parts::next,
        done: |placed| TOTALS.done(placed),
    };
    match tile_placing::install(policy) {
        Ok(()) => LOG.info("textures that load go to the graphics driver in small parts"),
        Err(error) => LOG.warning(&format!(
            "{error}, so a frame may wait for the graphics driver while a texture loads"
        )),
    }
}

/// Writes the session's totals, for the summary at the end of the log.
pub fn write_summary() {
    LOG.info(&TOTALS.summary());
}
