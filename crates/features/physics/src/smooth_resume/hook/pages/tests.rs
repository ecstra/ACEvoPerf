//! A model of the game around its pages, with a frame's thread, a helper that
//! runs their job and an engine for their scripts. What the model checks holds
//! in every frame, whatever happens in it.

mod against_v8;

use std::hint;
use std::sync::MutexGuard;
use std::sync::atomic::AtomicU64;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use super::*;
use crate::smooth_resume::places::pages::{
    MESSAGE_COPY, MESSAGE_DELETE, MESSAGE_MERGE, MESSAGE_NEW,
};

const ISOLATE_OF_VIEWS: usize = 0x5150;
const STEP: Duration = Duration::from_micros(25);

/// The game's state and what was seen of it, all for one test at a time.
struct Model {
    /// The menus' object, as far as the mod reads it.
    menus: [AtomicU64; 0x100 / 8],
    /// How many steps the script of the next job has, and every which of them
    /// calls a function of the game's.
    steps: AtomicU32,
    calls_game_every: AtomicU32,
    /// The steps taken in all.
    taken: AtomicU32,
    /// What the engine has been asked to come by, and with it whom.
    asked: AtomicUsize,
    /// Whether the frame's thread is at work where no page may run.
    alone: AtomicBool,
    /// Whether a script is inside a function of the game's.
    in_game: AtomicBool,
    /// Fresh lists since the last frame's end.
    lists: AtomicU32,
    /// The names drawn, and the calls of the engine that came through.
    names: AtomicU32,
    entered: AtomicU32,
    waits: AtomicU32,
    /// How often the engine was asked to come by.
    interrupts: AtomicU32,
    said: Mutex<Vec<u64>>,
    /// Whether what hears a message takes it.
    takes: AtomicBool,
    /// What the function a script calls says, where it is no nought.
    script_says: AtomicU64,
    /// The messages that live.
    messages: AtomicI32,
    /// Whether the world goes on behind the pages, and whether a turn has no
    /// job.
    goes_on: AtomicBool,
    is_idle: AtomicBool,
    /// A job that waits for somebody to run it.
    waiting: AtomicBool,
    helper: Mutex<Option<Sender<()>>>,
}

/// A message from here on has a script of as many steps build another page.
const CHANGES: u64 = 1_000_000;
const STEPS_OF_CHANGE: u32 = 600;

static GAME: Model = Model {
    menus: [const { AtomicU64::new(0) }; 0x100 / 8],
    steps: AtomicU32::new(0),
    calls_game_every: AtomicU32::new(0),
    taken: AtomicU32::new(0),
    asked: AtomicUsize::new(0),
    alone: AtomicBool::new(false),
    in_game: AtomicBool::new(false),
    lists: AtomicU32::new(0),
    names: AtomicU32::new(0),
    entered: AtomicU32::new(0),
    waits: AtomicU32::new(0),
    interrupts: AtomicU32::new(0),
    said: Mutex::new(Vec::new()),
    takes: AtomicBool::new(false),
    script_says: AtomicU64::new(0),
    messages: AtomicI32::new(0),
    goes_on: AtomicBool::new(true),
    is_idle: AtomicBool::new(false),
    waiting: AtomicBool::new(false),
    helper: Mutex::new(None),
};

fn address<T>(of: &T) -> usize {
    ptr::from_ref(of).expose_provenance()
}

fn menus() -> usize {
    address(&GAME.menus)
}

fn open() -> &'static AtomicI32 {
    // SAFETY: half a word of the object above.
    unsafe { &*ptr::with_exposed_provenance::<AtomicI32>(menus() + MENUS_OPEN) }
}

fn spin(time: Duration) {
    let start = Instant::now();
    while start.elapsed() < time {
        hint::spin_loop();
    }
}

/// The views of a turn, laid out as the game's and the engine's.
struct Views {
    /// Each lies in the next, and in `list` one without an engine's view comes
    /// first.
    scripts: Vec<usize>,
    engine: Vec<usize>,
    view: Vec<usize>,
    empty: Vec<usize>,
    list: Vec<usize>,
    span: Vec<usize>,
}

impl Views {
    fn new() -> Views {
        let at = |words: &Vec<usize>| words.as_ptr().expose_provenance();
        let scripts = vec![0, ISOLATE_OF_VIEWS];
        let mut engine = vec![0; VIEW_SCRIPTS / 8 + 1];
        engine[VIEW_SCRIPTS / 8] = at(&scripts);
        let empty = vec![0; VIEW_OF_ENGINE / 8 + 1];
        let mut view = empty.clone();
        view[VIEW_OF_ENGINE / 8] = at(&engine);
        let list = vec![at(&empty), at(&view)];
        let span = vec![at(&list), at(&list) + size_of_val(list.as_slice())];
        Views {
            scripts,
            engine,
            view,
            empty,
            list,
            span,
        }
    }

