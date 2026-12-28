//! The game's question whether a pass of its texture streamer may load, at
//! each known build's own spot. As a pass comes due the game counts the loads
//! of any kind that are open, and unless there are none the pass only drops
//! textures. Here a feature says with how many open it may load all
//! the same. Nothing else in the exe asks for that count.
//!
//! The question comes at the start of every pass, on the thread that also
//! reads how long after its end the next one is due. So this is where that
//! time becomes the feature's.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use acevo_sys::game::{self, layout};

use crate::guard::guard;
use crate::patch::{Cave, Image, PatchError, code, redirect_call};

/// The game's count of the open loads of its loading threads.
type Count = unsafe extern "system-unwind" fn(jobs: usize) -> i32;

/// The mod's answer in its place, with the streamer that asks.
type Asked = unsafe extern "system-unwind" fn(jobs: usize, streamer: usize) -> i32;

/// What a feature answers, on the thread that draws the game's frames, so it
/// answers at once.
#[derive(Clone, Copy, Debug)]
pub struct Policy {
    /// Whether the pass that comes due may load with so many loads open.
    pub may_load: fn(open: u32) -> bool,
    /// How many milliseconds after the end of a pass the next one is due.
    pub every: u32,
}

struct Installed {
    count: Count,
    policy: Policy,
    /// The game's own time between two passes, in milliseconds.
    own: u32,
}

/// Set before any call reaches the mod.
static INSTALLED: OnceLock<Installed> = OnceLock::new();

/// Whether the passes come as often as the game has them, for now.
static RESTING: AtomicBool = AtomicBool::new(false);

/// Has the passes come as often as the game has them, or as the feature says
/// again. It holds from the end of the next pass on.
pub fn rest(resting: bool) {
    RESTING.store(resting, Ordering::Relaxed);
}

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
    let [ended, called_off] = loads.reads;
    image.check(&[
        (ask.run, ask.bytes),
        (ask.thunk, &loads.thunk_bytes),
        (loads.count, &loads.count_bytes),
        (loads.set, &loads.set_bytes),
        ended,
        called_off,
    ])?;
    let count = image.address(ask.thunk).ok_or(PatchError::OutOfReach)?;
    let installed = Installed {
        // SAFETY: the thunk goes to the game's count, whose bytes checked above take the jobs alone and answer in `eax`.
        count: unsafe { std::mem::transmute::<usize, Count>(count) },
        policy,
        own: loads.every,
    };
    if INSTALLED.set(installed).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    let ours: Asked = on_count;
    let code = stub(ours as usize);
    let cave = Cave::reserve(image, code.len())?;
    cave.fill(&code)?;
    let call = ask
        .run
        .checked_add(ask.call_at)
        .ok_or(PatchError::OutOfReach)?;
    redirect_call(image, call, ask.thunk, cave.address())?;
    Ok(())
}

/// Goes on to the mod's answer at `answer` with the streamer as the second
/// argument, which the game's own count does not take. The game keeps it in a
/// register over the call. The stack stays as it is, so there is nothing to
/// unwind.
fn stub(answer: usize) -> Vec<u8> {
    const STREAMER: [u8; 3] = [0x48, 0x89, 0xF2]; // mov rdx, rsi
    STREAMER.into_iter().chain(code::jump(answer)).collect()
}

/// The game asks how many loads are open, and takes any but none as a no.
unsafe extern "system-unwind" fn on_count(jobs: usize, streamer: usize) -> i32 {
    let Some(installed) = INSTALLED.get() else {
        return 1;
    };
    // SAFETY: the game's own function with the argument the game passed.
    let open = unsafe { (installed.count)(jobs) };
    guard(open, || {
        if let Some(every) = streamer.checked_add(layout::STREAMER_EVERY) {
            // SAFETY: the game's own streamer, which asks right now and whose thread is the only one that reads this number, and the bytes checked before the patch show it there.
            let every = unsafe { AtomicU32::from_ptr(every as *mut u32) };
            set_time(every, installed, RESTING.load(Ordering::Relaxed));
        }
        answer(installed.policy, open)
    })
}

/// Puts the time until the next pass where the game keeps it. A time that is
/// neither the game's own nor the feature's stays.
fn set_time(every: &AtomicU32, installed: &Installed, resting: bool) {
    let (own, ours) = (installed.own, installed.policy.every);
    let wanted = if resting { own } else { ours };
    let held = every.load(Ordering::Relaxed);
    if held != wanted && (held == own || held == ours) {
        every.store(wanted, Ordering::Relaxed);
    }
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
    use std::arch::asm;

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

    /// Made up times, so that nothing here holds for the real ones alone.
    const POLICY: Policy = Policy {
        may_load,
        every: 70,
    };
    const OWN: u32 = 900;

    /// A made up streamer of the game with this time between two passes.
    fn streamer(every: u32) -> Vec<u32> {
        let mut streamer = vec![0; layout::STREAMER_EVERY / 4 + 1];
        streamer[layout::STREAMER_EVERY / 4] = every;
        streamer
    }

    /// Asks through the mod's code as the game does, with the streamer in
    /// the register it keeps it in.
    fn asked(through: usize, open: usize, streamer: &mut [u32]) -> i32 {
        let heard: i32;
        // SAFETY: the code at `through` ends in a function of the system's own calling convention, which gets the room it may write its arguments to and keeps all registers not named here.
        unsafe {
            asm!(
                "sub rsp, 32",
                "call {through}",
                "add rsp, 32",
                through = in(reg) through,
                in("rcx") open,
                in("rsi") streamer.as_mut_ptr(),
                lateout("eax") heard,
                clobber_abi("system"),
            );
        }
        heard
    }

    #[test]
    fn the_game_hears_of_no_open_load_and_looks_again_when_the_feature_says() {
        let installed = Installed {
            count,
            policy: POLICY,
            own: OWN,
        };
        assert!(INSTALLED.set(installed).is_ok());
        assert!(matches!(
            install(POLICY),
            Err(InstallError::AlreadyInstalled)
        ));
        let ours: Asked = on_count;
        let code = stub(ours as usize);
        let cave = Cave::reserve(Image::main().unwrap(), code.len()).unwrap();
        cave.fill(&code).unwrap();
        let through = cave.address();

        for (open, heard) in [(0, 0), (1, 0), (20, 0), (21, 21), (5_395, 5_395)] {
            let mut streamer = streamer(OWN);
            assert_eq!(asked(through, open, &mut streamer), heard, "with {open}");
            assert_eq!(streamer.last(), Some(&70), "with {open} open");
        }
        // the mod's own failure leaves the game its own answer
        assert_eq!(asked(through, 13, &mut streamer(OWN)), 13);
        // a count below none is no count, and the game takes it as a no
        assert_eq!(answer(POLICY, -1), -1);

        // at rest the game gets its own time back, and after it the feature's
        let mut looked_after = streamer(70);
        rest(true);
        asked(through, 0, &mut looked_after);
        assert_eq!(looked_after.last(), Some(&OWN));
        asked(through, 0, &mut looked_after);
        assert_eq!(looked_after.last(), Some(&OWN));
        rest(false);
        asked(through, 0, &mut looked_after);
        assert_eq!(looked_after.last(), Some(&70));
        // a time that is neither is somebody else's
        let mut other = streamer(400);
        asked(through, 0, &mut other);
        assert_eq!(other.last(), Some(&400));
        // and nothing else in the streamer is touched
        assert!(looked_after.iter().rev().skip(1).all(|&word| word == 0));
    }
}
