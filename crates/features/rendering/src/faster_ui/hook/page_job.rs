//! Leaves the work on the pages to the game's helpers. Whoever waits for a
//! number of jobs runs others from the queue meanwhile. The pages' job is one
//! for the whole of them, 6 ms and more, and the frame's own thread is often
//! at the queue before a helper has woken up for it. It then sits in that job
//! while what it waits for is long done. Here a helper gets half a millisecond
//! to take it.

use std::hint;
use std::ptr;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicI32, AtomicU32, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use engine::patch::{Cave, Image, PatchError, jump_instead};

use super::InstallError;
use crate::faster_ui::places::{
    GROUP_COUNT, GROUP_HEAD, GROUP_RING, GROUP_RING_END, JOB_COUNTED_BY, Places, START_LEN,
};

/// How long a helper has for it. After that it is taken as before, since
/// every helper may be at work on something that waits for what lies behind.
const HELPERS_HAVE: Duration = Duration::from_micros(500);

/// Waits until the number at `counted` has gone down to nought.
type Wait = unsafe extern "system-unwind" fn(group: usize, counted: usize);

/// Runs the next job of a group, where there is one, and says whether it did.
/// It may throw what the job throws.
type RunOne = unsafe extern "system-unwind" fn(group: usize) -> bool;

/// Puts a job into a group's queue and wakes one helper. The number at
/// `counted` goes down once it is done.
type Post = unsafe extern "system-unwind" fn(group: usize, counted: usize, job: usize);

struct Own {
    run_one: RunOne,
    post: Post,
}

/// Set before any call reaches the mod.
static OWN: OnceLock<Own> = OnceLock::new();

/// What counts the pages' job, from its first one on.
static PAGES: AtomicUsize = AtomicUsize::new(0);

/// How often it was left to a helper, and how often no helper came.
static LEFT: AtomicU32 = AtomicU32::new(0);
static TAKEN: AtomicU32 = AtomicU32::new(0);

/// Stands in the place of the game's waiting, once all bytes are checked.
// #[gamma::skip(reason = "only the game's own exe has the bytes this changes")]
pub(super) fn install(game: Image, places: &Places) -> Result<(), InstallError> {
    let own = Own {
        // SAFETY: the checked bytes at its start take the group, and the checked wait reads a byte of its answer.
        run_one: unsafe { std::mem::transmute::<usize, RunOne>(game.at(places.run_one)?) },
        // SAFETY: the checked call passes these three and reads nothing it answers.
        post: unsafe { std::mem::transmute::<usize, Post>(game.at(places.post.thunk)?) },
    };
    if OWN.set(own).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    let (wait, post): (Wait, Post) = (on_wait, on_post);
    places.post.go_to_ours(game, post as usize)?;
    let start = places.wait_bytes.get(..START_LEN);
    let start = start.ok_or(PatchError::OutOfReach)?;
    let cave = Cave::to(game, wait as usize)?;
    jump_instead(game, places.wait, start, cave.address())?;
    Ok(())
}

/// How often the pages' job was left to a helper, and how often it was taken
/// all the same.
pub fn left_and_taken() -> (u32, u32) {
    (LEFT.load(Ordering::Relaxed), TAKEN.load(Ordering::Relaxed))
}

unsafe extern "system-unwind" fn on_post(group: usize, counted: usize, job: usize) {
    PAGES.store(counted, Ordering::Relaxed);
    if let Some(own) = OWN.get() {
        // SAFETY: the game's own function with what it passed.
        unsafe { (own.post)(group, counted, job) };
    }
}

