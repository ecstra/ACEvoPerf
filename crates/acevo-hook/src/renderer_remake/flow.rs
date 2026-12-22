//! What happens around each step of the remaking, apart from the patching
//! that brings the game's calls here.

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

/// What a feature does with the remaking. Both run on the game's thread, so
/// they answer at once.
#[derive(Clone, Copy)]
pub struct Policy {
    /// Told before each renderer is built, the first at startup and one more
    /// at every graphics change, with the remainder the game would size its
    /// pools from now, in MB. An old renderer still counts as in use then.
    pub renderer_comes: fn(i64),
    /// Answers the remainder the game sizes a pool from, given its own.
    pub remainder: fn(i64) -> i64,
}

/// One remaking after the other, all on the game's thread.
pub(super) struct Flow {
    game: Game,
    policy: Policy,
}

impl Flow {
    pub(super) const fn new(game: Game, policy: Policy) -> Flow {
        Flow { game, policy }
    }

    /// The game builds a renderer, the first one or the next.
    pub(super) fn build(&self, memory: usize, core: usize, settings: usize) -> usize {
        let streaming = guard(None, || streaming_of(core)).unwrap_or_default();
        let remainder = self.read_remainder(streaming);
        guard((), || (self.policy.renderer_comes)(remainder));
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

    fn flow() -> Flow {
        flow_with(Policy {
            renderer_comes,
            remainder: |own| own + 766,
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
