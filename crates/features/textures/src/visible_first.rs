//! Has the game's texture streamer serve what is on the screen first. The game
//! ranks a road texture behind the camera above the one under the car, and it
//! promises room that other textures hold. Here the asks of each pass get a
//! rank of the mod's own, by what the graphics card reported, and the room
//! already taken is counted out.

mod hidden;
mod needs;
pub mod rule;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use acevo_core::log::Feature;
use acevo_hook::texture_order::{self, Pass, Policy};

use self::rule::Totals;

/// The name this fix's lines carry in the mod's log.
const LOG: Feature = Feature::new("textures/visible-first");

/// The session's totals. One pass runs at a time and no other thread takes
/// the lock before the game exits, so a pass never waits for it.
static TOTALS: Mutex<Totals> = Mutex::new(Totals::new());

static UNREAD_TOLD: AtomicBool = AtomicBool::new(false);

/// Has each pass ask for its order, where the build is one the mod holds the
/// places of.
pub fn install() {
    match texture_order::install(Policy {
        order,
        took,
        unread,
        hidden: hidden::is_hidden,
    }) {
        Ok(()) => LOG.info(
            "the textures on the screen get their room first, and what nobody sees of the player's car gets its finest detail last",
        ),
        Err(error) => LOG.warning(&format!(
            "{error}, so textures on the screen may stay blurry while others take their room"
        )),
    }
}

/// Writes the session's totals, for the summary at the end of the log.
pub fn write_summary() {
    LOG.info(&totals().summary());
}

fn totals() -> MutexGuard<'static, Totals> {
    TOTALS.lock().unwrap_or_else(PoisonError::into_inner)
}

fn order(pass: &Pass) -> Vec<u16> {
    totals().order(pass, Instant::now())
}

fn took(time: Duration) {
    totals().took(time);
}

/// A pass whose textures did not read as the mod knows them stays the game's.
fn unread() {
    if !UNREAD_TOLD.swap(true, Ordering::Relaxed) {
        LOG.warning(
            "a pass of the texture streamer could not be read, so it keeps the game's own order",
        );
    }
}
