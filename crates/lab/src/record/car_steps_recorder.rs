//! Writes down the steps of the physics and the moment each frame takes its
//! cars, for `car_steps` to lay out. The game's threads only copy into a
//! queue, and a thread of its own does the rest. It only runs inside the
//! game, so a launch proves it, beside the tests of `car_steps`.

use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use engine::clock;

use crate::hook::physics_steps::{self, Frame, Listener, Step};
use crate::hook::server_traffic::{self, Packet};
use crate::record::car_steps::{
    CARS, CLOCKS, Clocks, OTHER_CARS, SERVER_TRAFFIC, Totals, fits, other_bytes, step_bytes,
    traffic_row,
};
use crate::record::{LOG, load_looks_recorder, stalls_recorder, steps_recorder};

/// How often the files are written out to disk.
const FLUSH_EVERY: Duration = Duration::from_secs(1);

/// The most that waits for the thread, some seconds of steps and of a
/// server's traffic.
const QUEUE: usize = 4_096;

/// The cars of a step that are written down whole, the player's, where all
/// others are written down in short.
const KEPT: usize = 1;

/// What the game's threads hand over, each with the performance counter.
enum Heard {
    Frame(i64, Frame),
    Taken(i64, f64),
    Step(i64, Step),
    Traffic(i64, Packet),
}

/// The running thread, which runs until the process ends.
struct Running {
    queue: SyncSender<Heard>,
    _thread: JoinHandle<()>,
}

static RUNNING: OnceLock<Running> = OnceLock::new();

/// What found the queue full.
static DROPPED: AtomicU64 = AtomicU64::new(0);

/// The session's totals, which the exit summary reads.
static TOTALS: Mutex<Option<Totals>> = Mutex::new(None);

/// Starts the thread and the listening, writing into the session folder
/// `folder`.
pub fn install(folder: &Path) {
    let files = match Files::create(folder) {
        Ok(files) => files,
        Err(error) => {
            LOG.warning(&format!(
                "could not make the files for the physics' steps, {error}, so nobody follows them"
            ));
            return;
        }
    };
    let (queue, heard) = mpsc::sync_channel(QUEUE);
    let spawned = thread::Builder::new()
        .name("acevo-diag steps".to_owned())
        .spawn(move || run(files, &heard));
    let thread = match spawned {
        Ok(thread) => thread,
        Err(error) => {
            LOG.warning(&format!(
                "could not start following the physics' steps, {error}"
            ));
            return;
        }
    };
    let running = Running {
        queue,
        _thread: thread,
    };
    if RUNNING.set(running).is_err() {
        LOG.warning("the physics' steps were already followed");
        return;
    }
    let listener = Listener {
        cars: KEPT,
        frame: |frame| {
            let now = now();
            stalls_recorder::frame_started(now);
            load_looks_recorder::frame_started(now);
            steps_recorder::frame_started(now);
            hand_over(Heard::Frame(now, frame));
        },
        taken: |end| hand_over(Heard::Taken(now(), end)),
        step: |step| {
            let now = now();
            stalls_recorder::step_ended(now);
            hand_over(Heard::Step(now, step));
        },
    };
    match physics_steps::install(listener) {
        Ok(()) => LOG.info("every step of the physics and the frame that shows it is written down"),
        Err(error) => LOG.warning(&format!(
            "{error}, so the physics' steps are not written down"
        )),
    }
    match server_traffic::install(|packet| hand_over(Heard::Traffic(now(), packet))) {
        Ok(()) => LOG.info("what a server sends of its traffic is written down"),
        Err(error) => LOG.warning(&format!(
            "{error}, so what a server sends of its traffic is not written down"
        )),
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

/// Writes the session's totals, for the summary at the end of the log.
pub fn write_summary() {
    let totals = *TOTALS.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(totals) = totals {
        LOG.info(&totals.summary());
    }
    let dropped = DROPPED.load(Ordering::Relaxed);
    if dropped > 0 {
        LOG.info(&format!(
            "{dropped} frames and steps of the physics came too fast to be written down"
        ));
    }
}

struct Files {
    clocks: BufWriter<File>,
    cars: BufWriter<File>,
    others: BufWriter<File>,
    traffic: BufWriter<File>,
}

impl Files {
    fn create(folder: &Path) -> io::Result<Files> {
        let table = |(name, header): (&str, &str)| -> io::Result<BufWriter<File>> {
            let mut file = BufWriter::new(File::create(folder.join(name))?);
            file.write_all(header.as_bytes())?;
            Ok(file)
        };
        Ok(Files {
            clocks: table(CLOCKS)?,
            cars: BufWriter::new(File::create(folder.join(CARS))?),
            others: BufWriter::new(File::create(folder.join(OTHER_CARS))?),
            traffic: table(SERVER_TRAFFIC)?,
        })
    }

    fn flush(&mut self) -> io::Result<()> {
        self.clocks.flush()?;
        self.cars.flush()?;
        self.others.flush()?;
        self.traffic.flush()
    }
}

fn run(mut files: Files, heard: &Receiver<Heard>) {
    if let Err(error) = follow(&mut files, heard) {
        LOG.warning(&format!(
            "the files for the physics' steps stopped taking rows, {error}, so the rest goes unwritten"
        ));
    }
}

/// Follows what is heard until nobody is left to hear from.
fn follow(files: &mut Files, heard: &Receiver<Heard>) -> io::Result<()> {
    let mut clocks = Clocks::default();
    let mut totals = Totals::default();
    let mut written = 0_u64;
    let mut flushed = Instant::now();
    while let Ok(heard) = heard.recv() {
        match heard {
            Heard::Frame(counter, frame) => clocks.frame(counter, frame),
            Heard::Taken(counter, end) => {
                if let Some(line) = clocks.taken(counter, end) {
                    totals.frames = totals.frames.saturating_add(1);
                    files.clocks.write_all(line.as_bytes())?;
                }
            }
            Heard::Traffic(counter, packet) => {
                let row = traffic_row(counter, &packet);
                files.traffic.write_all(row.as_bytes())?;
            }
            Heard::Step(counter, step) => {
                totals.steps = totals.steps.saturating_add(1);
                totals.most_cars = totals.most_cars.max(step.cars);
                let bytes = step_bytes(counter, &step);
                let others = other_bytes(counter, &step);
                if fits(written, bytes.len().saturating_add(others.len())) {
                    files.cars.write_all(&bytes)?;
                    files.others.write_all(&others)?;
                    for len in [bytes.len(), others.len()] {
                        written = written.saturating_add(u64::try_from(len).unwrap_or(u64::MAX));
                    }
                } else {
                    totals.left_out = totals.left_out.saturating_add(1);
                }
            }
        }
        if flushed.elapsed() >= FLUSH_EVERY {
            *TOTALS.lock().unwrap_or_else(PoisonError::into_inner) = Some(totals);
            files.flush()?;
            flushed = Instant::now();
        }
    }
    files.flush()
}
