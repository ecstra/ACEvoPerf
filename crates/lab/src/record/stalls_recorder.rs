//! Looks at the game's own thread and at the physics' once a frame or a step
//! has gone on for a while, and writes down what both were busy with where
//! one takes far too long, for `stalls` to say which. Who holds a lock they
//! wait for is looked at too, and all workers of the game once a frame is
//! late. It only runs inside the game, so a launch proves it, beside the
//! tests of `stalls`.

use std::collections::HashMap;
use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::ops::Range;
use std::path::Path;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use engine::clock;
use engine::process::{module_at, thread_name, threads_named};

use crate::hook::thread_stacks::{Room, Watched, this_thread, thread as thread_by};
use crate::record::LOG;
use crate::record::stalls::{Beats, Event, FILE, Look, Looks, Others, Totals, called, named};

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

/// What the names of the threads that do the game's jobs have in common, as
/// in `Resource Manager Worker 2`, and how often the threads are gone
/// through for them.
const WORKER: &str = " Worker ";
const WORKERS_EVERY: Duration = Duration::from_secs(10);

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
static TOTALS: Mutex<Option<(Totals, Others)>> = Mutex::new(None);

/// A frame starts, on the thread that draws.
pub fn frame_started(counter: i64) {
    GAME.beat(counter);
}

/// A step of the physics ends, on its thread.
pub fn step_ended(counter: i64) {
    PHYSICS.beat(counter);
}

/// The file in the development build's home folder without which nobody looks
/// at the threads. Following a thread's calls ended the game once, as it was
/// paused, since Windows' own way to do it reads wherever a frame points. The
/// walk is the mod's own now, and until it went through some launches one only
/// does it where it is asked for.
const ASKED: &str = "acevo_look_at_threads.txt";

/// Starts looking where the file for it lies in `home`, writing into the
/// session folder `folder`.
pub fn install(home: Option<&Path>, folder: &Path) {
    if !home.is_some_and(|home| home.join(ASKED).is_file()) {
        return;
    }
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
    if let Some((totals, others)) = totals {
        LOG.info(&totals.summary());
        LOG.info(&others.summary());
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

    /// Looks at the thread now, where its beat has gone on for long enough.
    fn look(&mut self, ms: impl Fn(i64, i64) -> f64, looks: &mut Looks) -> Option<Seen> {
        let counter = clock::performance_counter()?;
        let gone = ms(self.last, counter);
        if !self.looked_at.contains(&gone) {
            return None;
        }
        let watched = self.told.thread.get()?.as_ref()?;
        let room = self.room.get_or_insert_with(|| watched.room());
        let mut calls = Vec::new();
        let held = watched.calls(room, &mut calls)?;
        looks.add(Look {
            counter,
            thread: self.told.name.into(),
            calls,
        });
        Some(Seen {
            held,
            holder: room.holder(),
            late: self.told.name == GAME.name && self.beats.overdue(gone),
        })
    }
}

/// What a look at one of the two threads found beside its calls.
struct Seen {
    /// How long the thread stood still for it.
    held: Duration,
    /// Who holds the lock it waits for.
    holder: Option<u32>,
    /// Whether it is a frame that is late.
    late: bool,
}

/// The other threads that are looked at now and then.
#[derive(Default)]
struct Beside {
    /// Each by its number, with its name, where it could be opened.
    known: HashMap<u32, Option<(Arc<str>, Watched)>>,
    workers: Vec<u32>,
    gone_through: Option<Instant>,
    room: Option<Room>,
}

impl Beside {
    /// Goes through the game's threads for its workers, now and then, and
    /// says whether it did.
    fn go_through(&mut self) -> bool {
        if self
            .gone_through
            .is_some_and(|last| last.elapsed() < WORKERS_EVERY)
        {
            return false;
        }
        // a number may be another thread's by now
        self.known.clear();
        self.workers = threads_named(WORKER).into_iter().map(|own| own.0).collect();
        self.gone_through = Some(Instant::now());
        true
    }

    /// Looks at the thread `id` now and says how long it stood still.
    fn look(&mut self, id: u32, holds: bool, looks: &mut Looks) -> Option<Duration> {
        let (name, watched) = self
            .known
            .entry(id)
            .or_insert_with(|| {
                let name = called(thread_name(id).as_deref(), id);
                Some((name.into(), thread_by(id)?))
            })
            .as_ref()?;
        let counter = clock::performance_counter()?;
        let room = self.room.get_or_insert_with(|| watched.room());
        let mut calls = Vec::new();
        let held = watched.calls(room, &mut calls)?;
        let thread = if holds {
            format!("holds the lock: {name}").into()
        } else {
            Arc::clone(name)
        };
        looks.add(Look {
            counter,
            thread,
            calls,
        });
        Some(held)
    }
}

/// One look more, for which a thread stood still so long.
fn count(totals: &mut Totals, held: Duration) {
    totals.looks = totals.looks.saturating_add(1);
    totals.held = totals.held.saturating_add(held.as_micros());
    totals.most_held = totals.most_held.max(held.as_micros());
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
    let (mut beside, mut others) = (Beside::default(), Others::default());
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
                        .line(ms(start, look.counter), &look.thread, &calls)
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
            *TOTALS.lock().unwrap_or_else(PoisonError::into_inner) = Some((totals, others));
        }
        let mut looked = false;
        for followed in &mut threads {
            let Some(seen) = followed.look(ms, &mut looks) else {
                continue;
            };
            looked = true;
            count(&mut totals, seen.held);
            let holder = seen.holder.map(|id| (id, true));
            let workers = beside.workers.clone();
            let workers = workers.into_iter().filter(|_| seen.late);
            for (id, holds) in holder.into_iter().chain(workers.map(|id| (id, false))) {
                let Some(held) = beside.look(id, holds, &mut looks) else {
                    continue;
                };
                count(&mut totals, held);
                let counted = if holds {
                    &mut others.holders
                } else {
                    &mut others.workers
                };
                *counted = counted.saturating_add(1);
            }
        }
        // it takes up to a tenth of a second, so never while something may be late, and the beats that went by meanwhile are no single long one
        if !looked && beside.go_through() {
            for followed in &mut threads {
                followed.last = 0;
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
