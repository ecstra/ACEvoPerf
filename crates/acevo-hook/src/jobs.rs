//! Notes when each job of the game's groups of threads runs and on which of
//! them, for a development build, so it is known what a frame waits for
//! (BUILD-048). The job of the free roam ground gets time stamps of its own
//! on top, as the game's own thread has them in `frame_steps`.

use std::ops::Range;
use std::ptr;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};

use acevo_sys::game::{self, Jobs};
use acevo_sys::win32::GetCurrentThreadId;

use crate::frame_steps::{self, Ring, Stamp, stamp_calls};
use crate::patch::{Cave, Image, PatchError, code, overwrite};

/// How many jobs are kept until they are taken.
const ROOM: usize = 8_192;

/// Runs a job, the object's third function. What comes second only the job
/// knows.
type Run = unsafe extern "system-unwind" fn(job: usize, with: usize);

/// A job that ran.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Job {
    /// The function that runs an object of its kind.
    pub kind: usize,
    /// What the object holds first, the job's own function for many kinds.
    pub holds: usize,
    /// Its start and its end by the clock of the stamps.
    pub start: u64,
    pub end: u64,
    /// The threads it began and ended on, which differ where it waited.
    pub threads: [u32; 2],
}

/// A place for one job, written by the thread that ran it.
struct Slot {
    /// The number of the job that is whole in here, counted from one.
    whole: AtomicU32,
    kind: AtomicUsize,
    holds: AtomicUsize,
    start: AtomicU64,
    end: AtomicU64,
    threads: [AtomicU32; 2],
}

/// Where every thread leaves its jobs and one thread takes them.
struct Shelf {
    /// How many jobs were left, going round at 2 to the 32.
    left: AtomicU32,
    slots: [Slot; ROOM],
}

impl Shelf {
    #[expect(
        clippy::large_stack_arrays,
        reason = "the mod's one shelf is a static, made as it is built"
    )]
    const fn new() -> Shelf {
        Shelf {
            left: AtomicU32::new(0),
            slots: [const {
                Slot {
                    whole: AtomicU32::new(0),
                    kind: AtomicUsize::new(0),
                    holds: AtomicUsize::new(0),
                    start: AtomicU64::new(0),
                    end: AtomicU64::new(0),
                    threads: [const { AtomicU32::new(0) }; 2],
                }
            }; ROOM],
        }
    }

    fn put(&self, job: &Job) {
        let number = self.left.fetch_add(1, Ordering::Relaxed);
        let Some(slot) = self.slot(number) else {
            return;
        };
        slot.whole.store(0, Ordering::Release);
        slot.kind.store(job.kind, Ordering::Relaxed);
        slot.holds.store(job.holds, Ordering::Relaxed);
        slot.start.store(job.start, Ordering::Relaxed);
        slot.end.store(job.end, Ordering::Relaxed);
        for (place, thread) in slot.threads.iter().zip(job.threads) {
            place.store(thread, Ordering::Relaxed);
        }
        slot.whole.store(number.wrapping_add(1), Ordering::Release);
    }

    /// Hands over the jobs from the number `from` on, and answers the next
    /// number and whether none was lost. One that is just being left is
    /// for the next time, with all behind it.
    fn take(&self, from: u32, each: &mut impl FnMut(Job)) -> (u32, bool) {
        let to = self.left.load(Ordering::Acquire);
        let count = to.wrapping_sub(from);
        let kept = count.min(u32::try_from(ROOM).unwrap_or(u32::MAX));
        let mut number = to.wrapping_sub(kept);
        while number != to {
            let Some(slot) = self.slot(number) else {
                break;
            };
            if slot.whole.load(Ordering::Acquire) != number.wrapping_add(1) {
                break;
            }
            each(Job {
                kind: slot.kind.load(Ordering::Relaxed),
                holds: slot.holds.load(Ordering::Relaxed),
                start: slot.start.load(Ordering::Relaxed),
                end: slot.end.load(Ordering::Relaxed),
                threads: [0, 1].map(|end: usize| {
                    slot.threads
                        .get(end)
                        .map_or(0, |thread| thread.load(Ordering::Relaxed))
                }),
            });
            number = number.wrapping_add(1);
        }
        (number, kept == count)
    }

    fn slot(&self, number: u32) -> Option<&Slot> {
        self.slots.get(usize::try_from(number).ok()? % ROOM)
    }
}

static SHELF: Shelf = Shelf::new();

/// How far the jobs were taken.
static TAKEN: AtomicU32 = AtomicU32::new(0);

/// What the ground's job holds first, 0 before it is known.
static GROUND: AtomicUsize = AtomicUsize::new(0);

/// The stamps of the ground's job, and how far they were taken.
static RING: Ring = Ring::new();
static STAMPS: AtomicU32 = AtomicU32::new(0);

