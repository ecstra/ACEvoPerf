//! What happens around each step of the remaking, apart from the patching
//! that brings the game's calls here.

use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

use acevo_sys::game::layout;

use crate::guard::guard;
use crate::process;

/// The game's functions may throw, so an exception of theirs passes through
/// the mod's frames to the handler the game has for it.
pub(super) type Builds = unsafe extern "system-unwind" fn(usize, usize, usize) -> usize;
pub(super) type Answers = unsafe extern "system-unwind" fn(usize) -> i64;

/// What the remainder reads as where it could not be asked for, the game's
/// own answer for a budget it could not read.
const UNREAD: i64 = -1;

/// The game's own functions behind the calls.
pub(super) struct Game {
    pub(super) build: Builds,
    pub(super) remainder: Answers,
}

/// What a feature does with the remaking. All of it runs on the game's
/// thread, so it answers at once.
#[derive(Clone, Copy)]
pub struct Policy {
    /// Told before each renderer is built, the first at startup and one more
    /// at every graphics change, with the remainder the game would size its
    /// pools from now, in MB. An old renderer still counts as in use then.
    pub renderer_comes: fn(i64),
    /// Answers the remainder the game sizes a pool from, given its own.
    pub remainder: fn(i64) -> i64,
    /// Told once after each renderer, when it has drawn for a while and the
    /// old one is gone, with the remainder then.
    pub settled: fn(i64),
}

/// The frames after which a renderer has settled. The game keeps what it
/// frees for three, and the newest one's last pieces come within half a
/// second.
const SETTLING: u32 = 60;

/// One remaking after the other, all on the game's thread.
pub(super) struct Flow {
    game: Game,
    policy: Policy,
    /// The streaming object of the newest renderer.
    streaming: AtomicUsize,
    /// The frames until that one has settled, 0 where it has.
    frames_left: AtomicU32,
}

impl Flow {
    pub(super) const fn new(game: Game, policy: Policy) -> Flow {
        Flow {
            game,
            policy,
            streaming: AtomicUsize::new(0),
            frames_left: AtomicU32::new(0),
        }
    }

    /// The game has drawn a frame.
    pub(super) fn frame_end(&self) {
        let left = self.frames_left.load(Ordering::Relaxed);
        if left == 0 {
            return;
        }
        self.frames_left.store(left - 1, Ordering::Relaxed);
        if left == 1 {
            let remainder = self.read_remainder(self.streaming.load(Ordering::Relaxed));
            guard((), || (self.policy.settled)(remainder));
        }
    }

    /// The game builds a renderer, the first one or the next.
    pub(super) fn build(&self, memory: usize, core: usize, settings: usize) -> usize {
        let streaming = guard(None, || streaming_of(core)).unwrap_or_default();
        let remainder = self.read_remainder(streaming);
        guard((), || (self.policy.renderer_comes)(remainder));
        self.streaming.store(streaming, Ordering::Relaxed);
        self.frames_left.store(SETTLING, Ordering::Relaxed);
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

    fn renderer_comes(remainder: i64) {
        ran(format!("a renderer comes at {remainder}"));
    }

    fn settled(remainder: i64) {
        ran(format!("settled at {remainder}"));
    }

    fn flow() -> Flow {
        flow_with(Policy {
            renderer_comes,
            remainder: |own| own + 766,
            settled,
        })
    }

    fn flow_with(policy: Policy) -> Flow {
        Flow::new(Game { build, remainder }, policy)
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
    fn each_renderer_is_announced_with_the_remainder_before_it() {
        let flow = flow();
        let core = core_with(0x5000);
        let core = core.as_ptr().addr();
        REMAINDERS.set(vec![4012, 2459]);
        assert_eq!(flow.build(0x2000, core, 0x3000), 0x2000);
        assert_eq!(flow.build(0x2100, core, 0x3100), 0x2100);
        assert_eq!(
            all_that_ran(),
            [
                "remainder of 0x5000 is 4012",
                "a renderer comes at 4012",
                "build 0x2000 with 0x3000",
                "remainder of 0x5000 is 2459",
                "a renderer comes at 2459",
                "build 0x2100 with 0x3100",
            ]
        );
    }

    #[test]
    fn an_object_that_cannot_be_read_still_builds_its_renderer() {
        let flow = flow();
        assert_eq!(flow.build(0x2000, 0x10, 0x3000), 0x2000);
        assert_eq!(
            all_that_ran(),
            ["a renderer comes at -1", "build 0x2000 with 0x3000"]
        );
    }

    #[test]
    fn each_renderer_settles_once_after_its_frames() {
        let flow = flow();
        // frames of the menu's loading screen, before any renderer is known
        for _ in 0..SETTLING * 2 {
            flow.frame_end();
        }
        assert_eq!(all_that_ran(), [""; 0]);
        let core = core_with(0x5000);
        for (before, after) in [(4012, 3056), (2459, 1700)] {
            REMAINDERS.set(vec![before, after]);
            flow.build(0x2000, core.as_ptr().addr(), 0x3000);
            all_that_ran();
            for _ in 1..SETTLING {
                flow.frame_end();
            }
            assert_eq!(all_that_ran(), [""; 0]);
            for _ in 0..SETTLING * 3 {
                flow.frame_end();
            }
            assert_eq!(
                all_that_ran(),
                [
                    format!("remainder of 0x5000 is {after}"),
                    format!("settled at {after}"),
                ]
            );
        }
    }

    #[test]
    fn a_renderer_that_comes_before_the_last_one_settled_starts_the_wait_over() {
        let flow = flow();
        let core = core_with(0x5000);
        REMAINDERS.set(vec![4012, 2459, 1700]);
        flow.build(0x2000, core.as_ptr().addr(), 0x3000);
        for _ in 1..SETTLING {
            flow.frame_end();
        }
        flow.build(0x2000, core.as_ptr().addr(), 0x3000);
        all_that_ran();
        for _ in 1..SETTLING {
            flow.frame_end();
        }
        assert_eq!(all_that_ran(), [""; 0]);
        flow.frame_end();
        assert_eq!(
            all_that_ran(),
            ["remainder of 0x5000 is 1700", "settled at 1700"]
        );
    }

    #[test]
    fn a_policy_that_panics_as_a_renderer_settles_leaves_the_frame_alone() {
        let flow = flow_with(Policy {
            renderer_comes,
            remainder: |own| own,
            settled: |_| panic!("the feature failed"),
        });
        let core = core_with(0x5000);
        REMAINDERS.set(vec![4012, 3056]);
        flow.build(0x2000, core.as_ptr().addr(), 0x3000);
        for _ in 0..SETTLING * 2 {
            flow.frame_end();
        }
        assert_eq!(
            all_that_ran().last().unwrap(),
            "remainder of 0x5000 is 3056"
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
            settled: |_| panic!("the feature failed"),
        });
        let core = core_with(0x5000);
        REMAINDERS.set(vec![2031, 2031]);
        assert_eq!(flow.remainder(0x5000), 2031);
        assert_eq!(flow.build(0x2000, core.as_ptr().addr(), 0x3000), 0x2000);
    }
}
