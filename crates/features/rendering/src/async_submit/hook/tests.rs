//! Plays the game around the line, with a queue, a fence and a swap chain of
//! the test's own that only write down what they are asked.

use std::sync::Condvar;
use std::sync::atomic::AtomicU32;
use std::thread::{self, ThreadId};
use std::time::{Duration, Instant};

use engine::sys::dxgi::DxgiSwapChainDesc1;

use super::*;

/// How long a test waits for something that comes at once.
const LONG: Duration = Duration::from_secs(10);

/// The pictures of the chain, and a failure it may answer with.
const PICTURES_OF_IT: u32 = 3;
const DEVICE_REMOVED: HResult = -2_005_270_523;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Did {
    Lists(u32),
    Signal(u64),
    Wait(u64),
    Picture(u32, u32),
    Number,
    Mark(u32, usize),
    Evaluate,
    Map,
    Release,
    Headset,
}

static DID: Mutex<Vec<(Did, ThreadId)>> = Mutex::new(Vec::new());

/// While it is shut no picture is shown.
static SHUT: Mutex<bool> = Mutex::new(false);
static OPENED: Condvar = Condvar::new();

/// The number of the picture that is drawn, and what showing one answers.
static NUMBER: AtomicU32 = AtomicU32::new(0);
static ANSWER: Mutex<HResult> = Mutex::new(0);

static HEARD: Mutex<Vec<News>> = Mutex::new(Vec::new());

fn note(did: Did) {
    DID.lock().unwrap().push((did, thread::current().id()));
}

/// What was asked since the last time, and whether this thread asked it.
fn did() -> Vec<(Did, bool)> {
    let own = thread::current().id();
    let did = std::mem::take(&mut *DID.lock().unwrap());
    did.into_iter().map(|(did, by)| (did, by == own)).collect()
}

fn shut(shut: bool) {
    *SHUT.lock().unwrap() = shut;
    OPENED.notify_all();
}

unsafe extern "system" fn count(_this: *mut c_void) -> u32 {
    1
}

unsafe extern "system" fn execute(_this: *mut c_void, count: u32, _lists: *const *mut c_void) {
    note(Did::Lists(count));
}

unsafe extern "system" fn signal(_this: *mut c_void, _fence: *mut c_void, value: u64) -> HResult {
    note(Did::Signal(value));
    1
}

unsafe extern "system" fn wait(_this: *mut c_void, _fence: *mut c_void, value: u64) -> HResult {
    note(Did::Wait(value));
    1
}

unsafe extern "system" fn present(_this: *mut c_void, interval: u32, flags: u32) -> HResult {
    let gate = SHUT.lock().unwrap();
    let (gate, waited) = OPENED.wait_timeout_while(gate, LONG, |shut| *shut).unwrap();
    drop(gate);
    assert!(!waited.timed_out(), "nobody opened the gate");
    note(Did::Picture(interval, flags));
    let next = (NUMBER.load(Ordering::SeqCst) + 1) % PICTURES_OF_IT;
    NUMBER.store(next, Ordering::SeqCst);
    *ANSWER.lock().unwrap()
}

unsafe extern "system" fn number(_this: *mut c_void) -> u32 {
    NUMBER.load(Ordering::SeqCst)
}

unsafe extern "system" fn describe(_this: *mut c_void, desc: *mut DxgiSwapChainDesc1) -> HResult {
    // SAFETY: the line hands over room for one.
    unsafe { (*desc).buffer_count = PICTURES_OF_IT };
    0
}

unsafe extern "system-unwind" fn their_number(_holder: usize) -> u32 {
    note(Did::Number);
    NUMBER.load(Ordering::SeqCst)
}

unsafe extern "system-unwind" fn their_mark(kind: u32, frame: usize) -> i32 {
    note(Did::Mark(kind, frame));
    7
}

unsafe extern "system-unwind" fn their_evaluate(
    feature: u32,
    frame: usize,
    inputs: usize,
    count: u32,
    list: usize,
) -> i32 {
    assert_eq!((feature, frame, inputs, count, list), (1, 2, 3, 4, 5));
    note(Did::Evaluate);
    8
}

