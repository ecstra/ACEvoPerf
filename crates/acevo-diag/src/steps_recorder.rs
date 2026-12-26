//! Writes down where the time of the game's own thread goes, for `steps` to
//! lay out. That thread only copies its stamps into a queue at the top of a
//! frame, and a thread of its own does the rest and looks once a second how
//! busy each of the game's threads is. It only runs inside the game, so the
//! owner's launch proves it, beside the tests of `steps`.

use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use acevo_hook::{clock, frame_steps, process};

use crate::LOG;
use crate::steps::{Frame, Rate, STEPS, Steps, THREADS, Threads};

/// How often the threads are looked at and the files written out to disk.
const LOOK_EVERY: Duration = Duration::from_secs(1);

/// The most that waits for the thread, some seconds of frames.
const QUEUE: usize = 256;

/// The stamps a frame makes room for before any is known.
const USUAL: usize = 1_024;

/// The running thread, which runs until the process ends.
struct Running {
    queue: SyncSender<Frame>,
    _thread: JoinHandle<()>,
}

static RUNNING: OnceLock<Running> = OnceLock::new();

/// The start of the frame under way, by the performance counter and by the
/// clock of the stamps. The game's own thread alone looks at it.
static UNDER_WAY: Mutex<Option<(i64, u64)>> = Mutex::new(None);

/// What found the queue full.
static DROPPED: AtomicU64 = AtomicU64::new(0);

/// The session's steps, which the exit summary reads.
static ALL: Mutex<Option<String>> = Mutex::new(None);

/// Starts the thread and the stamps, writing into the session folder
/// `folder`. It has to come behind every fix and every other recorder.
pub fn install(folder: &Path) {
    let files = create(folder, STEPS).and_then(|steps| Ok((steps, create(folder, THREADS)?)));
    let (queue, frames) = mpsc::sync_channel(QUEUE);
    let spawned = files.and_then(|files| {
        thread::Builder::new()
            .name("acevo-diag thread steps".to_owned())
            .spawn(move || run(files, &frames))
    });
    let thread = match spawned {
        Ok(thread) => thread,
        Err(error) => {
            LOG.warning(&format!(
                "could not start writing down the steps of a frame, {error}"
            ));
            return;
        }
    };
    let running = Running {
        queue,
        _thread: thread,
    };
    if RUNNING.set(running).is_err() {
        LOG.warning("the steps of a frame were already written down");
        return;
    }
    match frame_steps::install() {
        Ok(calls) => LOG.info(&format!(
            "the time of the game's own thread is written down for each frame, by {calls} of its calls"
        )),
        Err(error) => LOG.warning(&format!(
            "{error}, so the steps of a frame are not written down"
        )),
    }
}

fn create(folder: &Path, (name, header): (&str, &str)) -> io::Result<BufWriter<File>> {
    let mut file = BufWriter::new(File::create(folder.join(name))?);
    file.write_all(header.as_bytes())?;
    Ok(file)
}

/// A frame starts, on the game's own thread, at the performance counter
/// `counter`.
pub fn frame_started(counter: i64) {
    let Some(running) = RUNNING.get() else {
        return;
    };
    let Ok(mut under_way) = UNDER_WAY.try_lock() else {
        return;
    };
    let now = frame_steps::now();
    let mut stamps = Vec::with_capacity(USUAL);
    let all = frame_steps::take(|stamp| stamps.push(stamp));
    match under_way.replace((counter, now)) {
        None => frame_steps::follow(),
        Some((counter, start)) => {
            let frame = Frame {
                counter,
                start,
                end: now,
                all,
                stamps,
            };
            if running.queue.try_send(frame).is_err() {
                DROPPED.fetch_add(1, Ordering::Relaxed);
            }
        }
    }
}

/// Writes the session's totals, for the summary at the end of the log.
pub fn write_summary() {
    let all = ALL.lock().unwrap_or_else(PoisonError::into_inner).take();
    if let Some(all) = all {
        LOG.info(&all);
    }
    let dropped = DROPPED.load(Ordering::Relaxed);
    if dropped > 0 {
        LOG.info(&format!(
            "{dropped} frames came too fast for their steps to be written down"
        ));
    }
}

fn run(files: (BufWriter<File>, BufWriter<File>), frames: &Receiver<Frame>) {
    if let Err(error) = follow(files, frames) {
        LOG.warning(&format!(
            "the files for the steps of a frame stopped taking rows, {error}, so the rest goes unwritten"
        ));
    }
}

/// Follows the frames until nobody is left to hear from.
fn follow(
    (mut rows, mut busy): (BufWriter<File>, BufWriter<File>),
    frames: &Receiver<Frame>,
) -> io::Result<()> {
    let frequency = clock::performance_frequency().unwrap_or(10_000_000);
    let (mut rate, mut steps, mut threads) =
        (Rate::default(), Steps::default(), Threads::default());
    let mut looked = Instant::now();
    loop {
        match frames.recv_timeout(LOOK_EVERY) {
            Ok(frame) => {
                if let Some(ticks) = rate.ticks(&frame, frequency) {
                    let row = steps.frame(&frame, ticks, frame_steps::place);
                    rows.write_all(row.as_bytes())?;
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return rows.flush(),
        }
        let since = looked.elapsed();
        if since >= LOOK_EVERY {
            looked = Instant::now();
            let now = process::threads_named("")
                .into_iter()
                .filter_map(|(id, name)| Some((id, name, process::thread_time(id)?)))
                .collect();
            let at = (
                clock::local_time(),
                clock::performance_counter().unwrap_or(0),
            );
            let since = since.as_secs_f64() * 1e6;
            busy.write_all(threads.rows(now, since, at).as_bytes())?;
            rows.flush()?;
            busy.flush()?;
            *ALL.lock().unwrap_or_else(PoisonError::into_inner) = steps.summary();
        }
    }
}