    fn at(&self) -> usize {
        self.span.as_ptr().expose_provenance()
    }
}

/// The one job of a turn, as the game runs it.
fn job() {
    let views = Views::new();
    // what it reads out of the game before the scripts cannot stop
    spin(STEP);
    // SAFETY: the stand in for the game's function, and views laid out as the game's.
    unsafe { on_run(menus(), 1.0, views.at()) };
    // SAFETY: the stand in, which only counts.
    unsafe { fresh_list(menus()) };
    open().fetch_sub(1, Ordering::Release);
}

unsafe extern "system-unwind" fn start(menus: usize, _: f32, _: usize) -> usize {
    assert_eq!(open().load(Ordering::Acquire), 0, "two jobs at once");
    if GAME.is_idle.load(Ordering::Relaxed) {
        return 0;
    }
    let turn = ptr::with_exposed_provenance_mut::<u8>(menus + MENUS_TURN);
    // SAFETY: a byte of the model's own object.
    unsafe { turn.write(1) };
    open().fetch_add(1, Ordering::Release);
    match &*GAME.helper.lock().unwrap() {
        Some(helper) => helper.send(()).unwrap(),
        None => GAME.waiting.store(true, Ordering::Release),
    }
    0
}

unsafe extern "system-unwind" fn run(_: usize, _: f32, _: usize) -> usize {
    if against_v8::runs_a_script() {
        return 0;
    }
    let every = GAME.calls_game_every.load(Ordering::Relaxed);
    let object = [address(&TABLE_OF_HANDLER)];
    for step in 0..GAME.steps.load(Ordering::Relaxed) {
        take_step();
        if every != 0 && step % every == 0 {
            // SAFETY: an object with a table of functions, as the game's.
            unsafe { on_handler(address(&object), 7) };
        }
    }
    0
}

/// One step of a script. The engine comes by first where it was asked to.
fn take_step() {
    let comes_by = GAME.asked.swap(0, Ordering::AcqRel);
    if comes_by != 0 {
        // SAFETY: what `interrupt` was given.
        let comes_by = unsafe { std::mem::transmute::<usize, ComesBy>(comes_by) };
        // SAFETY: as the engine calls it.
        unsafe { comes_by(ISOLATE_OF_VIEWS, ptr::null_mut()) };
    }
    // the frame's thread may be about to wait for the job, which it says first
    let is_beside = || GAME.alone.load(Ordering::SeqCst) && BETWEEN.load(Ordering::SeqCst);
    assert!(!is_beside(), "beside the frame");
    spin(STEP);
    GAME.taken.fetch_add(1, Ordering::Relaxed);
    assert!(!is_beside(), "beside the frame");
}

/// A function of the game's that has a script of its own run.
unsafe extern "system-unwind" fn game_function(_: usize, passed: usize) -> usize {
    assert_eq!(passed, 7);
    GAME.in_game.store(true, Ordering::SeqCst);
    for _ in 0..4 {
        take_step();
    }
    let number = GAME.script_says.swap(0, Ordering::Relaxed);
    if number != 0 {
        game_says(number);
        assert_eq!(GAME.said.lock().unwrap().last(), Some(&number));
    }
    GAME.in_game.store(false, Ordering::SeqCst);
    passed
}

static TABLE_OF_HANDLER: [Handler; 2] = [game_function; 2];

unsafe extern "C" fn interrupt_engine(isolate: usize, comes_by: ComesBy, with: *mut c_void) {
    if let Some(engine) = against_v8::interrupt() {
        // SAFETY: the engine's own function with an isolate of its own.
        return unsafe { engine(against_v8::isolate(), comes_by, with) };
    }
    assert_eq!(isolate, ISOLATE_OF_VIEWS);
    GAME.interrupts.fetch_add(1, Ordering::Relaxed);
    GAME.asked.store(comes_by as usize, Ordering::Release);
}

unsafe extern "system-unwind" fn fresh_list(of: usize) -> usize {
    assert_eq!(of, menus());
    GAME.lists.fetch_add(1, Ordering::SeqCst);
    0
}

