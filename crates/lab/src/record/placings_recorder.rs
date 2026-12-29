//! Writes down each texture a loading thread places, for `placings` to lay
//! out. The loading threads only copy into a queue, and a thread of its own
//! does the rest. It only runs inside the game, so a launch proves it, beside
//! the test of `placings`.

use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::Path;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use engine::clock;
use vram::batched_uploads::hook::{self as tile_placing, Placed};

use crate::record::LOG;
use crate::record::placings::{FILE, row};

/// How long nothing has to come before the file is written out to disk.
const FLUSH_AFTER: Duration = Duration::from_millis(500);

/// The most that waits for the thread. A world that loads places a few
/// thousand in some seconds.
const QUEUE: usize = 4_096;

/// The running thread, which runs until the process ends.
struct Running {
    queue: SyncSender<(i64, Placed)>,
    _thread: JoinHandle<()>,
}

static RUNNING: OnceLock<Running> = OnceLock::new();

/// What found the queue full.
static DROPPED: AtomicU64 = AtomicU64::new(0);

/// Starts the thread and the listening, writing into the session folder
/// `folder`.
pub fn install(folder: &Path) {
    let (name, header) = FILE;
    let file = File::create(folder.join(name)).and_then(|file| {
        let mut file = BufWriter::new(file);
        file.write_all(header.as_bytes())?;
        Ok(file)
    });
    let (queue, placed) = mpsc::sync_channel(QUEUE);
    let spawned = file.and_then(|file| {
        thread::Builder::new()
            .name("acevo-diag placings".to_owned())
            .spawn(move || run(file, &placed))
    });
    let thread = match spawned {
        Ok(thread) => thread,
        Err(error) => {
            LOG.warning(&format!(
                "could not start writing down which textures are placed, {error}"
            ));
            return;
        }
    };
    let running = Running {
        queue,
        _thread: thread,
    };
    if RUNNING.set(running).is_err() || !tile_placing::watch(hand_over) {
        LOG.warning("the placing of textures was already written down");
        return;
    }
    LOG.info("each texture a loading thread places is written down with how long it took");
}

/// A texture is placed, on a loading thread.
fn hand_over(placed: &Placed) {
    let counter = clock::performance_counter().unwrap_or(0);
    let taken = RUNNING
        .get()
        .is_some_and(|running| running.queue.try_send((counter, placed.clone())).is_ok());
    if !taken {
        DROPPED.fetch_add(1, Ordering::Relaxed);
    }
}

/// Writes the session's totals, for the summary at the end of the log.
pub fn write_summary() {
    let dropped = DROPPED.load(Ordering::Relaxed);
    if dropped > 0 {
        LOG.info(&format!(
            "{dropped} textures were placed too fast to be written down"
        ));
    }
}

fn run(mut file: BufWriter<File>, placed: &Receiver<(i64, Placed)>) {
    if let Err(error) = follow(&mut file, placed) {
        LOG.warning(&format!(
            "the file for the textures' placing stopped taking rows, {error}, so the rest goes unwritten"
        ));
    }
}

/// Follows what is placed until nobody is left to hear from.
fn follow(file: &mut BufWriter<File>, placed: &Receiver<(i64, Placed)>) -> io::Result<()> {
    loop {
        match placed.recv_timeout(FLUSH_AFTER) {
            Ok((counter, placed)) => file.write_all(row(counter, &placed).as_bytes())?,
            Err(RecvTimeoutError::Timeout) => file.flush()?,
            Err(RecvTimeoutError::Disconnected) => return file.flush(),
        }
    }
}
