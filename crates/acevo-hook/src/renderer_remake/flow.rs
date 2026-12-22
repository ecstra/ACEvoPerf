//! What happens around each step of the remaking, apart from the patching
//! that brings the game's calls here.

use std::sync::atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering};

use acevo_sys::game::layout;

use crate::guard::guard;
use crate::process;

/// The game's functions may throw, so an exception of theirs passes through
/// the mod's frames to the handler the game has for it.
pub(super) type TakesOne = unsafe extern "system-unwind" fn(usize);
pub(super) type Builds = unsafe extern "system-unwind" fn(usize, usize, usize) -> usize;
pub(super) type Answers = unsafe extern "system-unwind" fn(usize) -> i64;

/// What the remainder reads as where it could not be asked for, the game's
/// own answer for a budget it could not read.
const UNREAD: i64 = -1;

/// The game's own functions behind the calls.
pub(super) struct Game {
    pub(super) empty_queue: TakesOne,
    pub(super) destroy: TakesOne,
    pub(super) build: Builds,
    pub(super) remainder: Answers,
}

/// A renderer about to be built, with nothing of an old one left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Coming {
    /// The remainder the game would size its pools from now, in MB.
    pub remainder: i64,
    /// Where an old renderer was destroyed for this one, the remainder
    /// while its memory still sat in the queue.
    pub before_freeing: Option<i64>,
}

/// What a feature does with the remaking. Both run on the game's thread, so
/// they answer at once.
#[derive(Clone, Copy)]
pub struct Policy {
    /// Told before each renderer is built.
    pub renderer_comes: fn(Coming),
    /// Answers the remainder the game sizes a pool from, given its own.
    pub remainder: fn(i64) -> i64,
}

/// One remaking after the other, all on the game's thread.
pub(super) struct Flow {
    game: Game,
    policy: Policy,
    /// The queue of memory to free, as the game last emptied it.
    queue: AtomicUsize,
    /// The streaming object, as the last renderer was built from it.
    streaming: AtomicUsize,
    old_destroyed: AtomicBool,
    before_freeing: AtomicI64,
}

impl Flow {
    pub(super) fn new(game: Game, policy: Policy) -> Flow {
        Flow {
            game,
            policy,
            queue: AtomicUsize::new(0),
            streaming: AtomicUsize::new(0),
            old_destroyed: AtomicBool::new(false),
            before_freeing: AtomicI64::new(UNREAD),
        }
    }

    /// The game empties its queue before it destroys the old renderer.
    pub(super) fn free_queue(&self, queue: usize) {
        self.queue.store(queue, Ordering::Relaxed);
        // SAFETY: the game's own function with the argument the game passed.
        unsafe { (self.game.empty_queue)(queue) };
    }

    /// The game destroys the old renderer, whose memory goes into the queue,
    /// so the queue is emptied again. The GPU is done with it all, since the
    /// game waited for that before it emptied the queue the first time.
    pub(super) fn destroy(&self, renderer: usize) {
        // SAFETY: the game's own function with the argument the game passed.
        unsafe { (self.game.destroy)(renderer) };
        self.before_freeing.store(
            self.read_remainder(self.streaming.load(Ordering::Relaxed)),
            Ordering::Relaxed,
        );
        self.old_destroyed.store(true, Ordering::Relaxed);
        let queue = self.queue.load(Ordering::Relaxed);
        if queue != 0 {
            // SAFETY: the queue the game emptied through the same function a moment ago, on this thread and with nothing given to the GPU since.
            unsafe { (self.game.empty_queue)(queue) };
        }
    }

    /// The game builds a renderer, the first one or the next.
    pub(super) fn build(&self, memory: usize, core: usize, settings: usize) -> usize {
        let streaming = guard(None, || streaming_of(core)).unwrap_or_default();
        self.streaming.store(streaming, Ordering::Relaxed);
        let coming = Coming {
            remainder: self.read_remainder(streaming),
            before_freeing: self
                .old_destroyed
                .swap(false, Ordering::Relaxed)
                .then(|| self.before_freeing.load(Ordering::Relaxed)),
        };
        guard((), || (self.policy.renderer_comes)(coming));
        // SAFETY: the game's own function with the arguments the game passed.
        unsafe { (self.game.build)(memory, core, settings) }
    }

    /// The game asks for the remainder to size a pool from.
    pub(super) fn remainder(&self, streaming: usize) -> i64 {
        // SAFETY: the game's own function with the argument the game passed.
        let own = unsafe { (self.game.remainder)(streaming) };
        guard(own, || (self.policy.remainder)(own))
    }

    fn read_remainder(&self, streaming: usize) -> i64 {
        if streaming == 0 {
            return UNREAD;
        }
        // SAFETY: the streaming object the game builds its renderers from, which outlives them all.
        unsafe { (self.game.remainder)(streaming) }
    }
}