unsafe extern "system-unwind" fn nameplates(names: usize, time: f32, more: usize) -> usize {
    assert_eq!((names, time, more), (11, 0.5, 12));
    assert_eq!(open().load(Ordering::Acquire), 0, "beside a job");
    GAME.names.fetch_add(1, Ordering::Relaxed);
    0
}

unsafe extern "system-unwind" fn enter() -> usize {
    GAME.entered.fetch_add(1, Ordering::Relaxed);
    3
}

/// When the test that runs began. None takes longer than this, so one whose
/// job is gone ends too.
static BEGAN: Mutex<Option<Instant>> = Mutex::new(None);
const LONGEST_TEST: Duration = Duration::from_secs(15);

fn is_in_time() {
    let began = BEGAN.lock().unwrap_or_else(PoisonError::into_inner);
    assert!(began.is_none_or(|began| began.elapsed() < LONGEST_TEST));
}

unsafe extern "system-unwind" fn run_one(jobs: usize) -> bool {
    assert_eq!(jobs, 77);
    is_in_time();
    let is_there = GAME.waiting.swap(false, Ordering::AcqRel);
    if is_there {
        job();
    }
    is_there
}

/// The game's own waiting, as `finish` calls it.
unsafe extern "system-unwind" fn wait_as_the_game(jobs: usize, count: usize) -> usize {
    assert_eq!((jobs, count), (77, address(open())));
    GAME.waits.fetch_add(1, Ordering::Relaxed);
    let was_alone = GAME.alone.swap(false, Ordering::SeqCst);
    // the job may be on its way already, which is right while this thread waits
    while open().load(Ordering::Acquire) > 0 {
        is_in_time();
        hint::spin_loop();
    }
    GAME.alone.store(was_alone, Ordering::SeqCst);
    0
}

/// A message of the game's, a table and a number.
#[repr(C)]
struct Message {
    table: usize,
    number: u64,
}

static TABLE_OF_MESSAGE: [AtomicUsize; MESSAGE_COPY / 8 + 1] =
    [const { AtomicUsize::new(0) }; MESSAGE_COPY / 8 + 1];

/// What every message has in its table.
const MERGE: usize = 0x4D45;

impl Message {
    fn boxed(number: u64) -> usize {
        GAME.messages.fetch_add(1, Ordering::Relaxed);
        let table = address(&TABLE_OF_MESSAGE);
        Box::into_raw(Box::new(Message { table, number })).expose_provenance()
    }
}

/// # Safety
/// It is a message made above that lives.
unsafe fn message<'a>(at: usize) -> &'a mut Message {
    // SAFETY: by the caller.
    unsafe { &mut *ptr::with_exposed_provenance_mut::<Message>(at) }
}

unsafe extern "system-unwind" fn new_message(_: usize) -> usize {
    Message::boxed(0)
}

unsafe extern "system-unwind" fn copy_message(to: usize, from: usize) -> usize {
    // SAFETY: a message of the model's.
    let number = unsafe { message(from) }.number;
    // SAFETY: another one.
    unsafe { message(to) }.number = number;
    0
}

unsafe extern "system-unwind" fn delete_message(at: usize, memory: u32) -> usize {
    assert_eq!(memory, 1);
    GAME.messages.fetch_sub(1, Ordering::Relaxed);
    // SAFETY: a message made by `boxed`, which nobody uses any more.
    drop(unsafe { Box::from_raw(ptr::with_exposed_provenance_mut::<Message>(at)) });
    0
}

unsafe extern "system-unwind" fn say(to: usize, pointer: usize, place: usize) -> usize {
    let is_done = open().load(Ordering::Acquire) == 0;
    let is_of_job = this_thread() == JOB.load(Ordering::Relaxed);
    assert!(is_done || is_of_job, "beside a job");
    assert_eq!(to, address(&SPEAKER));
    let pointer = ptr::with_exposed_provenance_mut::<usize>(pointer);
    // SAFETY: a pointer to a message's pointer.
    let at = unsafe { pointer.read() };
    // SAFETY: that message, which lives.
    let number = unsafe { message(at) }.number;
    if GAME.takes.load(Ordering::Relaxed) {
        // SAFETY: as above.
        unsafe { pointer.write(0) };
        // SAFETY: the message it takes, which nobody uses any more.
        unsafe { delete_message(at, 1) };
    }
    // SAFETY: where it is said, three words.
    let place = unsafe { ptr::with_exposed_provenance::<[usize; 3]>(place).read() };
    assert_eq!(place, [1, usize::try_from(number).unwrap(), 3]);
    if number >= CHANGES {
        for _ in 0..STEPS_OF_CHANGE {
            take_step();
        }
    }
    GAME.said.lock().unwrap().push(number);
    0
}

