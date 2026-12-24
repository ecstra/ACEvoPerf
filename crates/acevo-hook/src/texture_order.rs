//! The order the game's texture streamer serves its textures in, at each
//! known build's own spots. About once a second a pass gathers every level
//! its textures want, sorts these asks by a rank and grants them from the
//! first on until its room is used up. Here a feature ranks them right before
//! the game sorts them, and the tiles of textures that ask for nothing are
//! no longer granted to others.

mod pass;
mod stub;

use std::slice;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use acevo_sys::game::{self, TextureOrder};

use crate::guard::guard;
use crate::patch::{Cave, Image, PatchError, code, overwrite, redirect_call};
use crate::process::read_pointer;

use pass::{Ask, Hidden};
pub use pass::{Asked, Pass, Sight};

/// The most asks a pass is ordered for, far above what the game has.
const MOST_ASKS: usize = 0x1_0000;

/// The game's own sorting of a pass's asks by a rule.
type Sort =
    unsafe extern "system-unwind" fn(first: *mut Ask, last: *mut Ask, count: isize, rule: usize);

/// What a feature does with each pass, on one of the game's loading threads.
#[derive(Clone, Copy, Debug)]
pub struct Policy {
    /// The rank of every ask, in their order. The highest is served first,
    /// and of equal ranks the coarser level.
    pub order: fn(&Pass) -> Vec<u16>,
    /// Told how long a pass took the mod.
    pub took: fn(Duration),
    /// Told of a pass that did not read as the mod knows it, which so keeps
    /// the game's own ranks.
    pub unread: fn(),
    /// Told the path of each texture once, and answers whether nobody sees
    /// it at its finest where it belongs to the player's own car.
    pub hidden: fn(&str) -> bool,
}

struct Installed {
    sort: Sort,
    /// The rule the game sorts by.
    rule: usize,
    policy: Policy,
    /// One pass runs at a time, so no pass waits for another here.
    hidden: Mutex<Hidden>,
}

/// Set before any call reaches the mod.
static INSTALLED: OnceLock<Installed> = OnceLock::new();

/// The tiles of the textures that ask for nothing in the pass under way,
/// which a stub takes off the room the pass grants from. The pass sorts its
/// asks and then counts its room on one thread.
static HELD: AtomicU32 = AtomicU32::new(0);

