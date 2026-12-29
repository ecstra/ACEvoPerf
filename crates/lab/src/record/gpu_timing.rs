//! The GPU timer's thread in a development build. It serves the timer in
//! `hook::gpu_timer`, writes each timed command list to `gpu_steps.csv` in the
//! session folder, and gives the log a line every 10 s and a summary at
//! exit. It only runs inside the game, so a launch proves it, beside the
//! tests of `gpu_steps`.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender};
use std::sync::{LazyLock, Mutex, OnceLock, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::hook::gpu_timer::{self, GpuTimerError, Notice, Timed};
use crate::record::LOG;
use crate::record::gpu_steps::{
    CSV_HEADER, Totals, Untimed, Window, csv_row, queue_label, step_label,
};

/// How often the thread reads back finished timings.
const PERIOD: Duration = Duration::from_millis(10);
/// How often the log gets the costliest steps.
const LINE_EVERY: Duration = Duration::from_secs(10);
/// How often the CSV is written out to disk.
const FLUSH_EVERY: Duration = Duration::from_secs(1);

/// The running thread. Its owner keeps the sender, so the thread runs
/// until the process ends.
struct Running {
    _stop: SyncSender<()>,
    _thread: JoinHandle<()>,
}

static TIMING: OnceLock<Running> = OnceLock::new();

/// The session's totals, which the exit summary reads from the game's
/// exit call while the thread adds to them.
static TOTALS: LazyLock<Mutex<Totals>> = LazyLock::new(Mutex::default);

/// Starts the thread, writing into the session folder `folder`.
pub fn start(folder: &Path) {
    let path = folder.join("gpu_steps.csv");
    let (stop, stopped) = mpsc::sync_channel(1);
    let spawned = thread::Builder::new()
        .name("acevo-diag gpu timing".to_owned())
        .spawn(move || run(&path, &stopped));
    match spawned {
        Ok(thread) => {
            let running = Running {
                _stop: stop,
                _thread: thread,
            };
            // A second start drops its own sender here, which stops its thread at once.
            if TIMING.set(running).is_err() {
                LOG.warning("the GPU timer was already running");
            }
        }
        Err(error) => LOG.warning(&format!("could not start the GPU timer, {error}")),
    }
}

/// Whether the thread runs, so the hooks are worth putting in.
pub fn running() -> bool {
    TIMING.get().is_some()
}

/// Logs how the watch on DirectStorage's factory went.
pub fn factory_watched(watched: Result<Option<String>, GpuTimerError>) {
    match watched {
        Ok(Some(module)) => LOG.info(&format!(
            "the GPU timer waits for the game's device on DirectStorage's CreateQueue in {module}"
        )),
        Ok(None) => {}
        Err(error) => LOG.warning(&format!("{error}, so the GPU timer stays off")),
    }
}

/// The exit summary's lines about the GPU steps.
pub fn write_summary() {
    let counts = gpu_timer::counts();
    let untimed = Untimed {
        submissions: counts.submissions,
        untimed_submissions: counts.untimed_submissions,
        untimed_lists: counts.untimed_lists,
    };
    let lines = TOTALS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .summary(untimed);
    for line in lines {
        LOG.info(&line);
    }
}

fn run(path: &Path, stopped: &Receiver<()>) {
    let mut csv = match File::create(path)
        .and_then(|mut file| file.write_all(CSV_HEADER.as_bytes()).map(|()| file))
    {
        Ok(file) => Some(BufWriter::new(file)),
        Err(error) => {
            LOG.warning(&format!(
                "could not create gpu_steps.csv, {error}, so the GPU steps go only to the log"
            ));
            None
        }
    };
    let mut labels: BTreeMap<usize, String> = BTreeMap::new();
    let mut window = Window::default();
    let mut window_start = Instant::now();
    let mut flushed = Instant::now();
    loop {
        match stopped.recv_timeout(PERIOD) {
            Err(RecvTimeoutError::Timeout) => {}
            Ok(()) | Err(RecvTimeoutError::Disconnected) => return,
        }
        let (notices, timed) = gpu_timer::service();
        for notice in notices {
            log_notice(notice, &mut labels);
        }
        if !timed.is_empty() {
            write_steps(&timed, &labels, &mut csv, &mut window);
        }
        if flushed.elapsed() >= FLUSH_EVERY {
            flushed = Instant::now();
            if let Some(Err(error)) = csv.as_mut().map(BufWriter::flush) {
                stop_csv(&mut csv, &error);
            }
        }
        if window_start.elapsed() >= LINE_EVERY {
            if let Some(line) = window.take_line(window_start.elapsed().as_secs_f64()) {
                LOG.info(&line);
            }
            window_start = Instant::now();
        }
    }
}

/// Writes each timed list to the CSV and adds it to the window and the
/// session's totals.
fn write_steps(
    timed: &[Timed],
    labels: &BTreeMap<usize, String>,
    csv: &mut Option<BufWriter<File>>,
    window: &mut Window,
) {
    let mut totals = TOTALS.lock().unwrap_or_else(PoisonError::into_inner);
    for one in timed {
        let queue = labels.get(&one.queue).map_or_else(
            || Cow::Owned(format!("queue {}", one.queue.saturating_add(1))),
            |label| Cow::Borrowed(label.as_str()),
        );
        let step = step_label(one.list.as_deref(), one.index);
        let row = csv_row(one.start, one.end, one.gpu_ms, &queue, &step);
        if let Some(Err(error)) = csv.as_mut().map(|file| file.write_all(row.as_bytes())) {
            stop_csv(csv, &error);
        }
        window.add(&queue, &step, one.gpu_ms);
        totals.add(&queue, &step, one.list.as_deref(), one.gpu_ms);
    }
}

fn stop_csv(csv: &mut Option<BufWriter<File>>, error: &std::io::Error) {
    LOG.warning(&format!(
        "gpu_steps.csv stopped taking rows, {error}, so the GPU steps go only to the log"
    ));
    *csv = None;
}

fn log_notice(notice: Notice, labels: &mut BTreeMap<usize, String>) {
    match notice {
        Notice::Hooked { module } => LOG.info(&format!(
            "the GPU timer times the game's command lists through ExecuteCommandLists in {module}"
        )),
        Notice::HookFailed(error) => {
            LOG.warning(&format!("{error}, so the GPU timer stays off"));
        }
        Notice::QueueTimed {
            queue,
            kind,
            ordinal,
            name,
        } => {
            let label = queue_label(kind.name(), ordinal, name.as_deref());
            LOG.info(&format!(
                "the GPU timer times {label}, a {} queue",
                kind.name()
            ));
            labels.insert(queue, label);
        }
        Notice::QueuePassedOn { name, reason } => LOG.info(&format!(
            "the queue {} passes through untimed, since {reason}",
            name.as_deref().unwrap_or("with no name")
        )),
        Notice::Stopped => LOG.warning(
            "the GPU timer hit a panic, so it stops and every submission passes through untimed from now on",
        ),
    }
}
