//! The exception log's thread, which drains the exceptions the handler
//! recorded four times a second and writes one line each to the mod's log.
//! It only calls into Windows, so a launch of the game proves it, not a unit
//! test.

use std::sync::OnceLock;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use acevo_core::log;
use acevo_hook::exceptions::{self, ring::Record, ring::SLOTS};
use acevo_hook::process;

use crate::exceptions::{CPP_EXCEPTION, cpp_type_name, exception_line, frame_text};

/// How often the ring is drained.
const PERIOD: Duration = Duration::from_millis(250);

/// The running drain. Its owner keeps the sender, so the thread runs until
/// the process ends, and a send or a drop of the sender stops it.
struct Running {
    _stop: SyncSender<()>,
    _thread: JoinHandle<()>,
}

static DRAIN: OnceLock<Running> = OnceLock::new();

/// Installs the exception handler and starts draining it into the log.
pub fn start() {
    if let Err(error) = exceptions::install() {
        log::line(&format!("diagnostics: {error}, so exceptions go unlogged"));
        return;
    }
    let (stop, stopped) = mpsc::sync_channel(1);
    let spawned = thread::Builder::new()
        .name("acevo-diag exceptions".to_owned())
        .spawn(move || run(&stopped));
    match spawned {
        Ok(thread) => {
            let running = Running {
                _stop: stop,
                _thread: thread,
            };
            // A second start drops its own sender here, which stops its thread at once.
            if DRAIN.set(running).is_err() {
                log::line("diagnostics: the exception log was already running");
                return;
            }
            log::line("diagnostics: every exception in the game's process is logged");
        }
        Err(error) => log::line(&format!(
            "diagnostics: could not start the exception log, {error}, so exceptions go unlogged"
        )),
    }
}

fn run(stopped: &Receiver<()>) {
    let mut records = Vec::with_capacity(SLOTS);
    loop {
        match stopped.recv_timeout(PERIOD) {
            Err(RecvTimeoutError::Timeout) => {}
            Ok(()) | Err(RecvTimeoutError::Disconnected) => return,
        }
        let lost = exceptions::drain(&mut records);
        if lost > 0 {
            log::line(&format!(
                "diagnostics: {lost} exceptions came too fast to log and were lost"
            ));
        }
        for record in records.drain(..) {
            log::line(&line(&record));
        }
    }
}

fn line(record: &Record) -> String {
    let [_, _, throw_info, base] = record.params;
    let cpp_type = if record.code == CPP_EXCEPTION {
        cpp_type_name(throw_info, base, &process::read_memory)
    } else {
        None
    };
    let thread = process::thread_name(record.thread_id)
        .unwrap_or_else(|| format!("thread {}", record.thread_id));
    let frames: Vec<String> = record
        .frames
        .iter()
        .take(record.frame_count)
        .map(|&address| {
            let module = process::module_at(address);
            frame_text(
                module
                    .as_ref()
                    .map(|module| (module.name.as_str(), module.base)),
                address,
            )
        })
        .collect();
    exception_line(record.code, cpp_type.as_deref(), &thread, &frames)
}
