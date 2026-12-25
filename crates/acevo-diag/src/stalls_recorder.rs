//! Looks at the game's own thread and at the physics' once a frame or a step
//! has gone on for a while, and writes down what both were busy with where
//! one takes far too long, for `stalls` to say which. It only runs inside
//! the game, so a launch of the game proves it, beside the tests of `stalls`.

use std::collections::HashMap;
use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::ops::Range;
use std::path::Path;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use acevo_hook::clock;
use acevo_hook::process::module_at;
use acevo_hook::thread_stacks::{Room, Watched, this_thread};

use crate::LOG;
use crate::stalls::{Beats, Event, FILE, Look, Looks, Totals, named};

/// How often the threads are looked at.
const EVERY: Duration = Duration::from_millis(2);

/// How long after its last beat a thread is looked at, in milliseconds. A
/// look costs a busy thread some 60 microseconds with what it has to fetch
/// anew, and what holds up a frame for 10 ms is still at it then. A step of
/// the physics comes every 3 ms, and beyond the longest it stands still.
const GAME_LOOKS: Range<f64> = 10.0..1_000.0;
const PHYSICS_LOOKS: Range<f64> = 4.0..1_000.0;

/// How much longer than usual a long frame and a long step are, in
/// milliseconds, and one in how many is kept whatever its length. A usual
/// step is over before anybody looks.
const FRAME: (f64, u64) = (8.0, 500);
const STEP: (f64, u64) = (5.0, u64::MAX);

/// One of the game's threads, told of by itself.
struct Told {
    name: &'static str,
    /// Set by the thread's first beat.
    thread: OnceLock<Option<Watched>>,
    /// The performance counter at its last beat.
    beat: AtomicI64,
}

impl Told {
    const fn new(name: &'static str) -> Told {
        Told {
            name,
            thread: OnceLock::new(),
            beat: AtomicI64::new(0),
        }
    }

    /// A beat, on the thread itself, so it answers at once.
    fn beat(&self, counter: i64) {
        self.thread.get_or_init(this_thread);
        self.beat.store(counter, Ordering::Release);
    }
}

static GAME: Told = Told::new("game");
static PHYSICS: Told = Told::new("physics");

/// The running thread, which runs until the process ends.
static RUNNING: OnceLock<JoinHandle<()>> = OnceLock::new();

/// The session's totals, which the exit summary reads.
static TOTALS: Mutex<Option<Totals>> = Mutex::new(None);

/// A frame starts, on the thread that draws.
pub fn frame_started(counter: i64) {
    GAME.beat(counter);
}

/// A step of the physics ends, on its thread.
pub fn step_ended(counter: i64) {
    PHYSICS.beat(counter);
}

/// Starts looking, writing into the session folder `folder`.
pub fn install(folder: &Path) {
    let (name, header) = FILE;
    let file = File::create(folder.join(name)).and_then(|file| {
        let mut file = BufWriter::new(file);
        file.write_all(header.as_bytes())?;
        Ok(file)
    });
    let file = match file {
        Ok(file) => file,
        Err(error) => {
            LOG.warning(&format!(
                "could not make the file for the game's long frames, {error}, so nobody looks at them"
            ));
            return;
        }
    };
    let spawned = thread::Builder::new()
        .name("acevo-diag stalls".to_owned())
        .spawn(move || run(file));
    match spawned.map(|thread| RUNNING.set(thread)) {
        Ok(Ok(())) => LOG.info(
            "what the game does in a long frame or a long step of the physics is written down",
        ),
        Ok(Err(_)) => LOG.warning("the game's long frames were already looked at"),
        Err(error) => LOG.warning(&format!(
            "could not start looking at the game's long frames, {error}"
        )),
    }
}

/// Writes the session's totals, for the summary at the end of the log.
pub fn write_summary() {
    let totals = *TOTALS.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(totals) = totals {
        LOG.info(&totals.summary());
    }
}

fn run(mut file: BufWriter<File>) {
    if let Err(error) = follow(&mut file) {
        LOG.warning(&format!(
            "the file for the game's long frames stopped taking rows, {error}, so the rest goes unwritten"
        ));
    }
}

