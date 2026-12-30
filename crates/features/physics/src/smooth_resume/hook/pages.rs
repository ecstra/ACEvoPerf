//! The job of the game's pages, which a frame no longer waits for where a
//! page's script takes long. The script stops between two steps, the frame
//! goes on with the last picture of the pages, and the next frame lets the
//! script go on in the same part of it in which the game runs its pages. So
//! the two never run beside each other where the game has them run one after
//! the other, and what the frame's own thread wants of the pages meanwhile has
//! the job run to its end first. What the game says meanwhile is kept, and the
//! word that another page is to come always is, since a script of 15 to 25 ms
//! follows it. The job says all that before anything else.

pub(super) mod said;

use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use engine::guard::guard;
use engine::import_calls::exported;
use engine::patch::code::jump;
use engine::patch::{Cave, Image, PatchError, jump_instead};
use engine::process::{self, read_pointer};
use engine::sys::win32::GetCurrentThreadId;

use self::said::Say;
use super::{InstallError, Jobs};
use crate::smooth_resume::beside::Beside;
use crate::smooth_resume::halt::{End, Halt, Step};
use crate::smooth_resume::places::pages::{
    ENTER_LEN, LIBRARY, MENUS_OPEN, MENUS_TURN, Pages, SCRIPTS, SCRIPTS_ISOLATE, VIEW_OF_ENGINE,
    VIEW_SCRIPTS,
};

/// How long a frame waits for the pages before their script is to stop.
pub(super) const BUDGET: Duration = Duration::from_millis(3);

/// How long a script stands before it goes on by itself. No frame of a drive
/// takes as long, so by then the frame's thread waits for something the script
/// holds.
const LONGEST: Duration = Duration::from_millis(250);

/// The start of the pages' turn, and the running of their scripts and their
/// layout, by what each gets.
type Start = unsafe extern "system-unwind" fn(menus: usize, time: f32, more: usize) -> usize;
type Run = unsafe extern "system-unwind" fn(menus: usize, time: f32, views: usize) -> usize;

/// A list for what the pages draw made fresh.
type FreshList = unsafe extern "system-unwind" fn(menus: usize) -> usize;

/// The names over the other cars.
type Nameplates = unsafe extern "system-unwind" fn(names: usize, time: f32, more: usize) -> usize;

/// Running the next job of a group, and whether there was one.
type RunOne = unsafe extern "system-unwind" fn(jobs: usize) -> bool;

/// What each function the engine has for the game calls first.
type Enter = unsafe extern "system-unwind" fn() -> usize;

/// A function of the game's that a page's script calls, by the object it
/// belongs to and what the script passes.
type Handler = unsafe extern "system-unwind" fn(handler: usize, passed: usize) -> usize;

/// The game's word that another page is to come, with what says it.
type Change =
    unsafe extern "system-unwind" fn(to: usize, message: usize, place: usize, says: Say) -> usize;

/// V8's own call to have a script that runs come by a function at its next
/// step, by the isolate it runs in.
type Interrupt = unsafe extern "C" fn(isolate: usize, comes_by: ComesBy, with: *mut c_void);
type ComesBy = unsafe extern "C" fn(isolate: usize, with: *mut c_void);

pub(super) struct Own {
    start: Start,
    run: Run,
    fresh_list: FreshList,
    nameplates: Nameplates,
    say: Say,
    /// The jump by which the game says things, which leads to the mod first.
    says: usize,
    /// Whether the world goes on behind the pages.
    goes_on: fn() -> bool,
    /// What every message has in its table, by which it is told.
    merge: usize,
    wait: Jobs,
    run_one: RunOne,
    enter: Enter,
    interrupt: Interrupt,
}

/// Set before any call reaches the mod.
static OWN: OnceLock<Own> = OnceLock::new();

static HALT: Halt = Halt::new();

/// The job's thread while it runs the pages' scripts and layout, or nought,
/// and the isolate they run in.
static JOB: AtomicU32 = AtomicU32::new(0);
static ISOLATE: AtomicUsize = AtomicUsize::new(0);

/// How deep that thread is in functions of the game's a script called, and
/// whether the script was to stop in one. Only that thread uses both.
static IN_GAME: AtomicU32 = AtomicU32::new(0);
static MISSED: AtomicBool = AtomicBool::new(false);

/// The frame's own thread. It alone uses what follows, but for a look at
/// `BETWEEN`.
static FRAME: AtomicU32 = AtomicU32::new(0);

