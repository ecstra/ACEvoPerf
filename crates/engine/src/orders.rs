//! One line for what is asked of a command queue and of the screen, and one
//! thread that does it. Handing a frame's command lists to the graphics
//! driver and showing its picture takes a processor some milliseconds, and
//! whoever draws the next frame has no part in it. So each such call goes
//! into the line and returns at once, and the thread makes them one after
//! the other, in the order they came.
//!
//! The line follows one queue, the one a game draws its frames with. All
//! else keeps its own way. Every object in the line is held by a reference
//! until its call is done.

use std::collections::VecDeque;
use std::ffi::c_void;
use std::io;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::thread::{self, ThreadId};
use std::time::{Duration, Instant};

use crate::com::{Owned, vtbl};
use crate::guard::guard;
use crate::sys::d3d12::ID3d12CommandQueueVtbl;
use crate::sys::dxgi::{DxgiSwapChainDesc1, IDxgiSwapChain3Vtbl};
use crate::sys::win32::HRESULT;
use crate::{process, window};

/// How long whoever waits for the line leaves its windows alone. Showing a
/// picture may send a message to the window it is shown in, and where that
/// window's own thread waits for the picture neither would ever go on. It is
/// longer than any screen takes for a picture, so nothing else is answered
/// in the middle of a frame.
const ANSWERS_EVERY: Duration = Duration::from_millis(100);

/// A call the thread makes.
enum Order {
    Lists {
        queue: Owned,
        lists: Vec<Owned>,
    },
    Signal {
        queue: Owned,
        fence: Owned,
        value: u64,
    },
    Wait {
        queue: Owned,
        fence: Owned,
        value: u64,
    },
    Picture {
        chain: Owned,
        interval: u32,
        flags: u32,
    },
    Call(Call),
}

/// Any other call that has its place among the rest.
#[derive(Clone, Copy, Debug)]
pub struct Call {
    pub run: fn(kind: u32, with: usize),
    pub kind: u32,
    pub with: usize,
}

/// What became of a picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shown {
    /// How long the call took, which is longer where it waits for the screen.
    pub took: Duration,
    /// The number of the picture that is drawn next, and how many there are.
    pub next: u32,
    pub pictures: u32,
}

/// The calls that wait and the one under way.
#[derive(Default)]
struct State {
    orders: VecDeque<Order>,
    under_way: bool,
    /// How many of them all show a picture.
    pictures: u32,
    /// What the last call that has an answer answered.
    answer: HRESULT,
    ends: bool,
}

pub struct Line {
    state: Mutex<State>,
    /// Told as a call comes, and as one is done.
    came: Condvar,
    done: Condvar,
    /// The address of the queue it follows, or nought.
    queue: AtomicUsize,
    worker: OnceLock<ThreadId>,
    /// Hears of each picture, on the line's thread.
    shown: fn(&Shown),
}

static LINE: OnceLock<Line> = OnceLock::new();

/// The name of the thread that makes the calls.
pub const THREAD: &str = "acevoperf orders";

/// Starts the thread, which `shown` is called on behind each picture. It
/// follows no queue yet.
pub fn start(shown: fn(&Shown)) -> io::Result<&'static Line> {
    let line = LINE.get_or_init(|| Line::new(shown));
    thread::Builder::new().name(THREAD.to_owned()).spawn(|| {
        process::hurry();
        line.work();
    })?;
    Ok(line)
}

/// The line, once somebody started it.
pub fn line() -> Option<&'static Line> {
    LINE.get()
}

/// Waits until all that was asked of `queue` is done, for a call that has no
/// place in the line.
pub fn settle(queue: *mut c_void) {
    if let Some(line) = line().filter(|line| line.takes(queue)) {
        line.settle();
    }
}

impl Line {
    fn new(shown: fn(&Shown)) -> Line {
        Line {
            state: Mutex::default(),
            came: Condvar::new(),
            done: Condvar::new(),
            queue: AtomicUsize::new(0),
            worker: OnceLock::new(),
            shown,
        }
    }