/// What says things, by its table alone.
static SPEAKER: [AtomicUsize; 1] = [AtomicUsize::new(0x5350)];

/// The game says something, with a message of its own.
fn game_says(number: u64) {
    let own = Message::boxed(number);
    let place = [1, usize::try_from(number).unwrap(), 3];
    // SAFETY: all three live past the call, laid out as the game's.
    unsafe { on_say(address(&SPEAKER), address(&own), address(&place)) };
    // SAFETY: the message made above, which the call does not keep.
    unsafe { delete_message(own, 1) };
}

/// The game says that another page is to come, by `says`. Answers how long
/// that took it.
fn game_changes_page(number: u64, says: Say) -> Duration {
    let own = Message::boxed(CHANGES + number);
    let place = [1, usize::try_from(CHANGES + number).unwrap(), 3];
    let start = Instant::now();
    // SAFETY: all three live past the call, laid out as the game's.
    unsafe { on_change(address(&SPEAKER), address(&own), address(&place), says) };
    let took = start.elapsed();
    // SAFETY: the message made above, which the call does not keep.
    unsafe { delete_message(own, 1) };
    took
}

static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

/// The model at rest, with a helper or without one, for one test alone. A test
/// that failed leaves a job behind, so those after it fail at once.
fn game(steps: u32, has_helper: bool) -> MutexGuard<'static, ()> {
    let alone = ONE_AT_A_TIME.lock().expect("a test before failed");
    assert!(!UNDER_WAY.load(Ordering::Relaxed), "a page is left");
    assert!(!said::is_any(), "a message is left");
    OWN.get_or_init(|| Own {
        start,
        run,
        fresh_list,
        nameplates,
        say,
        says: on_say as *const () as usize,
        goes_on: || GAME.goes_on.load(Ordering::Relaxed),
        merge: MERGE,
        wait: wait_as_the_game,
        run_one,
        enter,
        interrupt: interrupt_engine,
    });
    for (at, function) in [
        (MESSAGE_DELETE, delete_message as *const () as usize),
        (MESSAGE_NEW, new_message as *const () as usize),
        (MESSAGE_MERGE, MERGE),
        (MESSAGE_COPY, copy_message as *const () as usize),
    ] {
        TABLE_OF_MESSAGE[at / 8].store(function, Ordering::Relaxed);
    }
    GAME.steps.store(steps, Ordering::Relaxed);
    GAME.calls_game_every.store(0, Ordering::Relaxed);
    for count in [
        &GAME.taken,
        &GAME.lists,
        &GAME.names,
        &GAME.entered,
        &GAME.waits,
        &GAME.interrupts,
    ] {
        count.store(0, Ordering::Relaxed);
    }
    GAME.said.lock().unwrap().clear();
    *BEGAN.lock().unwrap() = Some(Instant::now());
    GAME.alone.store(false, Ordering::SeqCst);
    *GAME.helper.lock().unwrap() = has_helper.then(|| {
        let (send, receive): (Sender<()>, Receiver<()>) = mpsc::channel();
        thread::spawn(move || receive.iter().for_each(|()| job()));
        send
    });
    alone
}

/// One frame, with what the game does before the turn of its pages, and the
/// drawing that goes on beside them. Answers how long it waited for the pages
/// and what the mod says of them.
fn frame(may_stand: bool, before: impl FnOnce()) -> (Duration, Option<Beside>) {
    frame_within(BUDGET, may_stand, before)
}

/// One frame of a script so short that the mod waits for it, with far more
/// time than it takes, since the machine that runs the tests may be busy.
fn short_frame(before: impl FnOnce()) -> Option<Beside> {
    frame_within(LONGEST_TEST, true, before).1
}

fn frame_within(
    budget: Duration,
    may_stand: bool,
    before: impl FnOnce(),
) -> (Duration, Option<Beside>) {
    let is_under_way = UNDER_WAY.load(Ordering::Relaxed);
    GAME.alone.store(is_under_way, Ordering::SeqCst);
    before();
    GAME.alone.store(false, Ordering::SeqCst);
    // SAFETY: the stand in for the game's function.
    unsafe { on_start(menus(), 1.0, 0) };
    spin(Duration::from_micros(300));
    let start = Instant::now();
    // SAFETY: what the game passes to its waiting, on the thread of its frames.
    let how = unsafe { wait(77, address(open()), budget, || may_stand) };
    let waited = start.elapsed();
    let page = match how {
        Waited::NotHere => panic!("the mod waits for a turn of the pages"),
        Waited::Over => None,
        Waited::Built(page) => Some(page),
    };
    // the picture of the pages goes onto the screen with this frame's own list
    assert_eq!(GAME.lists.swap(0, Ordering::SeqCst), 1);
    let stands = UNDER_WAY.load(Ordering::Relaxed);
    assert_eq!(stands, open().load(Ordering::Acquire) > 0);
    assert_eq!(stands, BETWEEN.load(Ordering::SeqCst));
    // a script can be reached only while there is one
    assert_eq!(stands, JOB.load(Ordering::SeqCst) != 0);
    assert!(
        !(stands && GAME.in_game.load(Ordering::SeqCst)),
        "in the game"
    );
    (waited, page)
}