unsafe extern "system-unwind" fn their_map(
    holder: *const [usize; 2],
    texture: usize,
    blocks: usize,
    memory: usize,
    places: usize,
) {
    assert!(!holder.is_null());
    assert_eq!((texture, blocks, memory, places), (2, 3, 4, 5));
    note(Did::Map);
}

unsafe extern "system-unwind" fn their_release(chain: usize, how: usize) -> i32 {
    assert_eq!((chain, how), (1, 2));
    note(Did::Release);
    9
}

unsafe extern "system-unwind" fn their_headset(session: usize, end: usize) -> i32 {
    assert_eq!((session, end), (3, 4));
    note(Did::Headset);
    10
}

/// An object whose every function is one of the above, by its slot.
struct Object {
    table: Box<[usize; 40]>,
}

impl Object {
    fn new(slots: &[(usize, usize)]) -> Object {
        let mut table = Box::new([0; 40]);
        let counts = count as *const () as usize;
        for &(slot, function) in [(1, counts), (2, counts)].iter().chain(slots) {
            table[slot] = function;
        }
        Object { table }
    }

    /// What a pointer to the object is, a pointer to its table.
    fn this(&self) -> [*const [usize; 40]; 1] {
        [&raw const *self.table]
    }
}

/// The queue the game draws with, another one, and the chain.
struct Game {
    queue: *mut c_void,
    other: *mut c_void,
    chain: *mut c_void,
}

impl Game {
    fn lists(&self, many: usize) {
        let lists = vec![NonNull::new(self.other); many];
        let many = u32::try_from(many).unwrap();
        // SAFETY: a queue of the test's own and as many lists as it says.
        unsafe { on_lists(self.queue, many, lists.as_ptr()) };
    }

    fn signal(&self, queue: *mut c_void, value: u64) -> HResult {
        // SAFETY: a queue of the test's own, and a pointer to one more object.
        unsafe { on_signal(queue, &raw const self.other, value) }
    }

    fn wait(&self, value: u64) -> HResult {
        // SAFETY: as above.
        unsafe { on_wait(self.queue, &raw const self.other, value) }
    }

    fn picture(&self) -> HResult {
        // SAFETY: the chain of the test's own.
        unsafe { on_picture(self.chain, 0, 512) }
    }

    fn number(&self) -> u32 {
        number_of([self.chain, ptr::null_mut()])
    }
}

/// The number of the picture, by the two pointers of the chain's holder.
fn number_of(chains: [*mut c_void; 2]) -> u32 {
    let [first, second] = chains.map(<*mut c_void>::expose_provenance);
    let holder = [0, 0, 0, 0, first, second];
    // SAFETY: a holder of the test's own, with both pointers where the game's has them.
    unsafe { on_number((&raw const holder).expose_provenance()) }
}

fn map_now(holder: [*mut c_void; 2]) {
    let holder = holder.map(<*mut c_void>::expose_provenance);
    // SAFETY: a holder of the test's own, and what the stand in looks for.
    unsafe { on_map(&raw const holder, 2, 3, 4, 5) };
}

fn release_now() -> i32 {
    // SAFETY: the stand in reads nothing.
    unsafe { on_release(1, 2) }
}

fn headset_now() -> i32 {
    // SAFETY: as above.
    unsafe { on_headset(3, 4) }
}

fn mark_now(kind: u32) -> i32 {
    // SAFETY: as above.
    unsafe { on_mark(kind, 77) }
}

fn evaluate_now() -> i32 {
    // SAFETY: as above.
    unsafe { on_evaluate(1, 2, 3, 4, 5) }
}

/// Opens the gate from another thread while this one runs `with`, which has
/// to wait for it.
fn while_it_opens<T>(with: impl FnOnce() -> T) -> T {
    thread::scope(|scope| {
        scope.spawn(|| {
            let start = Instant::now();
            while start.elapsed() < Duration::from_millis(20) {
                thread::yield_now();
            }
            shut(false);
        });
        with()
    })
}

