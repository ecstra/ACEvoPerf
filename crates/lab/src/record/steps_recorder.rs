//! Writes down where the time of the game's own thread goes, for `steps` to
//! lay out, and what its helpers ran, for `frame_jobs`. That thread only
//! copies its stamps and their jobs into a queue at the top of a frame, and
//! a thread of its own does the rest and looks once a second how busy each
//! of the game's threads is. It only runs inside the game, so a launch proves
//! it, beside the tests of the two.

use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use engine::{clock, process};

use crate::hook::frame_steps::{self, Stamp};
use crate::hook::jobs::{self, Job};
use crate::record::LOG;
use crate::record::frame_jobs::{self, JOBS, Turns};
use crate::record::steps::{Frame, Rate, STEPS, Steps, THREADS, Threads};

/// The steps of the ground's job, laid out as those of a frame.
const GROUND: (&str, &str) = ("acevo_ground_steps.csv", STEPS.1);

/// How often the threads are looked at and the files written out to disk.
const LOOK_EVERY: Duration = Duration::from_secs(1);

/// The most that waits for the thread, some seconds of frames.
const QUEUE: usize = 256;

/// The stamps a frame makes room for before any is known.
const USUAL: usize = 1_024;

/// The jobs a frame makes room for before any is known.
const USUAL_JOBS: usize = 256;

/// What the game's own thread hands over for a frame.
struct Heard {
    frame: Frame,
    jobs: Vec<Job>,
    /// The stamps of the ground's job.
    ground: Vec<Stamp>,
    /// Whether every job and every such stamp is there.
    all: bool,
}

/// The running thread, which runs until the process ends.
struct Running {
    queue: SyncSender<Heard>,
    _thread: JoinHandle<()>,
}

struct Files {
    steps: BufWriter<File>,
    ground: BufWriter<File>,
    jobs: BufWriter<File>,
    threads: BufWriter<File>,
}

impl Files {
    fn create(folder: &Path) -> io::Result<Files> {
        let create = |(name, header): (&str, &str)| {
            let mut file = BufWriter::new(File::create(folder.join(name))?);
            file.write_all(header.as_bytes())?;
            Ok::<_, io::Error>(file)
        };
        Ok(Files {
            steps: create(STEPS)?,
            ground: create(GROUND)?,
            jobs: create(JOBS)?,
            threads: create(THREADS)?,
        })
    }

    fn flush(&mut self) -> io::Result<()> {
        self.steps.flush()?;
        self.ground.flush()?;
        self.jobs.flush()?;
        self.threads.flush()
    }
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
    let (queue, frames) = mpsc::sync_channel(QUEUE);
    let spawned = Files::create(folder).and_then(|files| {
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
    match jobs::install() {
        Ok(()) => {
            LOG.info("every job of the game's helpers is written down for every fourth frame");
        }
        Err(error) => LOG.warning(&format!(
            "{error}, so the jobs of the game's helpers are not written down"
        )),
    }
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
    let mut ran = Vec::with_capacity(USUAL_JOBS);
    let all_jobs = jobs::take(|job| ran.push(job));
    let mut ground = Vec::with_capacity(USUAL);
    let all_ground = jobs::take_stamps(|stamp| ground.push(stamp));
    match under_way.replace((counter, now)) {
        None => frame_steps::follow(),
        Some((counter, start)) => {
            let heard = Heard {
                frame: Frame {
                    counter,
                    start,
                    end: now,
                    all,
                    stamps,
                },
                jobs: ran,
                ground,
                all: all_jobs && all_ground,
            };
            if running.queue.try_send(heard).is_err() {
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

fn run(files: Files, frames: &Receiver<Heard>) {
    if let Err(error) = follow(files, frames) {
        LOG.warning(&format!(
            "the files for the steps of a frame stopped taking rows, {error}, so the rest goes unwritten"
        ));
    }
}

/// Follows the frames until nobody is left to hear from.
fn follow(mut files: Files, frames: &Receiver<Heard>) -> io::Result<()> {
    let frequency = clock::performance_frequency().unwrap_or(10_000_000);
    let (mut rate, mut steps, mut threads) =
        (Rate::default(), Steps::default(), Threads::default());
    let (mut ground, mut turns) = (Steps::default(), Turns::default());
    let mut looked = Instant::now();
    loop {
        match frames.recv_timeout(LOOK_EVERY) {
            Ok(heard) => {
                if let Some(ticks) = rate.ticks(&heard.frame, frequency) {
                    let row = steps.frame(&heard.frame, ticks, frame_steps::place);
                    files.steps.write_all(row.as_bytes())?;
                    for own in ground_jobs(&heard) {
                        let row = ground.frame(&own, ticks, jobs::place);
                        files.ground.write_all(row.as_bytes())?;
                    }
                    if turns.is_next() {
                        let ran = (&heard.jobs[..], heard.all);
                        let row = frame_jobs::row(
                            &heard.frame,
                            ran,
                            ticks,
                            frame_steps::place,
                            jobs::name,
                        );
                        files.jobs.write_all(row.as_bytes())?;
                    }
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return files.flush(),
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
            let rows = threads.rows(now, since, at);
            files.threads.write_all(rows.as_bytes())?;
            files.flush()?;
            *ALL.lock().unwrap_or_else(PoisonError::into_inner) = steps.summary();
        }
    }
}

/// The ground's jobs that ended in a frame, each laid out as a frame of its
/// own.
fn ground_jobs(heard: &Heard) -> impl Iterator<Item = Frame> {
    let own = heard.jobs.iter().filter(|job| jobs::is_ground(job));
    own.map(|job| Frame {
        counter: heard.frame.counter,
        start: job.start,
        end: job.end,
        all: heard.all,
        stamps: heard
            .ground
            .iter()
            .filter(|stamp| (job.start..=job.end).contains(&stamp.at))
            .copied()
            .collect(),
    })
}
