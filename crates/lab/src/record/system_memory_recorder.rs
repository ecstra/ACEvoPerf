//! Writes down the system memory the card can reach, for `system_memory` to
//! lay out. Whoever takes a block only copies into a queue, and a thread of
//! its own does the rest and asks Windows how much it counts. It only runs
//! inside the game, so a launch proves it, beside the tests of
//! `system_memory` and of the hook.

use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use base::log::WallClock;
use engine::clock;
use engine::dxgi::{self, Adapter};
use engine::process::module_at;

use crate::hook::system_memory::{self, Listener, Taken};
use crate::record::LOG;
use crate::record::exceptions::frame_text;
use crate::record::sampler::pick;
use crate::record::system_memory::{Known, SYSTEM_MEMORY};

/// How often Windows is asked how much it counts, the first while the game
/// starts, which takes most of it within a second, and the second after that.
const START: Duration = Duration::from_secs(120);
const EVERY_AT_THE_START: Duration = Duration::from_millis(10);
const EVERY: Duration = Duration::from_millis(250);

/// The most blocks that wait for the thread.
const QUEUE: usize = 4_096;

/// What the hook hands over, each with the performance counter and the time.
enum Heard {
    Taken(i64, WallClock, Taken),
    Gone(i64, WallClock, u32),
}

/// The running thread, which runs until the process ends.
struct Running {
    queue: SyncSender<Heard>,
    _thread: JoinHandle<()>,
}

static RUNNING: OnceLock<Running> = OnceLock::new();

/// Blocks that found the queue full.
static DROPPED: AtomicU64 = AtomicU64::new(0);

/// The summary as it stood last, for the end of the log.
static SUMMARY: Mutex<Option<String>> = Mutex::new(None);

/// Starts the thread and the listening, writing into the session folder
/// `folder`. The sooner the better, since the game takes most of it as it
/// makes its renderer.
pub fn install(folder: &Path) {
    let file = match create(folder) {
        Ok(file) => file,
        Err(error) => {
            LOG.warning(&format!(
                "could not make {}, {error}, so the system memory goes unwritten",
                SYSTEM_MEMORY.0
            ));
            return;
        }
    };
    let (queue, heard) = mpsc::sync_channel(QUEUE);
    let spawned = thread::Builder::new()
        .name("acevo-diag system memory".to_owned())
        .spawn(move || run(file, &heard));
    let thread = match spawned {
        Ok(thread) => thread,
        Err(error) => {
            LOG.warning(&format!(
                "could not start writing down the system memory, {error}"
            ));
            return;
        }
    };
    let running = Running {
        queue,
        _thread: thread,
    };
    if RUNNING.set(running).is_err() {
        LOG.warning("the system memory was already written down");
        return;
    }
    let listener = Listener {
        taken: |block| hand_over(Heard::Taken(now(), clock::local_time(), block)),
        gone: |number| hand_over(Heard::Gone(now(), clock::local_time(), number)),
    };
    match system_memory::install(listener) {
        Ok(calls) => LOG.info(&format!(
            "each block of system memory taken through one of {calls} calls of Direct3D is written down"
        )),
        Err(error) => LOG.warning(&format!(
            "{error}, so nobody hears who takes system memory for the card"
        )),
    }
}

/// Writes the session's totals, for the summary at the end of the log.
pub fn write_summary() {
    let summary = SUMMARY.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(summary) = summary.as_ref() {
        LOG.info(summary);
    }
    let dropped = DROPPED.load(Ordering::Relaxed);
    if dropped > 0 {
        LOG.info(&format!(
            "{dropped} blocks of system memory came too fast to be written down"
        ));
    }
}

fn now() -> i64 {
    clock::performance_counter().unwrap_or(0)
}

fn hand_over(heard: Heard) {
    let taken = RUNNING
        .get()
        .is_some_and(|running| running.queue.try_send(heard).is_ok());
    if !taken {
        DROPPED.fetch_add(1, Ordering::Relaxed);
    }
}

fn create(folder: &Path) -> io::Result<BufWriter<File>> {
    let (name, header) = SYSTEM_MEMORY;
    let mut file = BufWriter::new(File::create(folder.join(name))?);
    file.write_all(header.as_bytes())?;
    Ok(file)
}

fn run(mut file: BufWriter<File>, heard: &Receiver<Heard>) {
    if let Err(error) = follow(&mut file, heard) {
        LOG.warning(&format!(
            "{} stopped taking rows, {error}, so the rest goes unwritten",
            SYSTEM_MEMORY.0
        ));
    }
}

/// Follows what is heard until nobody is left to hear from, and asks Windows
/// in between.
fn follow(file: &mut BufWriter<File>, heard: &Receiver<Heard>) -> io::Result<()> {
    let adapters = dxgi::adapters().unwrap_or_default();
    let mut card: Option<&Adapter> = None;
    let mut known = Known::default();
    let started = Instant::now();
    let mut asked = started;
    loop {
        let every = if started.elapsed() < START {
            EVERY_AT_THE_START
        } else {
            EVERY
        };
        let line = match heard.recv_timeout(every) {
            Ok(Heard::Taken(counter, at, block)) => {
                Some(known.taken(counter, at, &block, &callers(&block)))
            }
            Ok(Heard::Gone(counter, at, number)) => known.gone(counter, at, number),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => return file.flush(),
        };
        if let Some(line) = line {
            file.write_all(line.as_bytes())?;
        }
        if asked.elapsed() < every {
            continue;
        }
        asked = Instant::now();
        card = card.or_else(|| pick(&adapters));
        if let Some(shared) = card.and_then(|card| card.non_local().ok())
            && let Some(line) = known.counted(now(), clock::local_time(), shared.used)
        {
            file.write_all(line.as_bytes())?;
        }
        file.flush()?;
        *SUMMARY.lock().unwrap_or_else(PoisonError::into_inner) = Some(known.summary());
    }
}

/// The calls that led to a block, as module and place, the last first.
fn callers(block: &Taken) -> String {
    let named: Vec<String> = block
        .callers
        .iter()
        .take_while(|&&address| address != 0)
        .map(|&address| {
            let module = module_at(address);
            let module = module
                .as_ref()
                .map(|module| (module.name.as_str(), module.base));
            frame_text(module, address)
        })
        .collect();
    named.join(" < ")
}
