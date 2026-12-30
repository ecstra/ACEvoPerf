//! Keeps the threads that load a world from standing in line for memory.
//! Windows' heap has one lock, and whoever holds it walks a list of every
//! hole of 32 KB and more, of which the game has 16,000. With 12 threads
//! loading, half their time went into the wait for it. Here the game's own
//! calls go to mimalloc, which has a heap for each thread. What lies unused
//! goes back to Windows in small bites on a thread of the mod's, so no frame
//! waits for it.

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

/// How long after the last time the memory that lies unused goes back again.
/// What the game takes in every frame lies unused between two of them too,
/// and has to be asked for anew then, so it is not done more often.
const GIVE_BACK_EVERY: Duration = Duration::from_secs(15);

/// Stops both threads, which go on until the process ends.
static STOP: OnceLock<[Sender<()>; 2]> = OnceLock::new();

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
    let looks = start("acevo faster allocator", look_for_libraries);
    // apart from the other, since it may take seconds
    let gives = start("acevo unused memory", give_back_unused);
    if STOP.set([looks, gives]).is_err() {
        LOG.warning("the game's memory was already looked after");
    }
}

/// Starts a thread, and answers what stops it.
fn start(name: &str, work: fn(&Receiver<()>)) -> Sender<()> {
    let (stop, stopped) = mpsc::channel();
    let started = thread::Builder::new()
        .name(name.to_owned())
        .spawn(move || work(&stopped));
    if let Err(error) = started {
        LOG.warning(&format!("could not start the thread {name}, {error}"));
    }
    stop
}

/// Waits so long, and answers whether to go on.
fn goes_on(stopped: &Receiver<()>, after: Duration) -> bool {
    stopped.recv_timeout(after) == Err(RecvTimeoutError::Timeout)
}

fn look_for_libraries(stopped: &Receiver<()>) {
    while goes_on(stopped, LOOK_EVERY) {
        let new = hook::watch_libraries();
        if new > 0 {
            LOG.info(&format!("{new} more libraries ask whose a piece is"));
        }
    }
}

fn give_back_unused(stopped: &Receiver<()>) {
    // only here, since nobody else would do it
    if let Err(error) = give_back::leave_it_to_the_mod() {
        LOG.warning(&format!(
            "{error}, so a frame may wait as memory goes back to Windows"
        ));
        return;
    }
    while goes_on(stopped, GIVE_BACK_EVERY) {
        let start = Instant::now();
        give_back::now();
        let took = start.elapsed();
        let mut given = GIVEN_BACK.lock().unwrap_or_else(PoisonError::into_inner);
        *given = (given.0.saturating_add(1), given.1.max(took));
    }
}

/// Writes which libraries gave back memory of the game's, for the summary at
/// the end of the log.
pub fn write_summary() {
    LOG.info(&summary(&hook::given_back_by_libraries()));
    let (times, longest) = *GIVEN_BACK.lock().unwrap_or_else(PoisonError::into_inner);
    LOG.info(&format!(
        "unused memory went back to Windows {times} times in small bites, the longest in {:.1} s",
        longest.as_secs_f64()
    ));
}