/// Whether the job of an earlier frame is still under way.
static UNDER_WAY: AtomicBool = AtomicBool::new(false);

/// Whether the frame's thread is past its waiting for that job and before the
/// next turn of the pages, so that the job stands.
static BETWEEN: AtomicBool = AtomicBool::new(false);

/// Whether that job was done outside of a turn, so that what it painted waits
/// for the end of the next one.
static PAINTED: AtomicBool = AtomicBool::new(false);

/// Whether the job of this turn is to say what was kept before its scripts.
static HANDED: AtomicBool = AtomicBool::new(false);

/// What runs that job, and the count of open ones.
static JOBS: AtomicUsize = AtomicUsize::new(0);
static OPEN: AtomicUsize = AtomicUsize::new(0);

/// The page that is built beside the frames.
static BESIDE: Mutex<Option<Beside>> = Mutex::new(None);

/// How often a script went on by itself.
static LEFT: AtomicU32 = AtomicU32::new(0);

/// Stands in the ways of the game to its pages, once all bytes are checked.
// #[gamma::skip(reason = "only the game's own exe has the bytes this changes")]
pub(super) fn install(game: Image, places: &Pages, wait: Jobs) -> Result<(), InstallError> {
    let image_of = |name: &str, stamp: u32| {
        let module = process::modules()
            .into_iter()
            .find(|module| module.name().eq_ignore_ascii_case(name))
            .ok_or_else(|| InstallError::NoLibrary(name.to_owned()))?;
        let image = Image::of(&module);
        if image.stamp() == Some(stamp) {
            Ok(image)
        } else {
            Err(InstallError::OtherLibrary(name.to_owned()))
        }
    };
    let library = image_of(LIBRARY, places.library_stamp)?;
    image_of(SCRIPTS, places.scripts_stamp)?;
    let interrupt = exported(
        SCRIPTS,
        c"?RequestInterrupt@Isolate@v8@@QEAAXP6AXPEAV12@PEAX@Z1@Z",
    )
    .ok_or_else(|| InstallError::NoLibrary(SCRIPTS.to_owned()))?;
    game.check(&places.game_runs())?;
    library.check(&places.library_runs())?;

    let (enter_at, enter_bytes) = &places.enter;
    let first = enter_bytes.get(..ENTER_LEN);
    let behind = enter_at.checked_add(ENTER_LEN);
    let (Some(first), Some(behind)) = (first, behind) else {
        return Err(PatchError::OutOfReach.into());
    };
    let enter = Cave::with(library, &[first, &jump(library.at(behind)?)].concat())?;
    let own = Own {
        // SAFETY: the function's checked first bytes keep these three and take no more.
        start: unsafe { std::mem::transmute::<usize, Start>(game.at(places.start.function)?) },
        // SAFETY: as above.
        run: unsafe { std::mem::transmute::<usize, Run>(game.at(places.run.function)?) },
        // SAFETY: the job's own call passes this one thing.
        fresh_list: unsafe {
            std::mem::transmute::<usize, FreshList>(game.at(places.fresh_list.function)?)
        },
        // SAFETY: its one call passes these three.
        nameplates: unsafe {
            std::mem::transmute::<usize, Nameplates>(game.at(places.nameplates.function)?)
        },
        // SAFETY: the function's checked first bytes take these three and read no more.
        say: unsafe { std::mem::transmute::<usize, Say>(game.at(places.say.function)?) },
        says: game.at(places.say.at)?,
        goes_on: super::goes_on_behind_pages,
        merge: game.at(places.merge.at)?,
        wait,
        // SAFETY: the game's own waiting calls it with the group and reads a byte of its answer.
        run_one: unsafe { std::mem::transmute::<usize, RunOne>(game.at(places.run_one.0)?) },
        // SAFETY: the cave has the function's checked first instruction and goes on behind it.
        enter: unsafe { std::mem::transmute::<usize, Enter>(enter.address()) },
        // SAFETY: V8 exports it by a name that has these types in it.
        interrupt: unsafe { std::mem::transmute::<*mut c_void, Interrupt>(interrupt) },
    };
    if OWN.set(own).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }

    let (start, run, nameplates): (Start, Run, Nameplates) = (on_start, on_run, on_nameplates);
    let (say, enter, handler): (Say, Enter, Handler) = (on_say, on_enter, on_handler);
    // what lets a job go on comes first, and the running of the job last, since none stands before that
    let ours = Cave::to(library, enter as usize)?;
    jump_instead(library, *enter_at, first, ours.address())?;
    let takes_object = [&[0x49, 0x8B, 0xCD][..], &jump(handler as usize)].concat();
    let ours = Cave::with(library, &takes_object)?;
    places.handler.call_instead(library, ours.address())?;
    places.nameplates.go_to_ours(game, nameplates as usize)?;
    places.say.go_to_ours(game, say as usize)?;
    places.start.go_to_ours(game, start as usize)?;
    places.run.go_to_ours(game, run as usize)?;
    // mov rcx,rdi as it was, and mov r9,rsi, so that the mod has what says it too
    let change: Change = on_change;
    let takes_both = [
        &[0x48, 0x8B, 0xCF, 0x4C, 0x8B, 0xCE][..],
        &jump(change as usize),
    ]
    .concat();
    let ours = Cave::with(game, &takes_both)?;
    places.change.call_instead(game, ours.address())?;
    Ok(())
}

