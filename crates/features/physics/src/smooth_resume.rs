//! Has the world stand after a pause until the driving screen is built. The
//! game lets it go on at once and builds the screen meanwhile, which holds up
//! four frames by up to 165 ms, so the car jumped along the road each time the
//! player went on. Now the picture stands still for that half second as it did
//! in the pause, and then all goes on in smooth frames.
//!
//! A server's world cannot stand. There the building of a page stops between
//! two steps of its script, the frame goes on, and the next frames take the
//! rest of it, a few milliseconds each.

pub mod beside;
pub mod halt;
pub mod hook;
pub mod places;
pub mod wait;

use std::sync::{Mutex, MutexGuard, TryLockError};
use std::time::Instant;

use base::log::Feature;

use self::beside::Beside;
use self::hook::{Frame, Policy};
use self::wait::{Reason, Totals};

/// The name this fix's lines carry in the mod's log.
const LOG: Feature = Feature::new("physics/smooth-resume");

/// The wait under way, by when the player went on, and those before it.
struct Waits {
    since: Option<Instant>,
    totals: Totals,
    /// The pages built beside the frames, on servers.
    beside: beside::Totals,
}

/// Used by the game's own thread, and read once as the game exits.
static WAITS: Mutex<Waits> = Mutex::new(Waits {
    since: None,
    totals: Totals::new(),
    beside: beside::Totals::new(),
});

/// Has the world wait for the driving screen, where the build is one the mod
/// holds the places of.
pub fn install() {
    let policy = Policy {
        asked,
        goes_on,
        forgotten,
        built_beside,
    };
    match hook::install(policy) {
        Ok(()) => LOG.info("after a pause the world waits until the driving screen is built"),
        Err(error) => {
            return LOG.warning(&format!(
                "{error}, so the car jumps for half a second after each pause while the game builds its driving screen"
            ));
        }
    }
    match hook::install_beside() {
        Ok(()) => LOG.info(
            "on a server, where the world cannot wait, the driving screen is built beside the frames",
        ),
        Err(error) => LOG.warning(&format!(
            "{error}, so on a server a frame stands while the game builds its driving screen"
        )),
    }
}

/// Writes the session's totals, for the summary at the end of the log.
pub fn write_summary() {
    if let Some(waits) = waits() {
        LOG.info(&waits.totals.summary());
        if let Some(beside) = waits.beside.summary(hook::went_on_alone()) {
            LOG.info(&beside);
        }
    }
}

/// The lock, or nothing where another thread holds it right now.
fn waits() -> Option<MutexGuard<'static, Waits>> {
    match WAITS.try_lock() {
        Ok(waits) => Some(waits),
        Err(TryLockError::Poisoned(poisoned)) => Some(poisoned.into_inner()),
        Err(TryLockError::WouldBlock) => None,
    }
}

fn asked() -> bool {
    let Some(mut waits) = waits() else {
        return false;
    };
    waits.since = Some(Instant::now());
    true
}

fn goes_on(frame: Frame) -> bool {
    let (took, reason) = {
        let Some(mut waits) = waits() else {
            return true;
        };
        let Some(since) = waits.since else {
            return true;
        };
        let took = since.elapsed();
        let Some(reason) = wait::is_over(took, frame.loaded, frame.menu) else {
            return false;
        };
        waits.since = None;
        waits.totals.over(took, reason);
        (took, reason)
    };
    let took = took.as_secs_f64();
    LOG.info(&match reason {
        Reason::Built => format!("the world goes on, {took:.2} s after the player, with the driving screen built"),
        Reason::NoScreen => format!("the world goes on, {took:.2} s after the player, since no driving screen loaded"),
        Reason::TooLong => format!("the world goes on, {took:.2} s after the player, though the driving screen is still being built"),
    });
    true
}

fn forgotten() {
    if let Some(mut waits) = waits() {
        waits.since = None;
        waits.totals.forgotten();
    }
}

fn built_beside(page: Beside) {
    if let Some(mut waits) = waits() {
        waits.beside.add(&page);
    }
    if page.has_a_line() {
        LOG.info(&page.line(Instant::now()));
    }
}