/// The line is one for the whole program, so all of it is one test.
#[test]
fn the_line_makes_the_game_s_calls_in_their_order() {
    let queue = Object::new(&[
        (10, execute as *const () as usize),
        (14, signal as *const () as usize),
        (15, wait as *const () as usize),
    ]);
    let chain = Object::new(&[
        (8, present as *const () as usize),
        (18, describe as *const () as usize),
        (36, number as *const () as usize),
    ]);
    let (mut frames, mut others, mut shows) = (queue.this(), queue.this(), chain.this());
    let game = Game {
        queue: (&raw mut frames).cast(),
        other: (&raw mut others).cast(),
        chain: (&raw mut shows).cast(),
    };
    let theirs = Theirs {
        number: their_number,
        mark: their_mark,
        evaluate: their_evaluate,
        map: their_map,
        release: their_release,
        headset: their_headset,
    };
    assert!(THEIRS.set(theirs).is_ok());
    assert!(NEWS.set(|news| HEARD.lock().unwrap().push(news)).is_ok());

    everything_goes_its_own_way(&game, false);
    let line = orders::start(on_shown).unwrap();
    everything_goes_its_own_way(&game, false);

    follow(line, game.queue, game.chain);
    a_frame_goes_through_the_line(&game, line);
    the_next_frame_waits_until_the_chain_went_round_for_a_while(&game, line);
    the_next_frame_starts_while_a_picture_waits(&game, line);
    what_has_no_place_in_the_line_waits_for_it(&game, line);
    a_failure_is_heard_one_picture_later(&game, line);
    whoever_shows_a_picture_waits_where_the_card_makes_frames(&game, line);
    the_pictures_of_another_chain_stay_out_until_its_first_frame_ends(&game, line);

    line.follow(ptr::null_mut());
    everything_goes_its_own_way(&game, true);
}

/// Each call is made at once on the thread that asks, with its own answer.
fn everything_goes_its_own_way(game: &Game, after_pictures: bool) {
    let before = totals();
    did();
    game.lists(2);
    assert_eq!(game.signal(game.queue, 5), 1);
    assert_eq!(game.wait(6), 1);
    assert_eq!(game.picture(), 0);
    assert_eq!(game.number(), NUMBER.load(Ordering::SeqCst));
    assert_eq!(mark_now(4), 7);
    assert_eq!(evaluate_now(), 8);
    map_now([game.queue, ptr::null_mut()]);
    let calls = [
        Did::Lists(2),
        Did::Signal(5),
        Did::Wait(6),
        Did::Picture(0, 512),
        Did::Number,
        Did::Mark(4, 77),
        Did::Evaluate,
        Did::Map,
    ];
    assert_eq!(did(), calls.map(|did| (did, true)));
    assert_eq!(totals(), before);
    assert_eq!(before.pictures > 0, after_pictures);
}

fn a_frame_goes_through_the_line(game: &Game, line: &Line) {
    shut(true);
    game.lists(65);
    assert_eq!(mark_now(3), 0);
    assert_eq!(mark_now(4), 0);
    assert_eq!(game.picture(), 0);
    assert_eq!(mark_now(5), 0);
    assert_eq!(game.signal(game.queue, 41), 0);
    assert_eq!(game.wait(42), 0);
    // another queue and another mark have nothing to wait for
    assert_eq!(game.signal(game.other, 43), 1);
    assert_eq!(mark_now(2), 7);
    let own: Vec<Did> = did()
        .into_iter()
        .filter_map(|(did, own)| own.then_some(did))
        .collect();
    assert_eq!(own, [Did::Signal(43), Did::Mark(2, 77)]);
    shut(false);
    line.settle();
    let rest = did();
    assert!(rest.iter().all(|(_, own)| !own));
    let rest: Vec<Did> = rest.into_iter().map(|(did, _)| did).collect();
    assert!(
        rest.ends_with(&[
            Did::Picture(0, 512),
            Did::Mark(5, 77),
            Did::Signal(41),
            Did::Wait(42)
        ]),
        "{rest:?}"
    );
    // a call with no list in it, or one that is none, is the game's own
    game.lists(0);
    let none = [NonNull::new(game.other), None];
    // SAFETY: a queue of the test's own, whose stand in looks at no list.
    unsafe { on_lists(game.queue, 2, none.as_ptr()) };
    assert_eq!(did(), [(Did::Lists(0), true), (Did::Lists(2), true)]);
}

