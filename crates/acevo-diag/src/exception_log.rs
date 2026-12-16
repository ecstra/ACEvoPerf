//! The exception log's thread, which drains the exceptions the handler
//! recorded four times a second and writes one line each to
//! `exceptions.log` in the session folder, so the mod's own log stays
//! readable. It only calls into Windows, so a launch of the game proves it,
//! not a unit test.

use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::sync::OnceLock;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use acevo_core::log::format_line;
use acevo_core::scrub::Scrub;
use acevo_hook::clock;
use acevo_hook::exceptions::{self, ring::Record, ring::SLOTS};
use acevo_hook::process;

use crate::LOG;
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

/// Installs the exception handler and starts draining it into
/// `exceptions.log` in the session folder.
pub fn start(session: &Path) {
    if let Err(error) = exceptions::install() {
        LOG.warning(&format!("{error}, so exceptions go unlogged"));
        return;
    }
    let path = session.join("exceptions.log");
    let (stop, stopped) = mpsc::sync_channel(1);
    let spawned = thread::Builder::new()
        .name("acevo-diag exceptions".to_owned())
        .spawn(move || run(&path, &stopped));
    match spawned {
        Ok(thread) => {
            let running = Running {
                _stop: stop,
                _thread: thread,
            };
            // A second start drops its own sender here, which stops its thread at once.
            if DRAIN.set(running).is_err() {
                LOG.warning("the exception log was already running");
                return;
            }
            LOG.info("every exception in the game's process goes to exceptions.log in the session folder");
        }
        Err(error) => LOG.warning(&format!(
            "could not start the exception log, {error}, so exceptions go unlogged"
        )),
    }
}

fn run(path: &Path, stopped: &Receiver<()>) {
    let mut file = match File::create(path) {
        Ok(file) => file,
        Err(error) => {
            LOG.warning(&format!(
                "could not create exceptions.log, {error}, so exceptions go unlogged"
            ));
            return;
        }
    };
    let scrub = Scrub::from_environment();
    let mut records = Vec::with_capacity(SLOTS);
    loop {
        match stopped.recv_timeout(PERIOD) {
            Err(RecvTimeoutError::Timeout) => {}
            Ok(()) | Err(RecvTimeoutError::Disconnected) => return,
        }
        let lost = exceptions::drain(&mut records);
        if lost > 0 {
            LOG.warning(&format!(
                "{lost} exceptions came too fast to log and were lost"
            ));
        }
        for record in records.drain(..) {
            let text = format_line(clock::local_time(), &scrub.apply(&line(&record)));
            if let Err(error) = file.write_all(text.as_bytes()) {
                LOG.warning(&format!(
                    "exceptions.log stopped taking lines, {error}, so exceptions go unlogged"
                ));
                return;
            }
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