/// The game's own waiting, but for the pages' job.
// #[gamma::skip(reason = "a bug planted in a wait may have it never end")]
unsafe extern "system-unwind" fn on_wait(group: usize, counted: usize) {
    let Some(own) = OWN.get() else { return };
    // SAFETY: the number the caller waits for, which its helpers count down while it stands there.
    let left = unsafe { &*ptr::with_exposed_provenance::<AtomicI32>(counted) };
    let mut patience = Patience::default();
    while left.load(Ordering::Acquire) > 0 {
        let pages = PAGES.load(Ordering::Relaxed);
        // SAFETY: the group the caller waits in, which lives as long.
        let ahead = pages != counted && unsafe { next_is(group, pages) };
        // SAFETY: the game's own function with its group, as its own wait calls it.
        if patience.leaves(ahead, Instant::now) || !unsafe { (own.run_one)(group) } {
            hint::spin_loop();
        }
    }
}

/// Whether the next job of a group is counted by `pages`. A helper may take
/// it in the same moment, so the answer is a guess.
///
/// # Safety
/// `group` is a group of the game's jobs that lives. Its queue and the room
/// for its jobs live as long.
unsafe fn next_is(group: usize, pages: usize) -> bool {
    // SAFETY: a place in the group, by the caller.
    let number = |at| unsafe { place::<AtomicI32>(group, at) }.load(Ordering::Relaxed);
    // SAFETY: as above.
    let word = |at| unsafe { place::<AtomicUsize>(group, at) }.load(Ordering::Relaxed);
    if pages == 0 || number(GROUP_COUNT) <= 0 {
        return false;
    }
    let (ring, end) = (word(GROUP_RING), word(GROUP_RING_END));
    let slot = usize::try_from(number(GROUP_HEAD))
        .ok()
        .and_then(|head| head.checked_mul(size_of::<usize>()))
        .and_then(|offset| ring.checked_add(offset));
    let Some(slot) = slot.filter(|slot| *slot < end) else {
        return false;
    };
    // SAFETY: a slot of the group's queue, by the check above.
    let job = unsafe { place::<AtomicUsize>(slot, 0) }.load(Ordering::Relaxed);
    // SAFETY: a job of the group's, which are made once with it and never given back before it.
    job != 0
        && unsafe { place::<AtomicUsize>(job, JOB_COUNTED_BY) }.load(Ordering::Relaxed) == pages
}

/// # Safety
/// A live `T` lies there.
unsafe fn place<'a, T>(object: usize, at: usize) -> &'a T {
    // SAFETY: by the caller.
    unsafe { &*ptr::with_exposed_provenance::<T>(object.wrapping_add(at)) }
}

/// How long the pages' job has been the next one.
#[derive(Default)]
struct Patience {
    since: Option<Instant>,
}

impl Patience {
    /// Whether the next job is left where it is.
    fn leaves(&mut self, ahead: bool, now: impl FnOnce() -> Instant) -> bool {
        if !ahead {
            self.since = None;
            return false;
        }
        let now = now();
        let since = *self.since.get_or_insert_with(|| {
            LEFT.fetch_add(1, Ordering::Relaxed);
            now
        });
        let leaves = now.saturating_duration_since(since) < HELPERS_HAVE;
        if !leaves {
            TAKEN.fetch_add(1, Ordering::Relaxed);
        }
        leaves
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Condvar, Mutex};
    use std::thread::{self, ThreadId};

    use super::*;

    /// Both numbers are for all threads, and the tests run beside each other.
    static ALONE: Mutex<()> = Mutex::new(());

    #[test]
    fn a_helper_has_half_a_millisecond() {
        let _alone = ALONE.lock().unwrap();
        let start = Instant::now();
        let after = |micros| move || start + Duration::from_micros(micros);
        let mut patience = Patience::default();
        let before = left_and_taken();
        // another job is run at once
        assert!(!patience.leaves(false, after(0)));
        assert!(patience.leaves(true, after(10)));
        assert!(patience.leaves(true, after(509)));
        assert_eq!(left_and_taken(), (before.0 + 1, before.1));
        assert!(!patience.leaves(true, after(510)));
        assert_eq!(left_and_taken(), (before.0 + 1, before.1 + 1));
        // the next one of the pages has its own
        assert!(!patience.leaves(false, after(600)));
        assert!(patience.leaves(true, after(700)));
        assert_eq!(left_and_taken(), (before.0 + 2, before.1 + 1));
    }