/// One thread as this one follows it.
struct Followed {
    told: &'static Told,
    beats: Beats,
    /// As `GAME_LOOKS` says it.
    looked_at: Range<f64>,
    last: i64,
    room: Option<Room>,
}

impl Followed {
    fn new(told: &'static Told, beats: Beats, looked_at: Range<f64>) -> Followed {
        Followed {
            told,
            beats,
            looked_at,
            last: 0,
            room: None,
        }
    }

    /// The start and the end of a beat that is over since the last call.
    fn ended(&mut self) -> Option<(i64, i64)> {
        let beat = self.told.beat.load(Ordering::Acquire);
        let last = std::mem::replace(&mut self.last, beat);
        (last != 0 && beat > last).then_some((last, beat))
    }

    /// Looks at the thread now, where its beat has gone on for long enough,
    /// and says how long it stood still for it.
    fn look(&mut self, ms: impl Fn(i64, i64) -> f64, looks: &mut Looks) -> Option<Duration> {
        let counter = clock::performance_counter()?;
        if !self.looked_at.contains(&ms(self.last, counter)) {
            return None;
        }
        let watched = self.told.thread.get()?.as_ref()?;
        let room = self.room.get_or_insert_with(|| watched.room());
        let mut calls = Vec::new();
        let held = watched.calls(room, &mut calls)?;
        looks.add(Look {
            counter,
            thread: self.told.name,
            calls,
        });
        Some(held)
    }
}

fn follow(file: &mut BufWriter<File>) -> io::Result<()> {
    let Some(ticks) = clock::performance_frequency() else {
        return Ok(());
    };
    #[expect(
        clippy::cast_precision_loss,
        reason = "a length of time in ticks is far below what an f64 holds whole"
    )]
    let ms = |from: i64, to: i64| to.saturating_sub(from) as f64 * 1_000.0 / ticks as f64;
    let mut threads = [
        Followed::new(&GAME, Beats::new("frame", FRAME.0, FRAME.1), GAME_LOOKS),
        Followed::new(&PHYSICS, Beats::new("step", STEP.0, STEP.1), PHYSICS_LOOKS),
    ];
    let (mut looks, mut names) = (Looks::default(), HashMap::new());
    let (mut totals, mut number) = (Totals::default(), 0_u64);
    loop {
        #[expect(
            clippy::disallowed_methods,
            reason = "this thread is the mod's own and only looks at the clock's pace, and no other wait keeps to a millisecond"
        )]
        thread::sleep(EVERY);
        for followed in &mut threads {
            let Some((start, end)) = followed.ended() else {
                continue;
            };
            let length = ms(start, end);
            let Some(kept) = followed.beats.ended(length) else {
                continue;
            };
            number = number.saturating_add(1);
            let event = Event {
                number,
                kind: followed.beats.kind(kept),
                start,
                length,
                usual: kept.usual,
            };
            for look in looks.between(start, end) {
                let calls: Vec<_> = look
                    .calls
                    .iter()
                    .map(|address| name(&mut names, *address))
                    .collect();
                file.write_all(
                    event
                        .line(ms(start, look.counter), look.thread, &calls)
                        .as_bytes(),
                )?;
            }
            if kept.long {
                let long = if followed.told.name == GAME.name {
                    &mut totals.long_frames
                } else {
                    &mut totals.long_steps
                };
                *long = long.saturating_add(1);
            }
            file.flush()?;
            *TOTALS.lock().unwrap_or_else(PoisonError::into_inner) = Some(totals);
        }
        for followed in &mut threads {
            if let Some(held) = followed.look(ms, &mut looks) {
                totals.looks = totals.looks.saturating_add(1);
                totals.held = totals.held.saturating_add(held.as_micros());
                totals.most_held = totals.most_held.max(held.as_micros());
            }
        }
    }
}

/// An address by its module, asked of Windows once.
fn name(names: &mut HashMap<usize, String>, address: usize) -> String {
    names
        .entry(address)
        .or_insert_with(|| {
            let module = module_at(address);
            named(
                address,
                module.as_ref().map(|own| (own.name.as_str(), own.base)),
            )
        })
        .clone()
}