    /// Takes what is asked of `queue` from now on, and no longer what is
    /// asked of the one before, whose calls are done by then.
    pub fn follow(&self, queue: *mut c_void) {
        if self.queue.load(Ordering::Acquire) != queue.addr() {
            self.settle();
            self.queue.store(queue.addr(), Ordering::Release);
        }
    }

    /// Whether it takes anything at all.
    pub fn follows(&self) -> bool {
        self.queue.load(Ordering::Acquire) != 0
    }

    /// Whether what this thread asks of `queue` belongs into the line.
    pub fn takes(&self, queue: *mut c_void) -> bool {
        self.queue.load(Ordering::Acquire) == queue.addr() && !queue.is_null() && !self.is_worker()
    }

    /// Hands closed lists to the queue, all in one call.
    pub fn lists(&self, queue: NonNull<c_void>, lists: &[NonNull<c_void>]) {
        self.add(Order::Lists {
            queue: Owned::add_ref(queue),
            lists: lists.iter().copied().map(Owned::add_ref).collect(),
        });
    }

    /// Has the queue set `fence` to `value` behind all that came before.
    pub fn signal(&self, queue: NonNull<c_void>, fence: NonNull<c_void>, value: u64) {
        let (queue, fence) = (Owned::add_ref(queue), Owned::add_ref(fence));
        self.add(Order::Signal {
            queue,
            fence,
            value,
        });
    }

    /// Has the queue wait until `fence` is at `value`.
    pub fn wait(&self, queue: NonNull<c_void>, fence: NonNull<c_void>, value: u64) {
        let (queue, fence) = (Owned::add_ref(queue), Owned::add_ref(fence));
        self.add(Order::Wait {
            queue,
            fence,
            value,
        });
    }

    /// Shows the swap chain's picture. Answers what the last call before it
    /// answered, so whoever asks hears of a failure one picture later.
    pub fn picture(&self, chain: NonNull<c_void>, interval: u32, flags: u32) -> HRESULT {
        let chain = Owned::add_ref(chain);
        self.add(Order::Picture {
            chain,
            interval,
            flags,
        })
    }

    /// Makes any other call in its turn.
    pub fn call(&self, call: Call) {
        self.add(Order::Call(call));
    }

    /// Waits until every call is done. The line's own thread never waits.
    pub fn settle(&self) {
        self.wait_until(|state| state.orders.is_empty() && !state.under_way);
    }

    /// Waits until every picture is shown.
    pub fn settle_pictures(&self) {
        self.wait_until(|state| state.pictures == 0);
    }

    /// How many pictures are still to be shown.
    pub fn pictures(&self) -> u32 {
        self.lock().pictures
    }

    fn add(&self, order: Order) -> HRESULT {
        let mut state = self.lock();
        if matches!(order, Order::Picture { .. }) {
            state.pictures += 1;
        }
        state.orders.push_back(order);
        let answer = state.answer;
        drop(state);
        self.came.notify_one();
        answer
    }

    fn wait_until(&self, is_so: impl Fn(&State) -> bool) {
        if self.is_worker() {
            return;
        }
        let mut state = self.lock();
        while !is_so(&state) {
            let waited = self.done.wait_timeout(state, ANSWERS_EVERY);
            let (again, waited) = waited.unwrap_or_else(PoisonError::into_inner);
            state = again;
            if waited.timed_out() {
                drop(state);
                window::answer_other_threads();
                state = self.lock();
            }
        }
    }