/// How a frame's waiting for its pages ended.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Waited {
    /// It has not begun, since the game is to wait in its own way.
    NotHere,
    /// The pages are done, or the frame goes on without them.
    Over,
    /// The pages are done, and one was built beside some frames.
    Built(Beside),
}

/// A frame waits for its pages, for `budget` before their script is to stop.
/// `may_stand` says whether the world goes on behind the pages and is asked
/// once at most, where the job takes long.
///
/// # Safety
///
/// The first two are what the game passes to its own waiting at the end of the
/// pages' turn, on the frame's own thread.
pub(super) unsafe fn wait(
    jobs: usize,
    open: usize,
    budget: Duration,
    may_stand: impl FnOnce() -> bool,
) -> Waited {
    let menus = open.checked_sub(MENUS_OPEN);
    let turn = menus.and_then(|menus| menus.checked_add(MENUS_TURN));
    let (Some(own), Some(menus), Some(turn)) = (OWN.get(), menus, turn) else {
        return Waited::NotHere;
    };
    // SAFETY: the menus' object the count lies in, which lives as long as the game.
    let had_turn = unsafe { ptr::with_exposed_provenance::<u8>(turn).read() };
    if had_turn == 0 || FRAME.load(Ordering::Relaxed) != this_thread() {
        return Waited::NotHere;
    }
    // SAFETY: the count the caller waits for, which lives as long as the object.
    let left = unsafe { &*ptr::with_exposed_provenance::<AtomicI32>(open) };
    let mut may_stand = Some(may_stand);
    let mut stands = false;
    let start = Instant::now();
    let end = HALT.wait(
        budget,
        || left.load(Ordering::Acquire) <= 0,
        || {
            let is_reached = is_reached();
            if is_reached && let Some(may_stand) = may_stand.take() {
                stands = may_stand();
            }
            is_reached && stands
        },
        || interrupt(own),
        // SAFETY: the game's own function with its group, as its own waiting calls it.
        || unsafe { (own.run_one)(jobs) },
    );
    let waited = start.elapsed();
    let mut beside = BESIDE.lock().unwrap_or_else(PoisonError::into_inner);
    match end {
        End::Done => {
            UNDER_WAY.store(false, Ordering::Relaxed);
            beside.take().map_or(Waited::Over, |mut page| {
                page.waited(waited);
                Waited::Built(page)
            })
        }
        End::Stands => {
            JOBS.store(jobs, Ordering::Relaxed);
            OPEN.store(open, Ordering::Relaxed);
            UNDER_WAY.store(true, Ordering::Relaxed);
            beside
                .get_or_insert_with(|| Beside::new(Instant::now()))
                .frame(waited);
            drop(beside);
            // SAFETY: the game's own function with its own object. The job makes the same call once it paints, and it stands in a script before that.
            unsafe { (own.fresh_list)(menus) };
            // the list is none of the engine's, so the thread asks nothing of it until here
            BETWEEN.store(true, Ordering::Release);
            Waited::Over
        }
    }
}

/// How many scripts went on by themselves.
pub(super) fn left() -> u32 {
    LEFT.load(Ordering::Relaxed)
}