/// Frames until the page is built, at most so many. Answers with what the mod
/// says of it.
fn until_built(most: u32, mut before: impl FnMut(u32)) -> Option<Beside> {
    for number in 0..most {
        let (_, page) = frame(true, || before(number));
        if page.is_some() {
            return page;
        }
    }
    panic!("a page takes more than {most} frames");
}

#[test]
fn a_long_script_is_run_beside_the_frames() {
    let _alone = game(2_000, true);
    let mut frames = 0;
    until_built(2_000, |_| frames += 1).unwrap();
    assert!(frames > 5, "{frames} frames");
    assert_eq!(GAME.taken.load(Ordering::Relaxed), 2_000);
    assert_eq!(GAME.waits.load(Ordering::Relaxed), 0);
    // and the next turn has a job of its own again
    let (_, page) = frame(false, || {});
    assert_eq!(page, None);
    assert_eq!(GAME.taken.load(Ordering::Relaxed), 4_000);
}

#[test]
fn a_short_script_is_waited_for() {
    let _alone = game(4, true);
    for _ in 0..20 {
        assert_eq!(short_frame(|| {}), None);
    }
    assert_eq!(GAME.taken.load(Ordering::Relaxed), 80);
}

#[test]
fn a_world_that_can_stand_waits_for_its_pages() {
    let _alone = game(1_000, true);
    GAME.calls_game_every.store(10, Ordering::Relaxed);
    assert_eq!(frame(false, || {}).1, None);
    assert_eq!(GAME.taken.load(Ordering::Relaxed), 1_000 + 100 * 4);
    // and nobody asks its script for anything
    assert_eq!(GAME.interrupts.load(Ordering::Relaxed), 0);
}

/// The frame's thread is gone for longer than any frame takes, as where it
/// waits for something the script holds.
#[test]
fn a_page_that_is_left_standing_goes_on_by_itself() {
    let _alone = game(1_000, true);
    let before = left();
    let page = until_built(2_000, |number| {
        if number == 1 {
            // from here on the page may go on, which is what it is for
            GAME.alone.store(false, Ordering::SeqCst);
            while left() == before {
                is_in_time();
                thread::yield_now();
            }
        }
    });
    assert!(page.is_some());
    assert_eq!(left(), before + 1);
    assert_eq!(GAME.taken.load(Ordering::Relaxed), 1_000);
}

/// He leaves the server just as a page stands, and the next world waits.
#[test]
fn a_page_that_stands_as_the_world_changes_is_waited_for() {
    let _alone = game(2_000, true);
    assert_eq!(frame(true, || {}).1, None);
    assert!(UNDER_WAY.load(Ordering::Relaxed));
    assert!(frame(false, || {}).1.is_some());
    assert!(!UNDER_WAY.load(Ordering::Relaxed));
    assert_eq!(GAME.taken.load(Ordering::Relaxed), 2_000);
    // and the frame after it has a page of its own
    frame(false, || {});
    assert_eq!(GAME.taken.load(Ordering::Relaxed), 4_000);
}

/// A thread that is not the pages' and one that comes by late change nothing.
#[test]
fn a_step_nobody_waits_for_goes_on() {
    let _alone = game(4, true);
    let before = left();
    for job in [0, this_thread()] {
        JOB.store(job, Ordering::Relaxed);
        // SAFETY: as the engine calls it.
        unsafe { on_step(ISOLATE_OF_VIEWS, ptr::null_mut()) };
    }
    JOB.store(0, Ordering::Relaxed);
    assert_eq!(left(), before);
    assert!(!HALT.stands());
}

#[test]
fn a_job_the_frame_runs_itself_does_not_stand() {
    let _alone = game(1_000, false);
    assert_eq!(frame(true, || {}).1, None);
    assert_eq!(GAME.taken.load(Ordering::Relaxed), 1_000);
}