/// The ground's calls that are stamped, by their number.
static CALLS: OnceLock<Vec<usize>> = OnceLock::new();

/// The addresses the game's exe takes up.
static EXE: OnceLock<Range<usize>> = OnceLock::new();

/// Why the jobs are not noted.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error("the game's exe was not found in the process")]
    NoImage,
    #[error("the exe's build stamp could not be read")]
    NoStamp,
    #[error("the exe's build stamp is {0:#010X}, not a build whose patch spots the mod knows")]
    OtherBuild(u32),
    #[error("the mod does not know how {0} runs its jobs")]
    NotOnThisBuild(&'static str),
    #[error("the jobs are already noted")]
    AlreadyInstalled,
    #[error(transparent)]
    Patch(#[from] PatchError),
}

/// Checks the build and the bytes, then has every job noted. It goes in
/// behind every fix, as the stamps of a frame do.
pub fn install() -> Result<(), InstallError> {
    let image = Image::main().ok_or(InstallError::NoImage)?;
    let stamp = image.stamp().ok_or(InstallError::NoStamp)?;
    let build = game::build(stamp).ok_or(InstallError::OtherBuild(stamp))?;
    let jobs = build
        .jobs
        .as_ref()
        .ok_or(InstallError::NotOnThisBuild(build.name))?;
    image.check(&[(jobs.run, &jobs.run_bytes)])?;
    let exe = image.span().ok_or(InstallError::NoStamp)?;
    let (pairs, _) = jobs.ground_calls.as_chunks::<2>();
    let places = pairs.iter().map(|[site, _]| *site).collect();
    if EXE.set(exe).is_err() || CALLS.set(places).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    stamp_calls(image, &RING, pairs)?;
    let ground = image.address(jobs.ground).ok_or(PatchError::OutOfReach)?;
    GROUND.store(ground, Ordering::Relaxed);
    let ours: Run = on_job;
    let cave = Cave::reserve(image, code::JUMP_LEN)?;
    cave.fill(&code::jump(ours as usize))?;
    let at = jobs
        .run
        .checked_add(jobs.call_at)
        .ok_or(PatchError::OutOfReach)?;
    let site = image.address(at).ok_or(PatchError::OutOfReach)?;
    let [call, d0, d1, d2, d3] = code::call(site, cave.address()).ok_or(PatchError::OutOfReach)?;
    let own = jobs
        .run_bytes
        .get(jobs.call_at..)
        .and_then(|rest| rest.get(..Jobs::CALL_LEN))
        .ok_or(PatchError::OutOfReach)?;
    // a `nop` for the sixth byte
    overwrite(image, at, own, &[call, d0, d1, d2, d3, 0x90])?;
    Ok(())
}

/// A helper runs a job, whose object the game hands over with whatever it
/// takes.
unsafe extern "system-unwind" fn on_job(job: usize, with: usize) {
    let object = ptr::with_exposed_provenance::<usize>(job);
    // SAFETY: the bytes this call stands in for read the object's table from here.
    let table = unsafe { object.read() };
    // SAFETY: the game keeps every such object in room for eight words, and this is the second.
    let holds = unsafe { object.wrapping_add(1).read() };
    let runs = ptr::with_exposed_provenance::<Run>(table).wrapping_add(2);
    // SAFETY: the bytes this call stands in for call the table's third function.
    let run = unsafe { runs.read() };
    let ground = holds == GROUND.load(Ordering::Relaxed);
    let first = thread();
    if ground {
        RING.follow(first);
    }
    let start = frame_steps::now();
    // SAFETY: the game's own call with the arguments the game passed.
    unsafe { run(job, with) };
    let end = frame_steps::now();
    if ground {
        RING.follow(0);
    }
    SHELF.put(&Job {
        kind: run as usize,
        holds,
        start,
        end,
        threads: [first, thread()],
    });
}

fn thread() -> u32 {
    // SAFETY: the call takes nothing and answers a number.
    unsafe { GetCurrentThreadId() }
}

/// Where in the exe the function of a job stands, its own where the object
/// holds it and else the one that runs all of its kind.
#[must_use]
pub fn name(job: &Job) -> usize {
    EXE.get().map_or(0, |exe| name_in(exe, job))
}

fn name_in(exe: &Range<usize>, job: &Job) -> usize {
    let own = if exe.contains(&job.holds) {
        job.holds
    } else {
        job.kind
    };
    own.saturating_sub(exe.start)
}

/// Whether a job is the one of the ground.
#[must_use]
pub fn is_ground(job: &Job) -> bool {
    job.holds == GROUND.load(Ordering::Relaxed)
}

/// Hands over each job that ended since the last taking, and answers whether
/// none was lost. One thread alone takes.
pub fn take(mut each: impl FnMut(Job)) -> bool {
    let (next, all) = SHELF.take(TAKEN.load(Ordering::Relaxed), &mut each);
    TAKEN.store(next, Ordering::Relaxed);
    all
}

/// The same for the stamps of the ground's job, which a frame waits for, so
/// none is left while a frame starts.
pub fn take_stamps(mut each: impl FnMut(Stamp)) -> bool {
    let (next, all) = RING.take(STAMPS.load(Ordering::Relaxed), &mut each);
    STAMPS.store(next, Ordering::Relaxed);
    all
}

/// Where the ground's call of a number stands in the exe.
#[must_use]
pub fn place(call: u16) -> Option<usize> {
    CALLS.get()?.get(usize::from(call)).copied()
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicUsize;

    use super::*;

    fn job(number: usize) -> Job {
        let at = u64::try_from(number).unwrap();
        Job {
            kind: 0x1000 + number,
            holds: number,
            start: 10 * at,
            end: 10 * at + 7,
            threads: [3, 4],
        }
    }

    fn taken(shelf: &Shelf, from: u32) -> (Vec<usize>, u32, bool) {
        let mut own = Vec::new();
        let (next, all) = shelf.take(from, &mut |job| own.push(job.holds));
        (own, next, all)
    }

    #[test]
    fn jobs_are_handed_over_whole_and_once() {
        let shelf = Shelf::new();
        // as after a long session, right before the count goes round
        let start = u32::MAX - 1;
        shelf.left.store(start, Ordering::Relaxed);
        for number in 1..=3 {
            shelf.put(&job(number));
        }
        let mut own = Vec::new();
        let (next, all) = shelf.take(start, &mut |job| own.push(job));
        assert_eq!((next, all), (1, true));
        assert_eq!(own, [job(1), job(2), job(3)]);
        assert_eq!(taken(&shelf, next), (vec![], 1, true));
    }

    #[test]
    fn a_job_that_is_just_being_left_is_for_the_next_time() {
        let shelf = Shelf::new();
        shelf.put(&job(1));
        // one thread has its number and has not written yet, the next is done
        let late = shelf.left.fetch_add(1, Ordering::Relaxed);
        shelf.put(&job(3));
        assert_eq!(taken(&shelf, 0), (vec![1], 1, true));
        let slot = shelf.slot(late).unwrap();
        slot.holds.store(2, Ordering::Relaxed);
        slot.whole.store(late + 1, Ordering::Release);
        assert_eq!(taken(&shelf, 1), (vec![2, 3], 3, true));
    }

    #[test]
    fn more_than_there_is_room_for_says_so_and_keeps_the_newest() {
        let shelf = Shelf::new();
        for number in 0..ROOM + 5 {
            shelf.put(&job(number));
        }
        let (own, next, all) = taken(&shelf, 0);
        assert!(!all);
        assert_eq!(own, (5..ROOM + 5).collect::<Vec<_>>());
        assert_eq!(usize::try_from(next).unwrap(), ROOM + 5);
    }

    #[test]
    fn a_job_is_named_by_its_own_function_where_it_holds_one() {
        let exe = 0x1000..0x9000;
        let with = |holds| name_in(&exe, &Job { holds, ..job(7) });
        assert_eq!(with(0x8FFF), 0x7FFF);
        // what lies outside is a thing of the job's, so its kind names it
        assert_eq!(with(0x9000), 7);
        assert_eq!(with(0xFFF), 7);
    }

    static RAN: AtomicUsize = AtomicUsize::new(0);

    unsafe extern "system-unwind" fn work(job: usize, with: usize) {
        RAN.store(job ^ with, Ordering::Relaxed);
    }

    #[test]
    fn a_job_runs_with_what_it_was_given_and_is_noted() {
        // the table's third function runs it
        let run: Run = work;
        let table = [0, 0, run as usize];
        let object = [table.as_ptr().expose_provenance(), 0xF_22A7];
        let at = object.as_ptr().expose_provenance();
        let before = frame_steps::now();
        // SAFETY: the object is laid out as the game's, and its function takes any two numbers.
        unsafe { on_job(at, 0x55) };
        let behind = frame_steps::now();
        assert_eq!(RAN.load(Ordering::Relaxed), at ^ 0x55);
        let mut own = Vec::new();
        assert!(take(|job| own.push(job)));
        assert_eq!(own.len(), 1);
        let [job] = own[..] else { unreachable!() };
        assert_eq!((job.kind, job.holds), (run as usize, 0xF_22A7));
        assert_eq!(job.threads, [thread(), thread()]);
        assert!(before <= job.start && job.start <= job.end && job.end <= behind);
        assert!(!is_ground(&job));
        assert!(is_ground(&Job { holds: 0, ..job }));
    }

    #[test]
    fn an_exe_whose_jobs_nobody_knows_is_left_alone() {
        assert!(matches!(
            install(),
            Err(InstallError::OtherBuild(_) | InstallError::NoStamp)
        ));
        assert_eq!(place(0), None);
    }
}
