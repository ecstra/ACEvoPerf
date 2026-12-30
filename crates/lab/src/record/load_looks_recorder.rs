//! Looks at the game's threads 50 times a second while a world loads and
//! writes down what each is in the middle of, for `load_looks` to say how. A
//! launch may ask for looks all the time instead, 250 times a second at the
//! thread of the frames and at one of the others by turns, to see what a
//! drive is busy with. Either slows the game a little, so a launch has it only
//! where it asks for it. It only runs inside the game, so a launch proves it,
//! beside the tests of `load_looks` and of the walk.

use std::collections::HashMap;
use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::Path;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicI64, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use engine::clock;
use engine::process::{module_at, threads_named};

use crate::hook::thread_stacks::{Room, Watched, thread as thread_by};
use crate::record::LOG;
use crate::record::load_looks::{self, LOOKS, Loading, STACKS, Stacks};
use crate::record::stalls::{called, named};

/// The recorder's names in the file that asks for it, for the loads alone and
/// for all the time.
pub const NAME: &str = "load";
pub const ALL_THE_TIME: &str = "threads";

const EVERY: Duration = Duration::from_millis(20);
const EVERY_ALL_THE_TIME: Duration = Duration::from_millis(4);

/// How often the game's threads are gone through while a world loads. The
/// game makes more of them in the middle of it. It takes up to a tenth of a
/// second, so all the time it is done less often.
const THREADS_EVERY: Duration = Duration::from_secs(2);
const THREADS_ALL_THE_TIME: Duration = Duration::from_secs(20);

/// The performance counter at the last frame of a world, or nought.
static LAST: AtomicI64 = AtomicI64::new(0);

/// The running thread, which runs until the process ends.
static RUNNING: OnceLock<JoinHandle<()>> = OnceLock::new();

/// A frame of a world starts, on the thread that draws.
pub fn frame_started(counter: i64) {
    LAST.store(counter, Ordering::Relaxed);
}

/// Starts looking, in loads or `always`, writing into the session folder
/// `folder`.
pub fn install(folder: &Path, always: bool) {
    let files = open(folder, LOOKS).and_then(|looks| Ok((looks, open(folder, STACKS)?)));
    let (looks, stacks) = match files {
        Ok(files) => files,
        Err(error) => {
            LOG.warning(&format!(
                "could not make the files for what a load is busy with, {error}, so nobody looks at one"
            ));
            return;
        }
    };
    let spawned = thread::Builder::new()
        .name("acevo-diag load".to_owned())
        .spawn(move || {
            if let Err(error) = follow(looks, stacks, always) {
                LOG.warning(&format!(
                    "the files for what a load is busy with stopped taking rows, {error}, so the rest goes unwritten"
                ));
            }
        });
    match spawned.map(|thread| RUNNING.set(thread)) {
        Ok(Ok(())) if always => LOG.info(
            "what the game's threads are busy with is written down all the time, 250 times a second",
        ),
        Ok(Ok(())) => LOG.info(
            "what the game's threads are busy with while a world loads is written down, 50 times a second",
        ),
        Ok(Err(_)) => LOG.warning("the loads were already looked at"),
        Err(error) => LOG.warning(&format!("could not start looking at the loads, {error}")),
    }
}

fn open(folder: &Path, (name, header): (&str, &str)) -> io::Result<BufWriter<File>> {
    let mut file = BufWriter::new(File::create(folder.join(name))?);
    file.write_all(header.as_bytes())?;
    Ok(file)
}

/// One of the game's threads.
struct Followed {
    id: u32,
    name: String,
    watched: Watched,
}

/// The game's threads that have a part in a load.
fn threads() -> Vec<Followed> {
    threads_named("")
        .into_iter()
        .filter(|(_, name)| load_looks::has_a_part(name))
        .filter_map(|(id, name)| {
            Some(Followed {
                id,
                name: called(Some(&name), id),
                watched: thread_by(id)?,
            })
        })
        .collect()
}

fn follow(mut looks: BufWriter<File>, mut stacks: BufWriter<File>, always: bool) -> io::Result<()> {
    let (every, threads_every) = if always {
        (EVERY_ALL_THE_TIME, THREADS_ALL_THE_TIME)
    } else {
        (EVERY, THREADS_EVERY)
    };
    let mut round = 0_usize;
    let Some(ticks) = clock::performance_frequency() else {
        return Ok(());
    };
    #[expect(
        clippy::cast_precision_loss,
        reason = "a counter in milliseconds is far below what an f64 holds to a thousandth"
    )]
    let ms = |counter: i64| counter as f64 * 1_000.0 / ticks as f64;
    let (mut loading, mut numbers) = (Loading::default(), Stacks::default());
    let (mut names, mut known) = (HashMap::new(), Vec::new());
    let mut gone_through: Option<Instant> = None;
    let mut room: Option<Room> = None;
    let mut calls = Vec::new();
    loop {
        #[expect(
            clippy::disallowed_methods,
            reason = "this thread is the mod's own and looks at the clock's pace"
        )]
        thread::sleep(every);
        let Some(now) = clock::performance_counter() else {
            continue;
        };
        round = round.wrapping_add(1);
        if !always && !loading.is_on(ms(now), ms(LAST.load(Ordering::Relaxed))) {
            if gone_through.take().is_some() {
                known.clear();
                looks.flush()?;
                stacks.flush()?;
            }
            continue;
        }
        if gone_through.is_none_or(|last| last.elapsed() >= threads_every) {
            known = threads();
            gone_through = Some(Instant::now());
            // a game that ends in the middle of a load leaves what there is
            looks.flush()?;
            stacks.flush()?;
        }
        let count = known.len();
        for (index, followed) in known.iter().enumerate() {
            if always && !load_looks::has_a_turn(&followed.name, index, round, count) {
                continue;
            }
            let Some(counter) = clock::performance_counter() else {
                continue;
            };
            let room = room.get_or_insert_with(|| followed.watched.room());
            if followed.watched.calls(room, &mut calls).is_none() {
                continue;
            }
            let (number, new) = numbers.number(&calls);
            if new {
                let calls: Vec<_> = calls.iter().map(|&at| name(&mut names, at)).collect();
                stacks.write_all(load_looks::stack(number, &calls).as_bytes())?;
            }
            let row = load_looks::look(counter, followed.id, &followed.name, number);
            looks.write_all(row.as_bytes())?;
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