#[test]
fn a_script_does_not_stop_inside_the_game() {
    let _alone = game(1_500, true);
    GAME.calls_game_every.store(2, Ordering::Relaxed);
    let mut frames = 0;
    until_built(2_000, |_| frames += 1).unwrap();
    assert!(frames > 5, "{frames} frames");
    assert_eq!(GAME.taken.load(Ordering::Relaxed), 1_500 + 750 * 4);
}

#[test]
fn the_names_over_the_cars_wait_for_the_page() {
    let _alone = game(2_000, true);
    let names = || {
        // SAFETY: a stand in that takes any three.
        unsafe { on_nameplates(11, 0.5, 12) };
    };
    let mut frames = 0;
    until_built(2_000, |_| {
        frames += 1;
        names();
    });
    // the first of them comes before the page is begun
    assert!(frames > 5, "{frames} frames");
    assert_eq!(GAME.names.load(Ordering::Relaxed), 1);
    frame(false, names);
    assert_eq!(GAME.names.load(Ordering::Relaxed), 2);
}

#[test]
fn what_the_game_says_meanwhile_is_said_later_in_its_order() {
    let _alone = game(2_000, true);
    let mut last = 0;
    until_built(2_000, |number| {
        game_says(u64::from(2 * number));
        game_says(u64::from(2 * number + 1));
        last = 2 * u64::from(number) + 1;
        // the first frame's are said at once
        assert_eq!(*GAME.said.lock().unwrap(), [0, 1]);
    });
    assert!(last > 11);
    GAME.steps.store(1, Ordering::Relaxed);
    // one that comes before the others are said waits its turn too
    short_frame(|| game_says(last + 1));
    game_says(last + 2);
    let all: Vec<u64> = (0..=last + 2).collect();
    assert_eq!(*GAME.said.lock().unwrap(), all);
    assert_eq!(GAME.messages.load(Ordering::Relaxed), 0);
    assert_eq!(GAME.waits.load(Ordering::Relaxed), 0);
}

#[test]
fn another_page_comes_beside_the_frames_too() {
    let _alone = game(4, true);
    let whole = STEP * STEPS_OF_CHANGE;
    short_frame(|| {});
    let mut frames = 0;
    let page = until_built(2_000, |number| {
        if number == 0 {
            assert!(game_changes_page(1, on_say) < whole / 2);
            // what comes behind it waits for it
            game_says(7);
        }
        frames = number + 1;
        assert!(GAME.said.lock().unwrap().is_empty());
    });
    assert!(frames > 3, "{frames} frames");
    assert!(!page.unwrap().line(Instant::now()).ends_with("at once"));
    assert_eq!(*GAME.said.lock().unwrap(), [CHANGES + 1, 7]);
    assert_eq!(GAME.waits.load(Ordering::Relaxed), 0);
    assert_eq!(GAME.messages.load(Ordering::Relaxed), 0);
}

/// Another way than the game's own to say things.
unsafe extern "system-unwind" fn says_otherwise(_: usize, _: usize, _: usize) -> usize {
    GAME.said.lock().unwrap().push(5);
    0
}

#[test]
fn another_page_comes_at_once_where_the_world_stands() {
    let _alone = game(4, true);
    short_frame(|| {});
    GAME.goes_on.store(false, Ordering::Relaxed);
    short_frame(|| {
        GAME.alone.store(false, Ordering::SeqCst);
        game_changes_page(1, on_say);
        assert_eq!(*GAME.said.lock().unwrap(), [CHANGES + 1]);
    });
    GAME.goes_on.store(true, Ordering::Relaxed);
    // and so it does where something the mod does not know says it
    short_frame(|| {
        game_changes_page(2, says_otherwise);
        assert_eq!(*GAME.said.lock().unwrap(), [CHANGES + 1, 5]);
    });
    assert!(!said::is_any());
}

#[test]
fn what_was_kept_is_said_though_no_job_comes_for_it() {
    let _alone = game(2_000, true);
    // waited for to its end, since a page that stands keeps what is said
    frame(false, || {});
    GAME.is_idle.store(true, Ordering::Relaxed);
    game_changes_page(1, on_say);
    let turn = || {
        // SAFETY: the stand in for the game's function.
        unsafe { on_start(menus(), 1.0, 0) };
        GAME.said.lock().unwrap().clone()
    };
    // the first turn leaves it to its job, which there is none of
    assert_eq!(turn(), []);
    assert_eq!(turn(), [CHANGES + 1]);
    assert_eq!(turn(), [CHANGES + 1]);
    GAME.is_idle.store(false, Ordering::Relaxed);
    // and the next one goes the usual way again
    frame(true, || {
        game_changes_page(2, on_say);
        assert_eq!(GAME.said.lock().unwrap().len(), 1);
    });
    until_built(2_000, |_| {});
    let said = GAME.said.lock().unwrap().clone();
    assert_eq!(said, [CHANGES + 1, CHANGES + 2]);
    assert_eq!(GAME.messages.load(Ordering::Relaxed), 0);
}

