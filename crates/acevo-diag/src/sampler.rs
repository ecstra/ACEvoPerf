//! The memory sampler's thread, which reads the game's video memory and the
//! process's memory four times a second into `acevo_diag.csv`. It only calls
//! into Windows and writes files, so a launch of the game proves it, not a
//! unit test.

use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use acevo_core::{events, log};
use acevo_hook::dxgi::{self, Adapter};
use acevo_hook::{clock, process};

use crate::memory::{
    AdapterUse, CSV_HEADER, Sample, VideoMemory, Window, csv_row, megabytes, pick_adapter,
};

/// How often the sampler reads.
const PERIOD: Duration = Duration::from_millis(250);

/// Samples between two summary lines in the log, ten seconds' worth.
const SAMPLES_PER_SUMMARY: u32 = 40;

/// The running sampler. Its owner keeps the sender, so the thread runs until
/// the process ends, and a send or a drop of the sender stops it.
struct Running {
    _stop: SyncSender<()>,
    _thread: JoinHandle<()>,
}

static SAMPLER: OnceLock<Running> = OnceLock::new();

/// Starts the sampler, writing beside the mod's log in `folder`.
pub fn start(folder: &Path) {
    let path = folder.join("acevo_diag.csv");
    let (stop, stopped) = mpsc::sync_channel(1);
    let spawned = thread::Builder::new()
        .name("acevo-diag memory".to_owned())
        .spawn(move || run(&path, &stopped));
    match spawned {
        Ok(thread) => {
            let running = Running {
                _stop: stop,
                _thread: thread,
            };
            // A second start drops its own sender here, which stops its thread at once.
            if SAMPLER.set(running).is_err() {
                log::line("diagnostics: the memory sampler was already running");
            }
        }
        Err(error) => log::line(&format!(
            "diagnostics: could not start the memory sampler, {error}"
        )),
    }
}

fn run(path: &PathBuf, stopped: &Receiver<()>) {
    let mut csv = match File::create(path)
        .and_then(|mut csv| csv.write_all(CSV_HEADER.as_bytes()).map(|()| csv))
    {
        Ok(csv) => csv,
        Err(error) => {
            log::line(&format!(
                "diagnostics: could not create acevo_diag.csv, {error}, so the memory sampler stops"
            ));
            return;
        }
    };
    log::line("diagnostics: the memory sampler writes acevo_diag.csv four times a second");
    let adapters = dxgi::adapters().unwrap_or_else(|error| {
        log::line(&format!(
            "diagnostics: {error}, so video memory goes unread"
        ));
        Vec::new()
    });
    let mut picked: Option<&Adapter> = None;
    let mut window = Window::default();
    let mut samples = 0_u32;
    let mut failure_logged = false;
    loop {
        match stopped.recv_timeout(PERIOD) {
            Err(RecvTimeoutError::Timeout) => {}
            Ok(()) | Err(RecvTimeoutError::Disconnected) => return,
        }
        if picked.is_none() {
            picked = pick(&adapters);
            if let Some(adapter) = picked {
                log::line(&format!(
                    "diagnostics: video memory read on {}",
                    adapter.name()
                ));
            }
        }
        let (video, shared_mb) = read_video(picked, &mut failure_logged);
        let memory = process::process_memory();
        let sample = Sample {
            counter: clock::performance_counter().unwrap_or_default(),
            at: clock::local_time(),
            video,
            shared_mb,
            commit_mb: memory.map(|memory| megabytes(memory.commit)),
            working_set_mb: memory.map(|memory| megabytes(memory.working_set)),
        };
        if let Err(error) = csv.write_all(csv_row(&sample).as_bytes()) {
            log::line(&format!(
                "diagnostics: acevo_diag.csv stopped taking rows, {error}, so the memory sampler stops"
            ));
            return;
        }
        window.add(video);
        samples += 1;
        if samples == SAMPLES_PER_SUMMARY {
            samples = 0;
            if let Some(line) = window.summary() {
                log::line(&line);
            }
            let waits = events::TILE_POOL_WAITS.take();
            let unread = events::TILE_WAIT_COUNTER_UNREAD.take();
            let longest_ms = events::TILE_WAIT_LONGEST_STOP_MS.take();
            if waits > 0 {
                log::line(&format!(
                    "tile pool: full for {waits} passes of texture loads waiting on a tile in the last 10 s, frames stood still at most {:.1} s meanwhile, the frame counter unread in {unread}",
                    Duration::from_millis(longest_ms).as_secs_f64()
                ));
            }
        }
    }
}

/// The adapter the game uses, once it uses one.
fn pick(adapters: &[Adapter]) -> Option<&Adapter> {
    let uses: Vec<AdapterUse> = adapters
        .iter()
        .map(|adapter| AdapterUse {
            software: adapter.is_software(),
            used_bytes: adapter.local().map_or(0, |info| info.used),
        })
        .collect();
    pick_adapter(&uses).and_then(|index| adapters.get(index))
}

/// The picked adapter's video memory and shared memory. The first failed
/// read is logged, and a failed value stays empty in the row.
fn read_video(
    picked: Option<&Adapter>,
    failure_logged: &mut bool,
) -> (Option<VideoMemory>, Option<u64>) {
    let Some(adapter) = picked else {
        return (None, None);
    };
    let local = adapter.local();
    let shared = adapter.non_local();
    if !*failure_logged && let Some(error) = local.as_ref().err().or(shared.as_ref().err()) {
        log::line(&format!("diagnostics: {error}, so that value stays empty"));
        *failure_logged = true;
    }
    let video = local.ok().map(|info| VideoMemory {
        used_mb: megabytes(info.used),
        budget_mb: megabytes(info.budget),
    });
    (video, shared.ok().map(|info| megabytes(info.used)))
}
