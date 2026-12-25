//! The game's question whether a pass of its texture streamer may load, at
//! each known build's own spot. As a pass comes due the game counts the loads
//! of any kind that are open, and unless there are none the pass only drops
//! textures (BUG-023). Here a feature says with how many open it may load all
//! the same. Nothing else in the exe asks for that count.

use std::sync::OnceLock;

use acevo_sys::game;

use crate::guard::guard;
use crate::patch::{Cave, Image, PatchError, code, redirect_call};

/// The game's count of the open loads of its loading threads.
type Count = unsafe extern "system-unwind" fn(jobs: usize) -> i32;

/// What a feature answers, on the thread that draws the game's frames, so it
/// answers at once.
#[derive(Clone, Copy, Debug)]
pub struct Policy {
    /// Whether the pass that comes due may load with so many loads open.
    pub may_load: fn(open: u32) -> bool,
}

struct Installed {
    count: Count,
    policy: Policy,
}

/// Set before any call reaches the mod.
static INSTALLED: OnceLock<Installed> = OnceLock::new();

/// Why the question is left as the game has it.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error("the game's exe was not found in the process")]
    NoImage,
    #[error("the exe's build stamp could not be read")]
    NoStamp,
    #[error("the exe's build stamp is {0:#010X}, not a build whose patch spots the mod knows")]
    OtherBuild(u32),
    #[error("the mod does not know where {0} asks whether its textures may load")]
    NotOnThisBuild(&'static str),
    #[error("the textures' loads are already looked after")]
    AlreadyInstalled,
    #[error(transparent)]
    Patch(#[from] PatchError),
}

/// Checks the build and every byte, then has `policy` say when a pass may
/// load.
pub fn install(policy: Policy) -> Result<(), InstallError> {
    // the first install changed the bytes checked below
    if INSTALLED.get().is_some() {
        return Err(InstallError::AlreadyInstalled);
    }
    let image = Image::main().ok_or(InstallError::NoImage)?;
    let stamp = image.stamp().ok_or(InstallError::NoStamp)?;
    let build = game::build(stamp).ok_or(InstallError::OtherBuild(stamp))?;
    let loads = build
        .texture_loads
        .as_ref()
        .ok_or(InstallError::NotOnThisBuild(build.name))?;
    let ask = &loads.ask;
    image.check(&[
        (ask.run, ask.bytes),
        (ask.thunk, &loads.thunk_bytes),
        (loads.count, &loads.count_bytes),
    ])?;
    let count = image.address(ask.thunk).ok_or(PatchError::OutOfReach)?;
    let installed = Installed {
        // SAFETY: the thunk goes to the game's count, whose bytes checked above take the jobs alone and answer in `eax`.
        count: unsafe { std::mem::transmute::<usize, Count>(count) },
        policy,
    };
    if INSTALLED.set(installed).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    let cave = Cave::reserve(image, code::JUMP_LEN)?;
    let ours: Count = on_count;
    cave.fill(&code::jump(ours as usize))?;
    let call = ask
        .run
        .checked_add(ask.call_at)
        .ok_or(PatchError::OutOfReach)?;
    redirect_call(image, call, ask.thunk, cave.address())?;
    Ok(())
}

/// The game asks how many loads are open, and takes any but none as a no.
unsafe extern "system-unwind" fn on_count(jobs: usize) -> i32 {
    let Some(installed) = INSTALLED.get() else {
        return 1;
    };
    // SAFETY: the game's own function with the argument the game passed.
    let open = unsafe { (installed.count)(jobs) };
    guard(open, || answer(installed.policy, open))
}

/// What the game is told in place of its count, none where the pass may load.
fn answer(policy: Policy, open: i32) -> i32 {
    match u32::try_from(open) {
        Ok(count) if (policy.may_load)(count) => 0,
        Ok(_) | Err(_) => open,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The game's count, where the stand in for its jobs is the count itself.
    unsafe extern "system-unwind" fn count(jobs: usize) -> i32 {
        i32::try_from(jobs).unwrap()
    }

    /// The count the feature fails on.
    const FAILS: u32 = 13;

    fn may_load(open: u32) -> bool {
        assert_ne!(open, FAILS, "the mod's own work failed");
        open <= 20
    }

    #[test]
    fn the_game_hears_of_no_open_load_where_the_feature_lets_the_pass_load() {
        let policy = Policy { may_load };
        assert!(INSTALLED.set(Installed { count, policy }).is_ok());
        assert!(matches!(
            install(policy),
            Err(InstallError::AlreadyInstalled)
        ));
        let cave = Cave::reserve(Image::main().unwrap(), code::JUMP_LEN).unwrap();
        let ours: Count = on_count;
        cave.fill(&code::jump(ours as usize)).unwrap();
        // SAFETY: the cave jumps to a function of this type and lives as long as the process.
        let through = unsafe { std::mem::transmute::<usize, Count>(cave.address()) };

        for (open, heard) in [(0, 0), (1, 0), (20, 0), (21, 21), (5_395, 5_395)] {
            // SAFETY: the stand in reads nothing behind its argument.
            assert_eq!(unsafe { through(open) }, heard, "with {open} open");
        }
        // the mod's own failure leaves the game its own answer
        // SAFETY: as above.
        assert_eq!(unsafe { through(13) }, 13);
        // a count below none is no count, and the game takes it as a no
        assert_eq!(answer(policy, -1), -1);
    }
}