/// A page's own thread may say things while its script is in the game, and
/// those never wait.
#[test]
fn what_a_script_has_the_game_say_is_said_at_once() {
    let _alone = game(2_000, true);
    GAME.calls_game_every.store(5, Ordering::Relaxed);
    until_built(2_000, |number| {
        game_says(1_000 + u64::from(number));
        GAME.script_says
            .store(1 + u64::from(number), Ordering::Relaxed);
    });
    let said = GAME.said.lock().unwrap().clone();
    assert!(said.len() > 5, "{said:?}");
    // the game's own first one came before the page
    assert_eq!(said[0], 1_000);
    assert!(said[1..].iter().all(|number| *number < 1_000), "{said:?}");
    // the rest is said before the next page
    GAME.steps.store(1, Ordering::Relaxed);
    short_frame(|| {});
    assert_eq!(GAME.messages.load(Ordering::Relaxed), 0);
}

#[test]
fn a_message_may_be_taken_and_one_to_nobody_is_dropped() {
    let _alone = game(2_000, true);
    GAME.takes.store(true, Ordering::Relaxed);
    assert_eq!(frame(true, || {}).1, None);
    let table = SPEAKER[0].load(Ordering::Relaxed);
    let page = until_built(2_000, |number| {
        if number == 0 {
            game_says(7);
        }
    });
    assert!(page.is_some());
    frame(true, || {});
    assert_eq!(*GAME.said.lock().unwrap(), [7]);
    // the next one's object is gone before it is said
    assert!(UNDER_WAY.load(Ordering::Relaxed));
    assert_eq!(frame(true, || game_says(8)).1, None);
    SPEAKER[0].store(table + 8, Ordering::Relaxed);
    until_built(2_000, |_| {});
    GAME.steps.store(1, Ordering::Relaxed);
    short_frame(|| {});
    SPEAKER[0].store(table, Ordering::Relaxed);
    GAME.takes.store(false, Ordering::Relaxed);
    assert_eq!(*GAME.said.lock().unwrap(), [7]);
    assert_eq!(GAME.messages.load(Ordering::Relaxed), 0);
}

#[test]
fn more_than_anybody_says_has_the_page_built_first() {
    let _alone = game(2_000, true);
    assert_eq!(frame(true, || {}).1, None);
    let most = u64::try_from(said::MOST).unwrap();
    frame(true, || {
        for number in 0..most {
            game_says(number);
        }
        assert_eq!(GAME.waits.load(Ordering::Relaxed), 0);
        game_says(most);
        assert_eq!(GAME.waits.load(Ordering::Relaxed), 1);
    });
    let all: Vec<u64> = (0..=most).collect();
    assert_eq!(*GAME.said.lock().unwrap(), all);
}

#[test]
fn a_script_is_reached_on_another_thread_and_with_its_isolate() {
    let _alone = game(4, true);
    let own = this_thread();
    for (job, isolate, reached) in [
        (own + 1, ISOLATE_OF_VIEWS, true),
        (own, ISOLATE_OF_VIEWS, false),
        (0, ISOLATE_OF_VIEWS, false),
        (own + 1, 0, false),
    ] {
        JOB.store(job, Ordering::Relaxed);
        ISOLATE.store(isolate, Ordering::Relaxed);
        assert_eq!(is_reached(), reached, "{job} {isolate}");
    }
    JOB.store(0, Ordering::Relaxed);
}

#[test]
fn something_nobody_can_copy_has_the_page_built_first() {
    let _alone = game(2_000, true);
    let page = until_built(2_000, |number| {
        if number == 3 {
            game_says(5);
            TABLE_OF_MESSAGE[MESSAGE_MERGE / 8].store(1, Ordering::Relaxed);
            game_says(6);
            assert_eq!(*GAME.said.lock().unwrap(), [5, 6]);
        }
    });
    assert!(page.unwrap().line(Instant::now()).ends_with("at once"));
    assert_eq!(GAME.waits.load(Ordering::Relaxed), 1);
    assert_eq!(GAME.messages.load(Ordering::Relaxed), 0);
}

