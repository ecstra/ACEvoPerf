//! Ends the hang after free roam (BUG-001). Leaving free roam, the game
//! thread waits for a terrain task while that task waits for a slot in the
//! full texture tile pool, and slots come back only when the game thread
//! draws its next frame. Once frames have stopped for good, the stuck load is
//! cancelled through the game's own cancel path and the teardown carries on.

pub mod rule;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use acevo_core::events;
use acevo_core::log::Feature;
use acevo_hook::tile_wait::{self, SlotWait};
use acevo_hook::window;

use crate::rule::{Note, Rule, Watch};

/// The name this crate's lines carry in the mod's log.
const LOG: Feature = Feature::new("tile-wait");

/// The rule this build cancels by.
const RULE: Rule = if cfg!(feature = "safety-test") {
    Rule::SAFETY_TEST
} else {
    Rule::PLAYER
};

/// The thread whose window says whether the game has stopped, the game's
/// main thread, which draws the frames.
const GAME_THREAD: &str = "GameThread";

/// What the waits have seen. Every resource manager worker reports here, so
/// it sits behind a lock of the mod's own, held only for one decision.
static WATCH: Mutex<Watch> = Mutex::new(Watch::new());

/// The session's totals for the log's summary, counted without a lock so
/// a worker never waits on another for them.
static STOPS: AtomicU64 = AtomicU64::new(0);
static CANCELLED: AtomicU64 = AtomicU64::new(0);
static LONGEST_STILL_MS: AtomicU64 = AtomicU64::new(0);

/// Writes the session's totals, for the summary at the end of the log.
pub fn write_summary() {
    LOG.info(&rule::summary(
        STOPS.load(Ordering::Relaxed),
        CANCELLED.load(Ordering::Relaxed),
        Duration::from_millis(LONGEST_STILL_MS.load(Ordering::Relaxed)),
    ));
}

/// Watches the tile pool's slot wait, where the game is 0.10.1.
pub fn install() {
    match tile_wait::install(on_wait) {
        Ok(installed) => {
            LOG.info(&format!(
                "watching the texture tile pool's wait, cancelling a stuck load once frames stop for {:.1} s{}",
                RULE.stopped_after.as_secs_f64(),
                if RULE.needs_hung_window {
                    " and the game thread's window reads as hung"
                } else {
                    ", the safety test's rule"
                }
            ));
            if !installed.unwind_registered {
                LOG.warning(
                    "the stub's unwind data was not registered, so a stack walk stops at it",
                );
            }
        }
        Err(error) => LOG.warning(&format!(
            "{error}, so the guard against the hang after free roam stands down"
        )),
    }
}

/// One pass of a texture load through its wait for a free tile.
fn on_wait(wait: &SlotWait) {
    events::TILE_POOL_WAITS.add(1);
    let Some(counter) = wait.frame_counter() else {
        events::TILE_WAIT_COUNTER_UNREAD.add(1);
        return;
    };
    let now = Instant::now();
    let mut watch = WATCH.lock().unwrap_or_else(PoisonError::into_inner);
    let step = watch.observe(&RULE, now, counter, || {
        window::thread_window_hung(GAME_THREAD)
    });
    let stopped_ms = watch.stopped_for(now).map_or(0, |stopped| {
        u64::try_from(stopped.as_millis()).unwrap_or(u64::MAX)
    });
    drop(watch);
    events::TILE_WAIT_LONGEST_STOP_MS.report(stopped_ms);
    LONGEST_STILL_MS.fetch_max(stopped_ms, Ordering::Relaxed);
    if step.cancel {
        if wait.cancel() {
            CANCELLED.fetch_add(1, Ordering::Relaxed);
        } else {
            LOG.error("the load's cancel flag could not be written, so it keeps waiting");
        }
    }
    if let Some(note) = step.note {
        if matches!(note, Note::Stopped { .. }) {
            STOPS.fetch_add(1, Ordering::Relaxed);
        }
        LOG.write(note.level(), &note.line());
    }
}
