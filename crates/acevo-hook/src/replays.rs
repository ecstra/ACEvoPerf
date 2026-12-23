//! The game's own replays, at each known build's own spots. The game records
//! every drive and saves one only where a mode has a button for it, which
//! free roam has not. Here a feature is told each frame what is recorded and
//! may have the game save it, through the function the game's button calls.

mod recording;

use std::sync::OnceLock;

use acevo_sys::game::{self, layout};

use crate::guard::guard;
use crate::patch::{Cave, Image, PatchError, code, redirect_call};
use crate::process;

pub use recording::Recording;

/// What a feature wants done with the recording.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wish {
    Nothing,
    /// The game saves what it recorded, under a name it makes up itself.
    Save,
    /// The game forgets a save it has not done yet.
    TakeBack,
}

/// What a feature wants, asked once a frame on the game's own thread, so it
/// answers at once.
pub type Policy = fn(&Recording) -> Wish;

/// The game's step of its platform object. It may throw, and an exception of
/// its own passes through the mod's frame to the game's handler.
type Step = unsafe extern "system-unwind" fn(platform: usize, frame: usize) -> usize;

/// The game's asking for a save.
type Save = unsafe extern "system-unwind" fn(platform: usize, name: *mut GameString);

/// A string as the game's C++ library lays it out. One of up to 15
/// characters lies in the object itself, so the game has nothing to free
/// when it is done with it.
#[repr(C)]
struct GameString {
    text: [u8; 16],
    length: u64,
    capacity: u64,
}

impl GameString {
    const EMPTY: GameString = GameString {
        text: [0; 16],
        length: 0,
        capacity: 15,
    };
}

struct Installed {
    step: Step,
    save: Save,
    policy: Policy,
}

/// Set before any call reaches the mod.
static INSTALLED: OnceLock<Installed> = OnceLock::new();

/// Why the game's replays are left alone.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error("the game's exe was not found in the process")]
    NoImage,
    #[error("the exe's build stamp could not be read")]
    NoStamp,
    #[error("the exe's build stamp is {0:#010X}, not a build whose patch spots the mod knows")]
    OtherBuild(u32),
    #[error("the mod does not know how {0} saves a replay")]
    NotOnThisBuild(&'static str),
    #[error("the replays are already watched")]
    AlreadyInstalled,
    #[error(transparent)]
    Patch(#[from] PatchError),
}

/// Checks the build and every byte, then asks `policy` once a frame.
pub fn install(policy: Policy) -> Result<(), InstallError> {
    let image = Image::main().ok_or(InstallError::NoImage)?;
    let stamp = image.stamp().ok_or(InstallError::NoStamp)?;
    let build = game::build(stamp).ok_or(InstallError::OtherBuild(stamp))?;
    let replays = build
        .replays
        .as_ref()
        .ok_or(InstallError::NotOnThisBuild(build.name))?;
    let spot = &replays.step;
    image.check(&[
        (spot.run, spot.bytes),
        (replays.save, &replays.save_bytes),
        (replays.asking, &replays.asking_bytes),
        (replays.length, &replays.length_bytes),
    ])?;
    let address = |rva| image.address(rva).ok_or(PatchError::OutOfReach);
    let step = address(spot.thunk)?;
    let save = address(replays.save)?;
    // SAFETY: the thunk goes to the step of the platform object, and the bytes checked around its call show the object in rcx and the frame in rdx.
    let step = unsafe { std::mem::transmute::<usize, Step>(step) };
    // SAFETY: the thunk goes to the function that asks for a save, which takes the platform object in rcx and the name in rdx, as the checked bytes behind it show.
    let save = unsafe { std::mem::transmute::<usize, Save>(save) };
    if INSTALLED.set(Installed { step, save, policy }).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    let cave = Cave::reserve(image, code::JUMP_LEN)?;
    let ours: Step = on_step;
    cave.fill(&code::jump(ours as usize))?;
    let call = spot
        .run
        .checked_add(spot.call_at)
        .ok_or(PatchError::OutOfReach)?;
    redirect_call(image, call, spot.thunk, cave.address())?;
    Ok(())
}

unsafe extern "system-unwind" fn on_step(platform: usize, frame: usize) -> usize {
    let Some(installed) = INSTALLED.get() else {
        return 0;
    };
    match guard(Wish::Nothing, || {
        (installed.policy)(&Recording::read(platform))
    }) {
        Wish::Nothing => {}
        Wish::Save => {
            let mut name = GameString::EMPTY;
            // SAFETY: the game's own function with the platform object it is stepping on this thread, as its button's handler calls it, and a name that outlives the call.
            unsafe { (installed.save)(platform, &raw mut name) };
        }
        Wish::TakeBack => {
            if let Some(asked) = platform.checked_add(layout::PLATFORM_SAVE_ASKED) {
                process::write_memory(asked, &[0]);
            }
        }
    }
    // SAFETY: the game's own function with the arguments the game passed.
    unsafe { (installed.step)(platform, frame) }
}