    /// A job laid out as the game's, as far as it is looked at.
    fn job(counted: usize) -> [usize; 13] {
        let mut words = [0; 13];
        words[JOB_COUNTED_BY / 8] = counted;
        words
    }

    /// A group with four slots in its queue, and `count` jobs in it from
    /// `head` on.
    fn group(ring: &[usize; 5], head: usize, count: usize) -> [usize; 0x148 / 8] {
        let from = ring.as_ptr().expose_provenance();
        let mut words = [0; 0x148 / 8];
        words[GROUP_RING / 8] = from;
        words[GROUP_RING_END / 8] = from + 4 * size_of::<usize>();
        // the place it goes in at next stands beside it, a number of 32 bits
        words[GROUP_HEAD / 8] = 7 << 32 | head;
        words[GROUP_COUNT / 8] = 9 << 32 | count;
        words
    }

    /// What the test's thread waits for, and what counts the pages' job.
    static WAITED_FOR: AtomicI32 = AtomicI32::new(2);
    static COUNTS_PAGES: AtomicI32 = AtomicI32::new(1);

    unsafe extern "system-unwind" fn run_one(group: usize) -> bool {
        // SAFETY: the first word of a group here is a queue that lives, or nought.
        let queue = unsafe { place::<AtomicUsize>(group, 0) }.load(Ordering::Relaxed);
        if queue != 0 {
            // SAFETY: as above.
            return unsafe { place::<Queue>(queue, 0) }.run_next();
        }
        WAITED_FOR.fetch_sub(1, Ordering::Relaxed);
        true
    }

    /// What a job of the queue below does.
    enum Work {
        /// Takes so long.
        Lasts(Duration),
        /// Waits for what this counts.
        WaitsFor(&'static AtomicI32),
    }

    struct Job {
        /// Laid out as the game's, first of all.
        words: [usize; 13],
        work: Work,
    }

    /// A queue that works as the game's, with one lock, and helpers that
    /// sleep until one of them is woken for a job.
    struct Queue {
        group: Vec<AtomicUsize>,
        ring: Vec<AtomicUsize>,
        lock: Mutex<bool>,
        woken: Condvar,
        /// How often the thread that made it ran the pages' job.
        own: ThreadId,
        taken_by_own: AtomicU32,
    }

    impl Queue {
        const SLOTS: usize = 16;