/// The start of the pages' turn. Where the job of an earlier frame stands it
/// goes on, and where one was done since the last turn its picture is still to
/// be drawn. Either way this turn has no job of its own.
unsafe extern "system-unwind" fn on_start(menus: usize, time: f32, more: usize) -> usize {
    let Some(own) = OWN.get() else { return 0 };
    FRAME.store(this_thread(), Ordering::Relaxed);
    if UNDER_WAY.load(Ordering::Relaxed) {
        BETWEEN.store(false, Ordering::Release);
        HALT.go_on();
        return 0;
    }
    if PAINTED.swap(false, Ordering::Relaxed) {
        return 0;
    }
    // what was kept is said by the job of this turn, whose scripts can stop
    let is_any = said::is_any();
    if HANDED.swap(is_any, Ordering::AcqRel) && is_any {
        HANDED.store(false, Ordering::Release);
        // SAFETY: no job is under way, the turn before had none either, and this is the thread the game says it on.
        unsafe { said::say_all(own.say) };
    }
    // SAFETY: the game's own function with what it passed.
    unsafe { (own.start)(menus, time, more) }
}

/// The job runs the pages' scripts and their layout.
unsafe extern "system-unwind" fn on_run(menus: usize, time: f32, views: usize) -> usize {
    /// Takes the mark away also where the game's own function throws.
    struct Running;
    impl Drop for Running {
        fn drop(&mut self) {
            JOB.store(0, Ordering::Release);
        }
    }
    let Some(own) = OWN.get() else { return 0 };
    let running = guard(None, || {
        ISOLATE.store(isolate_of(views).unwrap_or(0), Ordering::Relaxed);
        IN_GAME.store(0, Ordering::Relaxed);
        MISSED.store(false, Ordering::Relaxed);
        JOB.store(this_thread(), Ordering::Release);
        Some(Running)
    });
    if HANDED.swap(false, Ordering::AcqRel) {
        // SAFETY: this job is the only one at the pages, and the engine's functions may be called on any thread as long as it is one at a time.
        unsafe { said::say_all(own.say) };
    }
    // SAFETY: the game's own function with what it passed.
    let answer = unsafe { (own.run)(menus, time, views) };
    drop(running);
    answer
}

/// The names over the other cars. They stay as they are for a frame in which a
/// job stands.
unsafe extern "system-unwind" fn on_nameplates(names: usize, time: f32, more: usize) -> usize {
    let Some(own) = OWN.get() else { return 0 };
    if stands_for_this_thread() {
        return 0;
    }
    // SAFETY: the game's own function with what it passed.
    unsafe { (own.nameplates)(names, time, more) }
}

/// The game tells its pages that another is to come, which has a script build
/// all of it right there, for 15 to 25 ms as the player pauses. Where the
/// world goes on behind the pages it is kept, so the job of the next turn says
/// it, and that script stops as any other does.
unsafe extern "system-unwind" fn on_change(
    to: usize,
    message: usize,
    place: usize,
    says: Say,
) -> usize {
    let is_kept = OWN.get().is_some_and(|own| {
        let is_known = says as usize == own.says && this_thread() == FRAME.load(Ordering::Relaxed);
        is_known
            && guard(false, own.goes_on)
            // SAFETY: what the game passed, whose message and place live as long as this call.
            && unsafe { said::keep(own.merge, to, message, place) }
    });
    if is_kept {
        return 0;
    }
    // SAFETY: the game's own call with what it passed.
    unsafe { says(to, message, place) }
}

/// The game says something to its pages. While a job stands, and until all that
/// was kept is said, it is kept for later.
unsafe extern "system-unwind" fn on_say(to: usize, message: usize, place: usize) -> usize {
    let Some(own) = OWN.get() else { return 0 };
    let waits = this_thread() == FRAME.load(Ordering::Relaxed)
        && (BETWEEN.load(Ordering::Relaxed) || said::is_any());
    if waits {
        // SAFETY: what the game passed, whose message and place live as long as this call.
        if unsafe { said::keep(own.merge, to, message, place) } {
            return 0;
        }
        finish(own);
        // SAFETY: the job is done, and this is the thread the game says it on.
        unsafe { said::say_all(own.say) };
    }
    // SAFETY: the game's own function with what it passed.
    unsafe { (own.say)(to, message, place) }
}

/// The game or the mod calls one of the engine's functions. The frame's own
/// thread does so only once the job that stands is done.
unsafe extern "system-unwind" fn on_enter() -> usize {
    let Some(own) = OWN.get() else { return 0 };
    if stands_for_this_thread() {
        finish(own);
    }
    // SAFETY: the engine's own function, which takes nothing.
    unsafe { (own.enter)() }
}