fn the_next_frame_waits_until_the_chain_went_round_for_a_while(game: &Game, line: &Line) {
    let waited = totals().waited;
    shut(true);
    game.picture();
    let shown = NUMBER.load(Ordering::SeqCst);
    let next = while_it_opens(|| game.number());
    assert_eq!(next, (shown + 1) % PICTURES_OF_IT);
    assert_eq!(totals().waited, waited + 1);
    assert_eq!(did().last(), Some(&(Did::Number, true)));
    for _ in 0..100 {
        assert_eq!(game.number(), NUMBER.load(Ordering::SeqCst));
        game.picture();
        line.settle();
    }
    let heard = std::mem::take(&mut *HEARD.lock().unwrap());
    let trusted = heard.iter().filter(|&&news| news == News::Trusted);
    assert_eq!(trusted.count(), 1);
    assert!(!heard.contains(&News::Wrong));
}

fn the_next_frame_starts_while_a_picture_waits(game: &Game, line: &Line) {
    let waited = totals().waited;
    let drawn = game.number();
    shut(true);
    game.picture();
    did();
    let next = (drawn + 1) % PICTURES_OF_IT;
    // the second pointer of a holder is the one to use where there is one
    let by_the_second = number_of([game.other, game.chain]);
    assert_eq!([game.number(), by_the_second], [next; 2]);
    assert_eq!(did(), []);
    assert_eq!(totals().waited, waited);
    // a second one has to wait until the first is shown
    assert_eq!(while_it_opens(|| game.picture()), 0);
    assert_eq!(did().first(), Some(&(Did::Picture(0, 512), false)));
    line.settle();
    assert_eq!(game.number(), (next + 1) % PICTURES_OF_IT);
}

/// A new window or another card brings a chain whose lists the line does not
/// take yet, so its pictures may not go ahead of them.
fn the_pictures_of_another_chain_stay_out_until_its_first_frame_ends(game: &Game, line: &Line) {
    let mut table = game.chain.cast::<*const [usize; 40]>();
    // SAFETY: the first word of the chain above, which is a pointer to its table.
    let mut another = [unsafe { table.read() }];
    table = another.as_mut_ptr();
    let another = Game {
        chain: table.cast(),
        ..*game
    };
    did();
    assert_eq!(another.picture(), 0);
    assert_eq!(another.number(), NUMBER.load(Ordering::SeqCst));
    assert_eq!(did(), [(Did::Picture(0, 512), true), (Did::Number, true)]);

    follow(line, another.queue, another.chain);
    shut(true);
    another.picture();
    // it has to go round for a while itself
    while_it_opens(|| another.number());
    let calls = [(Did::Picture(0, 512), false), (Did::Number, true)];
    assert_eq!(did(), calls);
    follow(line, game.queue, game.chain);
}

fn what_has_no_place_in_the_line_waits_for_it(game: &Game, line: &Line) {
    let shown = (Did::Picture(0, 512), false);
    let after = |last: Did, with: &dyn Fn()| {
        line.settle();
        did();
        shut(true);
        game.picture();
        while_it_opens(with);
        assert_eq!(did(), [shown, (last, true)]);
    };
    after(Did::Evaluate, &|| assert_eq!(evaluate_now(), 8));
    after(Did::Map, &|| map_now([game.queue, ptr::null_mut()]));
    after(Did::Map, &|| map_now([game.other, game.queue]));
    after(Did::Release, &|| assert_eq!(release_now(), 9));
    after(Did::Headset, &|| assert_eq!(headset_now(), 10));
    // memory for another queue's textures has nothing to wait for
    shut(true);
    game.picture();
    map_now([game.other, ptr::null_mut()]);
    assert_eq!(did(), [(Did::Map, true)]);
    shut(false);
    line.settle();
}

fn a_failure_is_heard_one_picture_later(game: &Game, line: &Line) {
    *ANSWER.lock().unwrap() = DEVICE_REMOVED;
    assert!(game.picture() >= 0);
    line.settle();
    *ANSWER.lock().unwrap() = 0;
    assert_eq!(game.picture(), DEVICE_REMOVED);
    line.settle();
    assert_eq!(game.picture(), 0);
    line.settle();
    did();
}

fn whoever_shows_a_picture_waits_where_the_card_makes_frames(game: &Game, line: &Line) {
    MAKES_FRAMES.store(true, Ordering::Relaxed);
    shut(true);
    while_it_opens(|| game.picture());
    assert_eq!(line.pictures(), 0);
    assert_eq!(did(), [(Did::Picture(0, 512), false)]);
    MAKES_FRAMES.store(false, Ordering::Relaxed);
}