/// Why the order is left as the game has it.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error("the game's exe was not found in the process")]
    NoImage,
    #[error("the exe's build stamp could not be read")]
    NoStamp,
    #[error("the exe's build stamp is {0:#010X}, not a build whose patch spots the mod knows")]
    OtherBuild(u32),
    #[error("the mod does not know where {0} sorts what its textures ask for")]
    NotOnThisBuild(&'static str),
    #[error("the textures' order is already set")]
    AlreadyInstalled,
    #[error(transparent)]
    Patch(#[from] PatchError),
}

/// Checks the build and every byte, then has `policy` rank each pass's asks.
pub fn install(policy: Policy) -> Result<(), InstallError> {
    // the first install changed the bytes checked below
    if INSTALLED.get().is_some() {
        return Err(InstallError::AlreadyInstalled);
    }
    let image = Image::main().ok_or(InstallError::NoImage)?;
    let stamp = image.stamp().ok_or(InstallError::NoStamp)?;
    let build = game::build(stamp).ok_or(InstallError::OtherBuild(stamp))?;
    let order = build
        .texture_order
        .as_ref()
        .ok_or(InstallError::NotOnThisBuild(build.name))?;
    image.check(&[
        (order.sort.run, order.sort.bytes),
        (order.rule, &order.rule_bytes),
        (order.before, &order.before_bytes),
        (order.room, order.room_bytes),
    ])?;
    let sort = image
        .address(order.sort.thunk)
        .ok_or(PatchError::OutOfReach)?;
    let installed = Installed {
        // SAFETY: the thunk goes to the game's function that sorts the asks, and the bytes checked before its call show all four arguments.
        sort: unsafe { std::mem::transmute::<usize, Sort>(sort) },
        rule: image.address(order.rule).ok_or(PatchError::OutOfReach)?,
        policy,
        hidden: Mutex::new(Hidden::new(policy.hidden)),
    };
    if INSTALLED.set(installed).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    take_room(image, order)?;
    let ours: Sort = on_sort;
    let code = stub::stub(ours as usize);
    let cave = Cave::reserve(image, code.len())?;
    cave.fill(&code)?;
    let call = order
        .sort
        .run
        .checked_add(order.sort.call_at)
        .ok_or(PatchError::OutOfReach)?;
    redirect_call(image, call, order.sort.thunk, cave.address())?;
    Ok(())
}

/// Puts a call to the room's stub in the place of the instruction that notes
/// the room, which is two bytes longer.
fn take_room(image: Image, order: &TextureOrder) -> Result<(), PatchError> {
    let note = order
        .room
        .checked_add(order.room_note_at)
        .ok_or(PatchError::OutOfReach)?;
    let own = order
        .room_bytes
        .get(order.room_note_at..)
        .and_then(|bytes| bytes.first_chunk::<7>())
        .ok_or(PatchError::BytesDiffer { rva: note })?;
    let code = stub::room(*own, HELD.as_ptr().addr());
    let cave = Cave::reserve(image, code.len())?;
    cave.fill(&code)?;
    let site = image.address(note).ok_or(PatchError::OutOfReach)?;
    let call = code::call(site, cave.address()).ok_or(PatchError::OutOfReach)?;
    let two_byte_nop = [0x66, 0x90];
    overwrite(image, note, own, &[&call[..], &two_byte_nop].concat())
}

/// The game is about to sort a pass's asks. The stub puts the streamer in
/// the place of the rule.
unsafe extern "system-unwind" fn on_sort(
    first: *mut Ask,
    last: *mut Ask,
    count: isize,
    streamer: usize,
) {
    let Some(installed) = INSTALLED.get() else {
        return;
    };
    let held = guard(None, || {
        let asks = usize::try_from(count).ok().filter(|&count| {
            (1..=MOST_ASKS).contains(&count)
                && first.is_aligned()
                && first.wrapping_add(count) == last
                && read_pointer(streamer.wrapping_add(game::layout::STREAMER_ASKS))
                    == Some(first.addr())
        })?;
        // SAFETY: the game's own list, whose start, end and count agree, which this thread alone holds until its pass has granted from it.
        let asks = unsafe { slice::from_raw_parts_mut(first, asks) };
        Some(rank(streamer, asks, installed))
    });
    HELD.store(held.unwrap_or(0), Ordering::Relaxed);
    // SAFETY: the game's own function with the arguments the game passed, the rule put back in its place.
    unsafe { (installed.sort)(first, last, count, installed.rule) };
}

/// Ranks a pass's asks and answers the tiles its room goes without.
fn rank(streamer: usize, asks: &mut [Ask], installed: &Installed) -> u32 {
    let started = Instant::now();
    let policy = &installed.policy;
    let pass = {
        let mut hidden = installed
            .hidden
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        pass::read(streamer, asks, &mut hidden)
    };
    let Some(pass) = pass else {
        (policy.unread)();
        return 0;
    };
    pass::set_ranks(asks, &(policy.order)(&pass));
    (policy.took)(started.elapsed());
    pass.held
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::sync::atomic::AtomicBool;

    use super::pass::tests::{Game, ROAD, ask, put};
    use super::*;

    /// What the stand in for the game's sorting was handed.
    static SORTED: Mutex<Vec<(Vec<Ask>, usize)>> = Mutex::new(Vec::new());
    static UNREAD: AtomicBool = AtomicBool::new(false);

    const RULE: usize = 0x1A_ED0D;

    unsafe extern "system-unwind" fn sort(
        first: *mut Ask,
        last: *mut Ask,
        count: isize,
        rule: usize,
    ) {
        let count = usize::try_from(count).unwrap();
        assert_eq!(first.wrapping_add(count), last);
        // SAFETY: the test's own list, whose count the caller names.
        let asks = unsafe { slice::from_raw_parts(first, count) };
        SORTED.lock().unwrap().push((asks.to_vec(), rule));
    }

    fn sorted(asks: &mut [Ask], streamer: &[u8]) -> (Vec<Ask>, usize) {
        let range = asks.as_mut_ptr_range();
        let count = isize::try_from(asks.len()).unwrap();
        // SAFETY: the list lives for the call, and the stand in only reads it.
        unsafe { on_sort(range.start, range.end, count, streamer.as_ptr().addr()) };
        SORTED.lock().unwrap().pop().unwrap()
    }

    #[test]
    fn the_game_sorts_the_mod_s_ranks_by_its_own_rule() {
        let policy = Policy {
            order: |pass| (0..).take(pass.asks.len()).collect(),
            took: |_| (),
            unread: || UNREAD.store(true, Ordering::SeqCst),
            hidden: |_| false,
        };
        let installed = Installed {
            sort,
            rule: RULE,
            policy,
            hidden: Mutex::new(Hidden::new(policy.hidden)),
        };
        assert!(INSTALLED.set(installed).is_ok());

        // the second road asks for nothing and holds four tiles
        let mut game = Game::new(&[ROAD, ROAD], &[3, 3], &[22, 22]);
        let mut asks = [ask(0xA0, 35_000, 0), ask(0xA0, 34_850, 1)];
        let at = asks.as_ptr().addr().to_le_bytes();
        put(&mut game.streamer, game::layout::STREAMER_ASKS, at);
        let ranked = vec![ask(0xA0, 0, 0), ask(0xA0, 1, 1)];
        assert_eq!(sorted(&mut asks, &game.streamer), (ranked, RULE));
        assert_eq!(HELD.load(Ordering::SeqCst), 4);
        assert!(!UNREAD.load(Ordering::SeqCst));

        // an ask the streamer has no texture for leaves the pass as it is
        let mut asks = [ask(0xB7, 9, 0)];
        let at = asks.as_ptr().addr().to_le_bytes();
        put(&mut game.streamer, game::layout::STREAMER_ASKS, at);
        let same = asks.to_vec();
        assert_eq!(sorted(&mut asks, &game.streamer), (same, RULE));
        assert_eq!(HELD.load(Ordering::SeqCst), 0);
        assert!(UNREAD.swap(false, Ordering::SeqCst));

        // and so does a list that is none of the streamer's
        let mut asks = [ask(0xA0, 9, 0)];
        let same = asks.to_vec();
        assert_eq!(sorted(&mut asks, &game.streamer), (same, RULE));
        assert!(!UNREAD.load(Ordering::SeqCst));
    }
}