/// A page's script calls a function of the game's, which may have the game's
/// own data in its hands. A script it runs does not stop then, but the one
/// that called it right after.
unsafe extern "system-unwind" fn on_handler(handler: usize, passed: usize) -> usize {
    struct InGame;
    impl Drop for InGame {
        fn drop(&mut self) {
            if IN_GAME.fetch_sub(1, Ordering::Relaxed) == 1
                && MISSED.swap(false, Ordering::Relaxed)
                && let Some(own) = OWN.get()
            {
                interrupt(own);
            }
        }
    }
    let _in_game = (this_thread() == JOB.load(Ordering::Relaxed)).then(|| {
        IN_GAME.fetch_add(1, Ordering::Relaxed);
        InGame
    });
    // SAFETY: an object of the game's, which starts with its function table.
    let table = unsafe { ptr::with_exposed_provenance::<usize>(handler).read() };
    let place = ptr::with_exposed_provenance::<Handler>(table.wrapping_add(8));
    // SAFETY: the place in that table the engine's own instruction called.
    let function = unsafe { place.read() };
    // SAFETY: the object's own function with what the engine passed.
    unsafe { function(handler, passed) }
}

/// A script comes by between two of its steps.
unsafe extern "C" fn on_step(_isolate: usize, _with: *mut c_void) {
    // one that was asked too late comes by in another job or on another thread
    if this_thread() != JOB.load(Ordering::Relaxed) {
        return;
    }
    if IN_GAME.load(Ordering::Relaxed) > 0 {
        MISSED.store(true, Ordering::Relaxed);
        return;
    }
    if guard(Step::Ran, || HALT.step(LONGEST)) == Step::Left {
        LEFT.fetch_add(1, Ordering::Relaxed);
    }
}

/// Has the job that stands run to its end, as the game's frames wait for it.
fn finish(own: &Own) {
    let start = Instant::now();
    if !BETWEEN.swap(false, Ordering::AcqRel) {
        return;
    }
    HALT.go_on();
    let (jobs, open) = (JOBS.load(Ordering::Relaxed), OPEN.load(Ordering::Relaxed));
    // SAFETY: the game's own waiting with what it was called with at the end of the last turn, on the same thread.
    unsafe { (own.wait)(jobs, open) };
    UNDER_WAY.store(false, Ordering::Relaxed);
    PAINTED.store(true, Ordering::Relaxed);
    let mut beside = BESIDE.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(page) = beside.as_mut() {
        page.wanted(start.elapsed());
    }
}

/// Whether a job stands that this thread may not run beside.
fn stands_for_this_thread() -> bool {
    BETWEEN.load(Ordering::Relaxed) && this_thread() == FRAME.load(Ordering::Relaxed)
}

/// Whether the job is where a script of it can be reached, on a thread other
/// than this one.
fn is_reached() -> bool {
    let job = JOB.load(Ordering::Acquire);
    job != 0 && job != this_thread() && ISOLATE.load(Ordering::Relaxed) != 0
}

fn interrupt(own: &Own) {
    // SAFETY: V8's own function, which any thread may call. The isolate lives as long as the engine's views, and those as long as a job of theirs.
    unsafe {
        (own.interrupt)(ISOLATE.load(Ordering::Relaxed), on_step, ptr::null_mut());
    };
}

/// What the scripts of these views run in, all the same, by the first that has
/// any.
fn isolate_of(views: usize) -> Option<usize> {
    /// The menus have three, and the displays of a car a few more.
    const MOST: usize = 256;
    let pointer = |at: usize| read_pointer(at).filter(|&found| found != 0);
    let first = pointer(views)?;
    let end = pointer(views.checked_add(size_of::<usize>())?)?;
    (first..end)
        .step_by(size_of::<usize>())
        .take(MOST)
        .find_map(|at| {
            let view = pointer(pointer(at)?.checked_add(VIEW_OF_ENGINE)?)?;
            let scripts = pointer(view.checked_add(VIEW_SCRIPTS)?)?;
            pointer(scripts.checked_add(SCRIPTS_ISOLATE)?)
        })
}

fn this_thread() -> u32 {
    // SAFETY: it takes nothing and answers a number.
    unsafe { GetCurrentThreadId() }
}

#[cfg(test)]
mod tests;
