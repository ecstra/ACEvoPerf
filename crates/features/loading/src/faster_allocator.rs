//! Keeps the threads that load a world from standing in line for memory.
//! Windows' heap has one lock, and whoever holds it walks a list of every
//! hole of 32 KB and more, of which the game has 16,000. With 12 threads
//! loading, half their time went into the wait for it. Here the game's own
//! calls go to mimalloc, which has a heap for each thread. What lies unused
//! goes back to Windows on a thread of the mod's, so no frame waits for it.

pub mod hook;
pub mod summary;

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use base::log::Feature;

use self::hook::give_back;
use self::summary::summary;

/// The name this fix's lines carry in the mod's log.
const LOG: Feature = Feature::new("loading/faster-allocator");

/// How often new libraries are looked for. The game loads some of its own
/// once it knows the graphics card.
const LOOK_EVERY: Duration = Duration::from_secs(1);

/// At every how many of those looks the memory that lies unused goes back,
/// which is as often as mimalloc would have it.
const GIVE_BACK_EVERY: u32 = 4;

/// Stops the thread that does both, which goes on until the process ends.
static STOP: OnceLock<Sender<()>> = OnceLock::new();

/// How often memory went back, and the longest that took.
static GIVEN_BACK: Mutex<(u32, Duration)> = Mutex::new((0, Duration::ZERO));

/// Has the game's memory come from mimalloc, where the build is one the mod
/// knows.
pub fn install() {
    match hook::install() {
        Ok(libraries) => LOG.info(&format!(
            "the game's memory comes from mimalloc, and {libraries} libraries ask whose a piece is before they give it back"
        )),
        Err(error) => {
            LOG.warning(&format!(
                "{error}, so a world loads as slowly as without the mod"
            ));
            return;
        }
    }
    let (stop, stopped) = mpsc::channel();
    let started = thread::Builder::new()
        .name("acevo faster allocator".to_owned())
        .spawn(move || look_after(&stopped));
    match started {
        Ok(_) => {
            if STOP.set(stop).is_err() {
                LOG.warning("new libraries were already looked for");
            }
        }
        // mimalloc gives back what lies unused by itself then
        Err(error) => LOG.warning(&format!("could not look for new libraries, {error}")),
    }
}

/// Looks for new libraries, and gives back memory that lies unused.
fn look_after(stopped: &Receiver<()>) {
    // only here, since nobody else would do it
    give_back::leave_it_to_the_mod();
    for turn in (1..=GIVE_BACK_EVERY).cycle() {
        match stopped.recv_timeout(LOOK_EVERY) {
            Err(RecvTimeoutError::Timeout) => {}
            Ok(()) | Err(RecvTimeoutError::Disconnected) => return,
        }
        let new = hook::watch_libraries();
        if new > 0 {
            LOG.info(&format!("{new} more libraries ask whose a piece is"));
        }
        if turn == GIVE_BACK_EVERY {
            let start = Instant::now();
            give_back::now();
            let took = start.elapsed();
            let mut given = GIVEN_BACK.lock().unwrap_or_else(PoisonError::into_inner);
            *given = (given.0.saturating_add(1), given.1.max(took));
        }
    }
}

/// Writes which libraries gave back memory of the game's, for the summary at
/// the end of the log.
pub fn write_summary() {
    LOG.info(&summary(&hook::given_back_by_libraries()));
    let (times, longest) = *GIVEN_BACK.lock().unwrap_or_else(PoisonError::into_inner);
    LOG.info(&format!(
        "unused memory went back to Windows {times} times beside the game, the longest in {:.1} ms",
        longest.as_secs_f64() * 1_000.0
    ));
}
