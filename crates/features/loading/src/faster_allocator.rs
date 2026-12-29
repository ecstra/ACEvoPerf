//! Keeps the threads that load a world from standing in line for memory.
//! Windows' heap has one lock, and whoever holds it walks a list of every
//! hole of 32 KB and more, of which the game has 16,000. With 12 threads
//! loading, half their time went into the wait for it. Here the game's own
//! calls go to mimalloc, which has a heap for each thread.

pub mod summary;

use std::sync::OnceLock;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::Duration;

use acevo_core::log::Feature;
use acevo_hook::game_memory;

use self::summary::summary;

/// The name this fix's lines carry in the mod's log.
const LOG: Feature = Feature::new("loading/faster-allocator");

/// How often new libraries are looked for. The game loads some of its own
/// once it knows the graphics card.
const LOOK_EVERY: Duration = Duration::from_secs(1);

/// Stops the look for new libraries, which goes on until the process ends.
static STOP: OnceLock<Sender<()>> = OnceLock::new();

/// Has the game's memory come from mimalloc, where the build is one the mod
/// knows.
pub fn install() {
    match game_memory::install() {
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
        .spawn(move || look_for_libraries(&stopped));
    match started {
        Ok(_) => {
            if STOP.set(stop).is_err() {
                LOG.warning("new libraries were already looked for");
            }
        }
        Err(error) => LOG.warning(&format!("could not look for new libraries, {error}")),
    }
}

fn look_for_libraries(stopped: &Receiver<()>) {
    loop {
        match stopped.recv_timeout(LOOK_EVERY) {
            Err(RecvTimeoutError::Timeout) => {}
            Ok(()) | Err(RecvTimeoutError::Disconnected) => return,
        }
        let new = game_memory::watch_libraries();
        if new > 0 {
            LOG.info(&format!("{new} more libraries ask whose a piece is"));
        }
    }
}

/// Writes which libraries gave back memory of the game's, for the summary at
/// the end of the log.
pub fn write_summary() {
    LOG.info(&summary(&game_memory::given_back_by_libraries()));
}