/// The streaming object behind the object a renderer is built from.
fn streaming_of(core: usize) -> Option<usize> {
    let mut pointer = [0; size_of::<usize>()];
    process::read_memory(core.checked_add(layout::RENDERER_STREAMING)?, &mut pointer)
        .then(|| usize::from_le_bytes(pointer))
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    thread_local! {
        /// What ran, in order, each test on a thread of its own.
        static RAN: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
        /// The remainders the stand-in for the game answers, one per ask.
        static REMAINDERS: RefCell<Vec<i64>> = const { RefCell::new(Vec::new()) };
    }

    fn ran(what: String) {
        RAN.with_borrow_mut(|all| all.push(what));
    }

    unsafe extern "system-unwind" fn empty_queue(queue: usize) {
        ran(format!("empty {queue:#x}"));
    }
    unsafe extern "system-unwind" fn destroy(renderer: usize) {
        ran(format!("destroy {renderer:#x}"));
    }
    unsafe extern "system-unwind" fn build(memory: usize, core: usize, settings: usize) -> usize {
        assert_ne!(core, 0);
        ran(format!("build {memory:#x} with {settings:#x}"));
        memory
    }
    unsafe extern "system-unwind" fn remainder(streaming: usize) -> i64 {
        let answer = REMAINDERS.with_borrow_mut(|all| all.remove(0));
        ran(format!("remainder of {streaming:#x} is {answer}"));
        answer
    }

    fn renderer_comes(coming: Coming) {
        ran(format!("{coming:?}"));
    }

    fn flow() -> Flow {
        flow_with(Policy {
            renderer_comes,
            remainder: |own| own + 766,
        })
    }

    fn flow_with(policy: Policy) -> Flow {
        let game = Game {
            empty_queue,
            destroy,
            build,
            remainder,
        };
        Flow::new(game, policy)
    }

    /// The object a renderer is built from, with its streaming object.
    fn core_with(streaming: usize) -> Vec<u8> {
        let mut core = vec![0; layout::RENDERER_STREAMING + 8];
        core[layout::RENDERER_STREAMING..].copy_from_slice(&streaming.to_le_bytes());
        core
    }

    fn all_that_ran() -> Vec<String> {
        RAN.with_borrow_mut(std::mem::take)
    }

    #[test]
    fn the_first_renderer_is_announced_with_nothing_loaded() {
        let flow = flow();
        let core = core_with(0x5000);
        REMAINDERS.set(vec![3719]);
        flow.free_queue(0x1050);
        assert_eq!(flow.build(0x2000, core.as_ptr().addr(), 0x3000), 0x2000);
        assert_eq!(
            all_that_ran(),
            [
                "empty 0x1050",
                "remainder of 0x5000 is 3719",
                "Coming { remainder: 3719, before_freeing: None }",
                "build 0x2000 with 0x3000",
            ]
        );
    }

    #[test]
    fn a_change_empties_the_queue_again_once_the_old_renderer_is_in_it() {
        let flow = flow();
        let core = core_with(0x5000);
        let core = core.as_ptr().addr();
        REMAINDERS.set(vec![3719, 2031, 2953]);
        flow.free_queue(0x1050);
        flow.build(0x2000, core, 0x3000);
        all_that_ran();
        flow.free_queue(0x1050);
        flow.destroy(0x2000);
        flow.build(0x2100, core, 0x3000);
        assert_eq!(
            all_that_ran(),
            [
                "empty 0x1050",
                "destroy 0x2000",
                "remainder of 0x5000 is 2031",
                "empty 0x1050",
                "remainder of 0x5000 is 2953",
                "Coming { remainder: 2953, before_freeing: Some(2031) }",
                "build 0x2100 with 0x3000",
            ]
        );
    }

    #[test]
    fn an_old_renderer_counts_for_the_next_one_built_and_no_other() {
        let flow = flow();
        let core = core_with(0x5000);
        let core = core.as_ptr().addr();
        REMAINDERS.set(vec![1, 2, 3]);
        flow.destroy(0x2000);
        flow.build(0x2100, core, 0x3000);
        flow.build(0x2200, core, 0x3000);
        assert_eq!(
            all_that_ran(),
            [
                "destroy 0x2000",
                "remainder of 0x5000 is 1",
                "Coming { remainder: 1, before_freeing: Some(-1) }",
                "build 0x2100 with 0x3000",
                "remainder of 0x5000 is 2",
                "Coming { remainder: 2, before_freeing: None }",
                "build 0x2200 with 0x3000",
            ]
        );
    }

    #[test]
    fn an_object_that_cannot_be_read_still_builds_its_renderer() {
        let flow = flow();
        assert_eq!(flow.build(0x2000, 0x10, 0x3000), 0x2000);
        assert_eq!(
            all_that_ran(),
            [
                "Coming { remainder: -1, before_freeing: None }",
                "build 0x2000 with 0x3000",
            ]
        );
    }

    #[test]
    fn the_remainder_the_game_gets_is_the_policy_s() {
        REMAINDERS.set(vec![2031]);
        assert_eq!(flow().remainder(0x5000), 2797);
        assert_eq!(all_that_ran(), ["remainder of 0x5000 is 2031"]);
    }

    #[test]
    fn a_policy_that_panics_leaves_the_game_its_own_way() {
        let flow = flow_with(Policy {
            renderer_comes: |_| panic!("the feature failed"),
            remainder: |_| panic!("the feature failed"),
        });
        let core = core_with(0x5000);
        REMAINDERS.set(vec![2031, 2031]);
        assert_eq!(flow.remainder(0x5000), 2031);
        assert_eq!(flow.build(0x2000, core.as_ptr().addr(), 0x3000), 0x2000);
    }
}
