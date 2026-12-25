//! Writes down where a frame's things are drawn, for `places` to pick the
//! ones that jump. The game's threads only copy what they are about to hand
//! to the card into a queue, and a thread of its own does the rest. It only
//! runs inside the game, so a launch of the game proves it, beside the tests
//! of `places`.

use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use acevo_hook::clock;
use acevo_hook::drawn_things::{self, Instances, Listener, Thing, Upload};

use crate::LOG;
use crate::places::{
    FRAMES, Frame, INSTANCES, PLACES, Places, Totals, frame_row, instances_row, place_row,
};

/// How often the files are written out to disk.
const FLUSH_EVERY: Duration = Duration::from_secs(1);

/// The most that waits for the thread, a few dozen frames.
const QUEUE: usize = 1_024;

/// What the game's threads hand over.
enum Heard {
    List(Vec<Thing>),
    NoList,
    Frame {
        counter: i64,
        upload: Option<Upload>,
    },
    Instances {
        counter: i64,
        written: Instances,
    },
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
                "could not make the files for what is drawn, {error}, so nobody follows it"
            ));
            return;
        }
    };
    let (queue, heard) = mpsc::sync_channel(QUEUE);
    let spawned = thread::Builder::new()
        .name("acevo-diag places".to_owned())
        .spawn(move || run(files, &heard));
    let thread = match spawned {
        Ok(thread) => thread,
        Err(error) => {
            LOG.warning(&format!("could not start following what is drawn, {error}"));
            return;
        }
    };
    let running = Running {
        queue,
        _thread: thread,
    };
    if RUNNING.set(running).is_err() {
        LOG.warning("what is drawn was already followed");
        return;
    }
    let listener = Listener {
        list: |things| hand_over(things.map_or(Heard::NoList, Heard::List)),
        frame: |upload| {
            let counter = clock::performance_counter().unwrap_or(0);
            hand_over(Heard::Frame { counter, upload });
        },
        instances: |written| {
            let counter = clock::performance_counter().unwrap_or(0);
            hand_over(Heard::Instances { counter, written });
        },
    };
    match drawn_things::install(listener) {
        Ok(()) => LOG.info("every thing drawn is followed from frame to frame"),
        Err(error) => LOG.warning(&format!("{error}, so what is drawn is not followed")),
    }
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
            "{dropped} lists, frames and writes of what is drawn came too fast to be followed"
        ));
    }
}

struct Files {
    frames: BufWriter<File>,
    places: BufWriter<File>,
    instances: BufWriter<File>,
}

impl Files {
    fn create(folder: &Path) -> io::Result<Files> {
        let create = |(name, header): (&str, &str)| {
            let mut file = BufWriter::new(File::create(folder.join(name))?);
            file.write_all(header.as_bytes())?;
            Ok::<_, io::Error>(file)
        };
        Ok(Files {
            frames: create(FRAMES)?,
            places: create(PLACES)?,
            instances: create(INSTANCES)?,
        })
    }

    fn frame(
        &mut self,
        number: u64,
        counter: i64,
        frame: &Frame,
        upload: Option<Upload>,
    ) -> io::Result<()> {
        let row = frame_row(number, counter, frame, upload);
        self.frames.write_all(row.as_bytes())?;
        for odd in &frame.odd {
            let size = drawn_things::size(odd.thing.mesh);
            let row = place_row(number, counter, odd, size);
            self.places.write_all(row.as_bytes())?;
        }
        Ok(())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.frames.flush()?;
        self.places.flush()?;
        self.instances.flush()
    }
}

fn run(mut files: Files, heard: &Receiver<Heard>) {
    if let Err(error) = follow(&mut files, heard) {
        LOG.warning(&format!(
            "the files for what is drawn stopped taking rows, {error}, so the rest goes unwritten"
        ));
    }
}

/// Follows what is heard until nobody is left to hear from.
fn follow(files: &mut Files, heard: &Receiver<Heard>) -> io::Result<()> {
    let mut places = Places::default();
    let mut totals = Totals::default();
    let mut number = 0_u64;
    let mut flushed = Instant::now();
    while let Ok(heard) = heard.recv() {
        match heard {
            Heard::List(things) => places.list(&things),
            Heard::NoList => totals.no_list = totals.no_list.saturating_add(1),
            Heard::Instances { counter, written } => {
                let row = instances_row(number, counter, &written);
                files.instances.write_all(row.as_bytes())?;
            }
            Heard::Frame { counter, upload } => {
                let frame = places.end();
                totals.add(&frame, upload);
                *TOTALS.lock().unwrap_or_else(PoisonError::into_inner) = Some(totals);
                files.frame(number, counter, &frame, upload)?;
                number = number.saturating_add(1);
                if flushed.elapsed() >= FLUSH_EVERY {
                    files.flush()?;
                    flushed = Instant::now();
                }
            }
        }
    }
    files.flush()
}