        fn new() -> &'static Queue {
            let words = |count: usize| (0..count).map(|_| AtomicUsize::new(0)).collect::<Vec<_>>();
            let queue: &'static Queue = Box::leak(Box::new(Queue {
                group: words(0x148 / 8),
                ring: words(Queue::SLOTS),
                lock: Mutex::new(false),
                woken: Condvar::new(),
                own: thread::current().id(),
                taken_by_own: AtomicU32::new(0),
            }));
            let from = queue.ring.as_ptr().expose_provenance();
            let end = from + Queue::SLOTS * size_of::<usize>();
            let this = ptr::from_ref(queue).expose_provenance();
            for (at, word) in [(0, this), (GROUP_RING, from), (GROUP_RING_END, end)] {
                queue.group[at / 8].store(word, Ordering::Relaxed);
            }
            queue
        }

        fn address(&self) -> usize {
            self.group.as_ptr().expose_provenance()
        }

        fn number(&self, at: usize) -> &AtomicI32 {
            // SAFETY: half a word of the group, which lives as long.
            unsafe { place(self.address(), at) }
        }

        /// Puts a job in and wakes one helper.
        fn post(&self, counted: &'static AtomicI32, work: Work) {
            let words = job(address(counted));
            let job: &'static Job = Box::leak(Box::new(Job { words, work }));
            counted.fetch_add(1, Ordering::Relaxed);
            let _lock = self.lock.lock().unwrap();
            let head = usize::try_from(self.number(GROUP_HEAD).load(Ordering::Relaxed)).unwrap();
            let count = usize::try_from(self.number(GROUP_COUNT).load(Ordering::Relaxed)).unwrap();
            assert!(count < Queue::SLOTS);
            let job = ptr::from_ref(job).expose_provenance();
            self.ring[(head + count) % Queue::SLOTS].store(job, Ordering::Relaxed);
            self.number(GROUP_COUNT).fetch_add(1, Ordering::Relaxed);
            self.woken.notify_one();
        }

        fn run_next(&self) -> bool {
            let guard = self.lock.lock().unwrap();
            if self.number(GROUP_COUNT).load(Ordering::Relaxed) == 0 {
                return false;
            }
            let head = self.number(GROUP_HEAD).load(Ordering::Relaxed);
            let slot = usize::try_from(head).unwrap();
            let job = self.ring[slot].load(Ordering::Relaxed);
            let next = i32::try_from((slot + 1) % Queue::SLOTS).unwrap();
            self.number(GROUP_HEAD).store(next, Ordering::Relaxed);
            self.number(GROUP_COUNT).fetch_sub(1, Ordering::Relaxed);
            drop(guard);
            // SAFETY: a job put in above, which lives for good.
            let job = unsafe { place::<Job>(job, 0) };
            let counted = job.words[JOB_COUNTED_BY / 8];
            if counted == PAGES.load(Ordering::Relaxed) && thread::current().id() == self.own {
                self.taken_by_own.fetch_add(1, Ordering::Relaxed);
            }
            match job.work {
                Work::Lasts(time) => {
                    let start = Instant::now();
                    while start.elapsed() < time {
                        hint::spin_loop();
                    }
                }
                // SAFETY: this queue's group, and a number its jobs count down.
                Work::WaitsFor(number) => unsafe { on_wait(self.address(), address(number)) },
            }
            // SAFETY: a number that lives for good.
            unsafe { place::<AtomicI32>(counted, 0) }.fetch_sub(1, Ordering::Release);
            true
        }

        /// Runs jobs until told to stop, as a helper does.
        fn help(&self) {
            loop {
                while self.run_next() {}
                let stops = self.lock.lock().unwrap();
                if *stops {
                    return;
                }
                if self.number(GROUP_COUNT).load(Ordering::Relaxed) == 0 {
                    drop(self.woken.wait(stops).unwrap());
                }
            }
        }

        fn stop(&self) {
            *self.lock.lock().unwrap() = true;
            self.woken.notify_all();
        }
    }

    fn counter() -> &'static AtomicI32 {
        Box::leak(Box::default())
    }

    const PAGES_TAKE: Duration = Duration::from_millis(2);
    const SHORT: Duration = Duration::from_micros(50);

    /// Frames of a game whose own thread puts the pages' job in, then a
    /// short one that waits for another behind it, and waits for that. At the
    /// end of each it waits for the pages. Answers how often it ran the pages'
    /// job itself while it waited for the short one.
    fn frames(count: u32, helpers: usize, wait: impl Fn(usize, usize)) -> u32 {
        let queue = Queue::new();
        let [pages, short, behind] = [counter(), counter(), counter()];
        PAGES.store(address(pages), Ordering::Relaxed);
        let mut taken = 0;
        thread::scope(|scope| {
            for _ in 0..helpers {
                scope.spawn(|| queue.help());
            }
            for _ in 0..count {
                queue.post(pages, Work::Lasts(PAGES_TAKE));
                // counted before the one that waits for it can run
                queue.post(behind, Work::Lasts(SHORT));
                queue.post(short, Work::WaitsFor(behind));
                let before = queue.taken_by_own.load(Ordering::Relaxed);
                wait(queue.address(), address(short));
                taken += queue.taken_by_own.load(Ordering::Relaxed) - before;
                wait(queue.address(), address(pages));
                let left = [pages, short, behind].map(|number| number.load(Ordering::Acquire));
                assert_eq!(left, [0; 3], "a job was lost or ran twice");
            }
            queue.stop();
        });
        taken
    }

    fn own_wait(group: usize, counted: usize) {
        // SAFETY: a queue of the tests and a number its jobs count down.
        unsafe { on_wait(group, counted) };
    }

    /// The game's own waiting, instruction by instruction.
    fn game_wait(group: usize, counted: usize) {
        // SAFETY: as above.
        while unsafe { place::<AtomicI32>(counted, 0) }.load(Ordering::Acquire) > 0 {
            // SAFETY: as above.
            if !unsafe { run_one(group) } {
                hint::spin_loop();
            }
        }
    }

    #[test]
    fn every_job_is_done_with_any_number_of_helpers() {
        let _alone = ALONE.lock().unwrap();
        OWN.get_or_init(|| Own { run_one, post });
        // with none and with one there is nobody who could take the pages' job in time
        for helpers in [0, 1, 2, 6] {
            frames(20, helpers, own_wait);
        }
    }

    #[test]
    #[ignore = "says how often the frame's own thread takes the pages' job, which hangs on how busy the machine is, run by hand with --ignored"]
    #[expect(clippy::print_stdout, reason = "what a run by hand is for")]
    fn the_frame_s_thread_leaves_the_pages_job() {
        let _alone = ALONE.lock().unwrap();
        OWN.get_or_init(|| Own { run_one, post });
        for helpers in [1, 3, 12] {
            let before = frames(1_000, helpers, game_wait);
            let now = frames(1_000, helpers, own_wait);
            println!(
                "{helpers} helpers, the pages' job on the frame's own thread in {before} of 1000 frames as the game does it and in {now} with the mod"
            );
        }
    }

    unsafe extern "system-unwind" fn post(group: usize, counted: usize, job: usize) {
        assert_eq!((group, counted, job), (5, address(&COUNTS_PAGES), 6));
        COUNTS_PAGES.fetch_add(1, Ordering::Relaxed);
    }

    fn address(number: &AtomicI32) -> usize {
        ptr::from_ref(number).expose_provenance()
    }

    #[test]
    fn a_wait_leaves_the_pages_job_for_a_while_and_ends() {
        let _alone = ALONE.lock().unwrap();
        OWN.get_or_init(|| Own { run_one, post });
        let pages = address(&COUNTS_PAGES);
        // SAFETY: a stand in for the game's function, which takes any numbers.
        unsafe { on_post(5, pages, 6) };
        assert_eq!(COUNTS_PAGES.load(Ordering::Relaxed), 2);
        assert_eq!(PAGES.load(Ordering::Relaxed), pages);
        let job = job(pages);
        let ring = [job.as_ptr().expose_provenance(); 5];
        let group = group(&ring, 0, 1);
        let start = Instant::now();
        // SAFETY: a group laid out as the game's, and a number that goes down.
        unsafe {
            on_wait(group.as_ptr().expose_provenance(), address(&WAITED_FOR));
        };
        assert!(start.elapsed() >= HELPERS_HAVE);
        assert_eq!(WAITED_FOR.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn the_next_job_is_told_by_what_counts_it() {
        let (pages, other) = (0x1234_5678_usize, 0x8765_4321_usize);
        let [first, second] = [job(other), job(pages)];
        let [first, second] = [&first, &second].map(|job| job.as_ptr().expose_provenance());
        // the last one lies behind the end
        let ring = [0, first, second, 0, second];
        let next = |head: usize, count: usize, pages: usize| {
            let group = group(&ring, head, count);
            // SAFETY: a group laid out as the game's, as far as it is looked at.
            unsafe { next_is(group.as_ptr().expose_provenance(), pages) }
        };
        assert!(!next(1, 2, pages));
        assert!(next(2, 1, pages));
        assert!(next(1, 2, other));
        // nothing in the queue, a slot never used and a place behind its end
        assert!(!next(2, 0, pages));
        assert!(!next(3, 1, pages));
        assert!(!next(4, 1, pages));
        // no job of the pages so far
        assert!(!next(2, 1, 0));
    }
}