#[test]
fn the_engine_is_asked_only_once_the_page_is_built() {
    let _alone = game(2_000, true);
    // SAFETY: a stand in that takes nothing.
    let enters = || assert_eq!(unsafe { on_enter() }, 3);
    let page = until_built(2_000, |number| {
        // another thread, as those that load pictures, waits for nothing
        thread::scope(|scope| {
            scope.spawn(enters);
        });
        if number == 3 {
            assert!(open().load(Ordering::Acquire) > 0);
            enters();
            assert_eq!(open().load(Ordering::Acquire), 0);
            enters();
            // names are drawn again then
            // SAFETY: a stand in that takes any three.
            unsafe { on_nameplates(11, 0.5, 12) };
        }
    });
    assert!(page.unwrap().line(Instant::now()).ends_with("at once"));
    assert_eq!(GAME.waits.load(Ordering::Relaxed), 1);
    assert_eq!(GAME.names.load(Ordering::Relaxed), 1);
    assert_eq!(GAME.taken.load(Ordering::Relaxed), 2_000);
}

/// Four hundred frames with pages short and long and everything the game may
/// do in between, by numbers that look random and are the same in each run.
#[test]
fn whatever_happens_every_page_is_built_and_every_word_said() {
    let _alone = game(0, true);
    GAME.calls_game_every.store(7, Ordering::Relaxed);
    let mut random = 0x2545_F491_4F6C_DD1D_u64;
    let mut below = |most: u64| {
        random ^= random << 13;
        random ^= random >> 7;
        random ^= random << 17;
        (random >> 33) % most
    };
    let (mut said, mut stood) = (0, 0);
    for _ in 0..400 {
        let steps = if below(8) == 0 { 600 } else { below(20) };
        if !UNDER_WAY.load(Ordering::Relaxed) {
            GAME.steps
                .store(u32::try_from(steps).unwrap(), Ordering::Relaxed);
        }
        let words = below(3);
        let (names, enters) = (below(2) == 0, below(12) == 0);
        frame(below(10) != 0, || {
            if names {
                // SAFETY: a stand in that takes any three.
                unsafe { on_nameplates(11, 0.5, 12) };
            }
            for _ in 0..words {
                game_says(said);
                said += 1;
            }
            if enters {
                // SAFETY: a stand in that takes nothing.
                unsafe { on_enter() };
            }
        });
        stood += u32::from(UNDER_WAY.load(Ordering::Relaxed));
    }
    GAME.steps.store(0, Ordering::Relaxed);
    while UNDER_WAY.load(Ordering::Relaxed) {
        frame(true, || {});
    }
    short_frame(|| {});
    short_frame(|| {});
    assert!(stood > 20, "{stood} frames went on without their page");
    assert_eq!(*GAME.said.lock().unwrap(), (0..said).collect::<Vec<_>>());
    assert_eq!(GAME.messages.load(Ordering::Relaxed), 0);
}

#[test]
fn a_frame_without_a_turn_waits_as_the_game_does() {
    let _alone = game(4, true);
    short_frame(|| {});
    let turn = ptr::with_exposed_provenance_mut::<u8>(menus() + MENUS_TURN);
    // SAFETY: a byte of the model's own object.
    unsafe { turn.write(0) };
    // SAFETY: what the game passes to its waiting.
    let how = unsafe { wait(77, address(open()), BUDGET, || true) };
    assert_eq!(how, Waited::NotHere);
    // SAFETY: as above.
    unsafe { turn.write(1) };
    thread::scope(|scope| {
        scope.spawn(|| {
            // SAFETY: as above, and one that is not on the frame's thread.
            let how = unsafe { wait(77, address(open()), BUDGET, || true) };
            assert_eq!(how, Waited::NotHere);
        });
    });
}

#[test]
fn the_isolate_is_that_of_the_first_view_that_has_one() {
    let mut views = Views::new();
    assert_eq!(views.scripts[1], ISOLATE_OF_VIEWS);
    assert_eq!(isolate_of(views.at()), Some(ISOLATE_OF_VIEWS));
    // the view with one goes, and then its place too
    let [list, all] = [&views.list, &views.empty].map(Vec::len);
    assert_eq!((list, all), (2, views.view.len()));
    views.engine[VIEW_SCRIPTS / 8] = 0;
    assert_eq!(isolate_of(views.at()), None);
    views.span[1] = views.span[0];
    assert_eq!(isolate_of(views.at()), None);
    assert_eq!(isolate_of(8), None);
}