    fn is_worker(&self) -> bool {
        self.worker.get() == Some(&thread::current().id())
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Makes the calls as they come, until the line is to end and none is
    /// left. Only one thread ever runs this.
    fn work(&self) {
        self.worker.get_or_init(|| thread::current().id());
        while let Some(order) = self.next() {
            let is_picture = matches!(order, Order::Picture { .. });
            let answer = guard(None, || self.carry_out(&order));
            // whatever the line held it gives back before anybody hears that it is done
            drop(order);
            let mut state = self.lock();
            state.under_way = false;
            state.pictures -= u32::from(is_picture);
            state.answer = answer.unwrap_or(state.answer);
            drop(state);
            self.done.notify_all();
        }
    }

    /// The next call, once there is one.
    fn next(&self) -> Option<Order> {
        let state = self.lock();
        let came = self
            .came
            .wait_while(state, |state| state.orders.is_empty() && !state.ends);
        let mut state = came.unwrap_or_else(PoisonError::into_inner);
        let order = state.orders.pop_front();
        state.under_way = order.is_some();
        order
    }

    /// Makes one call, and answers what it answered where the asker would
    /// have looked at it.
    fn carry_out(&self, order: &Order) -> Option<HRESULT> {
        match order {
            Order::Lists { queue, lists } => {
                let lists: Vec<*mut c_void> = lists.iter().map(Owned::as_ptr).collect();
                let count = u32::try_from(lists.len()).ok()?;
                let queue = queue.as_ptr();
                // SAFETY: the queue is a live ID3D12CommandQueue, which this order holds.
                let table = unsafe { vtbl::<ID3d12CommandQueueVtbl>(queue) };
                // SAFETY: as many live lists as it says, which were closed as the asker handed them over and are held by this order.
                unsafe { (table.execute_command_lists)(queue, count, lists.as_ptr()) };
                None
            }
            Order::Signal {
                queue,
                fence,
                value,
            } => {
                let queue = queue.as_ptr();
                // SAFETY: the queue is a live ID3D12CommandQueue, which this order holds.
                let table = unsafe { vtbl::<ID3d12CommandQueueVtbl>(queue) };
                // SAFETY: a live ID3D12Fence of the queue's own device, held by this order.
                Some(unsafe { (table.signal)(queue, fence.as_ptr(), *value) })
            }
            Order::Wait {
                queue,
                fence,
                value,
            } => {
                let queue = queue.as_ptr();
                // SAFETY: the queue is a live ID3D12CommandQueue, which this order holds.
                let table = unsafe { vtbl::<ID3d12CommandQueueVtbl>(queue) };
                // SAFETY: a live ID3D12Fence, held by this order.
                Some(unsafe { (table.wait)(queue, fence.as_ptr(), *value) })
            }
            Order::Picture {
                chain,
                interval,
                flags,
            } => Some(self.show(chain, *interval, *flags)),
            Order::Call(call) => {
                (call.run)(call.kind, call.with);
                None
            }
        }
    }

    fn show(&self, chain: &Owned, interval: u32, flags: u32) -> HRESULT {
        let chain = chain.as_ptr();
        // SAFETY: the chain is a live IDXGISwapChain3, which its order holds.
        let table = unsafe { vtbl::<IDxgiSwapChain3Vtbl>(chain) };
        let start = Instant::now();
        // SAFETY: as above, with what the asker passed.
        let answer = unsafe { (table.present)(chain, interval, flags) };
        let took = start.elapsed();
        // SAFETY: as above.
        let next = unsafe { (table.get_current_back_buffer_index)(chain) };
        let mut desc = DxgiSwapChainDesc1::default();
        // SAFETY: as above, and the description outlives the call, which fills it.
        let described = unsafe { (table.get_desc1)(chain, &raw mut desc) };
        (self.shown)(&Shown {
            took,
            next,
            pictures: if described < 0 { 0 } else { desc.buffer_count },
        });
        answer
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, AtomicUsize};
    use std::sync::mpsc::{self, RecvTimeoutError};

    use crate::sys::dxgi::IUnknownVtbl;

    use super::*;

    /// How long a test waits for something that comes at once.
    const LONG: Duration = Duration::from_secs(10);

    #[derive(Clone, Debug, PartialEq, Eq)]
    enum Did {
        Lists(u32, Vec<u32>),
        Signal(u32, u32, u64),
        Wait(u32, u32, u64),
        Picture(u32, u32, u32),
    }

    /// What the test's objects were asked, on which threads, and the gate in
    /// front of each call.
    #[derive(Default)]
    struct Told {
        did: Mutex<Vec<(Did, ThreadId)>>,
        is_shut: Mutex<bool>,
        opened: Condvar,
        /// What a signal and a picture answer, and a chain asked for its
        /// description.
        answer: Mutex<HRESULT>,
        describes: Mutex<HRESULT>,
    }

    impl Told {
        fn note(&self, did: Did) {
            let shut = self.is_shut.lock().unwrap();
            let (shut, waited) = self
                .opened
                .wait_timeout_while(shut, LONG, |shut| *shut)
                .unwrap();
            drop(shut);
            assert!(!waited.timed_out(), "nobody opened the gate");
            self.did.lock().unwrap().push((did, thread::current().id()));
        }

        fn shut(&self, shut: bool) {
            *self.is_shut.lock().unwrap() = shut;
            self.opened.notify_all();
        }

        fn did(&self) -> Vec<Did> {
            let did = self.did.lock().unwrap();
            did.iter().map(|(did, _)| did.clone()).collect()
        }
    }

    /// A COM object of the test's own, which any of the interfaces above is
    /// asked of.
    #[repr(C)]
    struct Object {
        table: *const [usize; 40],
        held: AtomicU32,
        number: u32,
        told: *const Told,
    }

    fn object<'a>(this: *mut c_void) -> &'a Object {
        // SAFETY: only objects of the test's own come here, and they outlive every call.
        unsafe { &*this.cast::<Object>() }
    }

    fn told<'a>(this: *mut c_void) -> &'a Told {
        // SAFETY: as above.
        unsafe { &*object(this).told }
    }

    unsafe extern "system" fn add_ref(this: *mut c_void) -> u32 {
        object(this).held.fetch_add(1, Ordering::SeqCst) + 1
    }

    unsafe extern "system" fn release(this: *mut c_void) -> u32 {
        object(this).held.fetch_sub(1, Ordering::SeqCst) - 1
    }

    unsafe extern "system" fn execute(this: *mut c_void, count: u32, lists: *const *mut c_void) {
        // SAFETY: the line hands over as many lists as it says.
        let lists = unsafe { std::slice::from_raw_parts(lists, usize::try_from(count).unwrap()) };
        let numbers = lists.iter().map(|&list| object(list).number).collect();
        told(this).note(Did::Lists(object(this).number, numbers));
    }

    unsafe extern "system" fn signal(this: *mut c_void, fence: *mut c_void, value: u64) -> HRESULT {
        let (queue, fence) = (object(this).number, object(fence).number);
        told(this).note(Did::Signal(queue, fence, value));
        *told(this).answer.lock().unwrap()
    }

    unsafe extern "system" fn wait(this: *mut c_void, fence: *mut c_void, value: u64) -> HRESULT {
        let (queue, fence) = (object(this).number, object(fence).number);
        told(this).note(Did::Wait(queue, fence, value));
        *told(this).answer.lock().unwrap()
    }

    unsafe extern "system" fn present(this: *mut c_void, interval: u32, flags: u32) -> HRESULT {
        told(this).note(Did::Picture(object(this).number, interval, flags));
        *told(this).answer.lock().unwrap()
    }

    unsafe extern "system" fn number(_this: *mut c_void) -> u32 {
        1
    }

    unsafe extern "system" fn describe(
        this: *mut c_void,
        desc: *mut DxgiSwapChainDesc1,
    ) -> HRESULT {
        // SAFETY: the line hands over room for one.
        unsafe { (*desc).buffer_count = 2 };
        *told(this).describes.lock().unwrap()
    }

    /// A queue, a fence, two lists and a swap chain, by their numbers.
    struct Objects {
        told: Arc<Told>,
        /// None is added, so each stays where it is.
        all: Vec<Object>,
        _tables: [Box<[usize; 40]>; 2],
    }

    const QUEUE: usize = 0;
    const FENCE: usize = 1;
    const CHAIN: usize = 4;

    impl Objects {
        fn new() -> Objects {
            let unknown: [(usize, usize); 2] = [
                (
                    std::mem::offset_of!(IUnknownVtbl, add_ref) / 8,
                    add_ref as *const () as usize,
                ),
                (
                    std::mem::offset_of!(IUnknownVtbl, release) / 8,
                    release as *const () as usize,
                ),
            ];
            let table = |own: &[(usize, usize)]| {
                let mut table = Box::new([0; 40]);
                for &(slot, function) in unknown.iter().chain(own) {
                    table[slot] = function;
                }
                table
            };
            let queue = table(&[
                (10, execute as *const () as usize),
                (14, signal as *const () as usize),
                (15, wait as *const () as usize),
            ]);
            let chain = table(&[
                (8, present as *const () as usize),
                (18, describe as *const () as usize),
                (36, number as *const () as usize),
            ]);
            let told = Arc::new(Told::default());
            let all = (0..5).map(|number| Object {
                table: if number == 4 {
                    &raw const *chain
                } else {
                    &raw const *queue
                },
                held: AtomicU32::new(1),
                number,
                told: Arc::as_ptr(&told),
            });
            Objects {
                all: all.collect(),
                told,
                _tables: [queue, chain],
            }
        }

        fn at(&self, number: usize) -> NonNull<c_void> {
            NonNull::from(&self.all[number]).cast()
        }

        fn held(&self) -> Vec<u32> {
            let held = self.all.iter().map(|one| one.held.load(Ordering::SeqCst));
            held.collect()
        }
    }

    /// Ends the program where whoever holds the answer still does so after a
    /// long time, since a test of threads that wait for each other may hang.
    fn watch() -> mpsc::Sender<()> {
        let (over, hears) = mpsc::channel();
        thread::spawn(move || {
            if hears.recv_timeout(LONG) == Err(RecvTimeoutError::Timeout) {
                std::process::abort();
            }
        });
        over
    }

    /// Opens the gate from another thread while this one runs `with`, which
    /// has to wait for it.
    fn while_it_opens(told: &Arc<Told>, with: impl FnOnce()) {
        let told = Arc::clone(told);
        let opens = thread::spawn(move || {
            let start = Instant::now();
            while start.elapsed() < Duration::from_millis(20) {
                thread::yield_now();
            }
            told.shut(false);
        });
        with();
        opens.join().unwrap();
    }

    /// Runs `with` beside a line's thread, which ends behind it.
    fn beside(line: &Line, with: impl FnOnce()) {
        struct Ends<'a>(&'a Line);
        impl Drop for Ends<'_> {
            fn drop(&mut self) {
                self.0.lock().ends = true;
                self.0.came.notify_all();
            }
        }
        let _over = watch();
        thread::scope(|scope| {
            scope.spawn(|| line.work());
            let _ends = Ends(line);
            with();
        });
    }

    #[test]
    fn the_calls_are_made_in_order_by_one_other_thread_while_the_asker_goes_on() {
        let objects = Objects::new();
        let line = Line::new(|_| ());
        let (queue, fence, chain) = (objects.at(QUEUE), objects.at(FENCE), objects.at(CHAIN));
        beside(&line, || {
            objects.told.shut(true);
            line.lists(queue, &[objects.at(2), objects.at(3)]);
            line.signal(queue, fence, 7);
            line.wait(queue, fence, 6);
            assert_eq!(line.picture(chain, 1, 512), 0);
            line.signal(queue, fence, 8);
            line.lists(queue, &[]);
            // all of them came back, and none is done
            assert_eq!(objects.told.did(), []);
            assert_eq!(line.pictures(), 1);
            objects.told.shut(false);
            line.settle();
            assert_eq!(line.pictures(), 0);
            assert_eq!(
                objects.told.did(),
                [
                    Did::Lists(0, vec![2, 3]),
                    Did::Signal(0, 1, 7),
                    Did::Wait(0, 1, 6),
                    Did::Picture(4, 1, 512),
                    Did::Signal(0, 1, 8),
                    Did::Lists(0, vec![]),
                ]
            );
        });
        let did = objects.told.did.lock().unwrap();
        assert!(did.iter().all(|(_, thread)| *thread == did[0].1));
        assert_ne!(did[0].1, thread::current().id());
    }

    #[test]
    fn everything_in_the_line_is_held_until_its_call_is_done() {
        let objects = Objects::new();
        let line = Line::new(|_| ());
        let (queue, fence, chain) = (objects.at(QUEUE), objects.at(FENCE), objects.at(CHAIN));
        beside(&line, || {
            objects.told.shut(true);
            line.lists(queue, &[objects.at(2), objects.at(3)]);
            line.signal(queue, fence, 7);
            line.wait(queue, fence, 7);
            line.picture(chain, 0, 0);
            assert_eq!(objects.held(), [4, 3, 2, 2, 2]);
            objects.told.shut(false);
            line.settle();
            assert_eq!(objects.held(), [1; 5]);
        });
    }

    #[test]
    fn a_failure_is_told_with_the_next_picture() {
        const LOST: HRESULT = 0x887A_0005_u32.cast_signed();
        let objects = Objects::new();
        let line = Line::new(|_| ());
        let (queue, fence, chain) = (objects.at(QUEUE), objects.at(FENCE), objects.at(CHAIN));
        beside(&line, || {
            let answer = |answer| *objects.told.answer.lock().unwrap() = answer;
            let show = || {
                let answer = line.picture(chain, 0, 0);
                line.settle();
                answer
            };
            assert_eq!(show(), 0);
            answer(LOST);
            assert_eq!(show(), 0);
            answer(5);
            assert_eq!(show(), LOST);
            // lists have no answer, a signal and a wait do
            line.lists(queue, &[]);
            assert_eq!(show(), 5);
            for ask in [Line::signal, Line::wait] {
                answer(LOST);
                ask(&line, queue, fence, 1);
                line.settle();
                answer(0);
                assert_eq!(show(), LOST);
                assert_eq!(show(), 0);
            }
        });
    }

    #[test]
    fn a_picture_is_waited_for_alone() {
        let objects = Objects::new();
        let line = Line::new(|_| ());
        beside(&line, || {
            line.picture(objects.at(CHAIN), 0, 0);
            line.settle_pictures();
            assert_eq!(objects.told.did(), [Did::Picture(4, 0, 0)]);
            // behind it the rest may wait
            objects.told.shut(true);
            line.lists(objects.at(QUEUE), &[objects.at(2)]);
            line.settle_pictures();
            assert_eq!(objects.told.did().len(), 1);
            objects.told.shut(false);
        });
        assert_eq!(objects.told.did().len(), 2);
    }

    #[test]
    fn other_calls_have_their_turn_and_one_that_fails_stops_nothing() {
        static CALLED: Mutex<Vec<(u32, usize)>> = Mutex::new(Vec::new());
        let objects = Objects::new();
        let line = Line::new(|_| ());
        let call = |kind| Call {
            run: |kind, with| {
                CALLED.lock().unwrap().push((kind, with));
                assert_ne!(kind, 4, "the call failed");
            },
            kind,
            with: 9,
        };
        beside(&line, || {
            line.call(call(3));
            line.call(call(4));
            line.call(call(5));
            line.signal(objects.at(QUEUE), objects.at(FENCE), 1);
            line.settle();
            let called =
                std::mem::take(&mut *CALLED.lock().unwrap_or_else(PoisonError::into_inner));
            assert_eq!(called, [(3, 9), (4, 9), (5, 9)]);
            assert_eq!(objects.told.did(), [Did::Signal(0, 1, 1)]);
        });
    }

    #[test]
    fn only_the_queue_it_follows_belongs_into_the_line() {
        let objects = Objects::new();
        let line = Line::new(|_| ());
        let (queue, other) = (objects.at(QUEUE).as_ptr(), objects.at(2).as_ptr());
        assert!(!line.takes(queue) && !line.takes(std::ptr::null_mut()));
        beside(&line, || {
            line.follow(queue);
            assert!(line.takes(queue) && !line.takes(other));
            // another queue is followed once the calls of the first are done
            objects.told.shut(true);
            line.lists(objects.at(QUEUE), &[]);
            thread::scope(|scope| {
                let at = other.expose_provenance();
                let line = &line;
                let follows =
                    scope.spawn(move || line.follow(std::ptr::with_exposed_provenance_mut(at)));
                line.follow(queue);
                assert!(line.takes(queue));
                objects.told.shut(false);
                follows.join().unwrap();
            });
            assert_eq!(objects.told.did(), [Did::Lists(0, vec![])]);
            assert!(line.takes(other) && !line.takes(queue));
        });
    }

    #[test]
    fn the_program_s_one_line_is_waited_for_where_it_takes_the_queue() {
        let _over = watch();
        let objects = Objects::new();
        let (queue, other) = (objects.at(QUEUE), objects.at(2).as_ptr());
        assert!(line().is_none());
        let started = start(|_| ()).unwrap();
        assert!(std::ptr::eq(started, line().unwrap()));
        assert!(!started.follows());
        started.follow(queue.as_ptr());
        assert!(started.follows());

        objects.told.shut(true);
        started.lists(queue, &[]);
        settle(other);
        assert_eq!(objects.told.did(), []);
        while_it_opens(&objects.told, || {
            settle(queue.as_ptr());
            assert_eq!(objects.told.did(), [Did::Lists(0, vec![])]);
        });
        started.follow(std::ptr::null_mut());
        assert!(!started.follows());
    }

    #[test]
    fn the_line_s_own_thread_asks_past_it_and_never_waits_for_it() {
        static OWN: OnceLock<Line> = OnceLock::new();
        static SAID: Mutex<Option<bool>> = Mutex::new(None);
        static AT: AtomicUsize = AtomicUsize::new(0);
        let objects = Objects::new();
        let line = OWN.get_or_init(|| Line::new(|_| ()));
        let queue = objects.at(QUEUE);
        AT.store(queue.as_ptr().expose_provenance(), Ordering::SeqCst);
        beside(line, || {
            line.follow(queue.as_ptr());
            line.call(Call {
                run: |_, _| {
                    let line = OWN.get().unwrap();
                    line.settle();
                    line.settle_pictures();
                    let queue = std::ptr::with_exposed_provenance_mut(AT.load(Ordering::SeqCst));
                    *SAID.lock().unwrap() = Some(line.takes(queue));
                },
                kind: 0,
                with: 0,
            });
            line.picture(objects.at(CHAIN), 0, 0);
            line.settle();
        });
        assert_eq!(*SAID.lock().unwrap(), Some(false));
    }

    #[test]
    fn a_window_answers_the_line_while_its_own_thread_waits_for_it() {
        use crate::sys::win32::{
            CreateWindowExW, DestroyWindow, HWND_MESSAGE, SendMessageW, WM_NULL,
        };
        let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
        // SAFETY: a window without a picture, of a class every process has, with a name that outlives the call.
        let window = unsafe {
            CreateWindowExW(
                0,
                class.as_ptr(),
                std::ptr::null(),
                0,
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null(),
            )
        };
        assert!(!window.is_null());
        let line = Line::new(|_| ());
        beside(&line, || {
            line.call(Call {
                run: |_, window| {
                    let window = std::ptr::with_exposed_provenance_mut(window);
                    // SAFETY: the test's own window, which it takes away only behind this.
                    unsafe { SendMessageW(window, WM_NULL, 0, 0) };
                },
                kind: 0,
                with: window.expose_provenance(),
            });
            line.settle();
        });
        // SAFETY: a window this thread made.
        assert_ne!(unsafe { DestroyWindow(window) }, 0);
    }

    #[test]
    fn a_chain_nobody_can_describe_has_no_pictures() {
        static HEARD: Mutex<Vec<u32>> = Mutex::new(Vec::new());
        let objects = Objects::new();
        let line = Line::new(|shown| HEARD.lock().unwrap().push(shown.pictures));
        beside(&line, || {
            for answer in [0, 1, -1] {
                *objects.told.describes.lock().unwrap() = answer;
                line.picture(objects.at(CHAIN), 0, 0);
                line.settle();
            }
        });
        assert_eq!(*HEARD.lock().unwrap(), [2, 2, 0]);
    }

    #[test]
    fn whoever_started_it_hears_of_each_picture() {
        static HEARD: Mutex<Vec<Shown>> = Mutex::new(Vec::new());
        let objects = Objects::new();
        let line = Line::new(|shown| HEARD.lock().unwrap().push(*shown));
        beside(&line, || {
            line.picture(objects.at(CHAIN), 0, 0);
            line.settle();
            objects.told.shut(true);
            line.picture(objects.at(CHAIN), 0, 0);
            let start = Instant::now();
            while start.elapsed() < Duration::from_millis(20) {
                thread::yield_now();
            }
            objects.told.shut(false);
        });
        let heard = HEARD.lock().unwrap();
        assert_eq!(heard.len(), 2);
        assert!(
            heard
                .iter()
                .all(|shown| (shown.next, shown.pictures) == (1, 2))
        );
        assert!(heard[0].took < heard[1].took);
    }
}
