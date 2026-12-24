//! The game's own replays, at each known build's own spots. The game asks
//! each mode whether it is recorded, and free roam alone among the ones a
//! player drives in says no. Here it answers as a mode does that says nothing
//! of its own, so the game records it too. A feature is told each frame what
//! is recorded and what is played, and may have the game save the one, or
//! jump in the other or play it at another pace, through the functions the
//! game's own buttons call.

mod frame;
mod playing;
mod recording;

use std::sync::OnceLock;

use acevo_sys::game::{self, layout};

use crate::guard::guard;
use crate::patch::{Cave, Image, PatchError, code, overwrite, redirect_call};
use crate::process;

pub use frame::{Camera, Frame};
pub use playing::Playing;
pub use recording::Recording;

/// What a feature wants done with the recording or the replay.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wish {
    Nothing,
    /// The game saves what it recorded, under a name it makes up itself.
    Save,
    /// The game forgets a save it has not done yet.
    TakeBack,
    /// The replay that plays jumps to this second of it.
    JumpTo(f32),
    /// The replay that plays goes on at this pace from this frame on, 1 for
    /// its own and 0 to stand still.
    Pace(f32),
    /// The replay, the camera and the world move on by this many seconds in
    /// this frame, whatever it took.
    LastFor(f32),
}

/// What a feature wants, asked once a frame on the game's own thread, so it
/// answers at once.
pub type Policy = fn(&Recording, Option<Playing>, &Frame) -> Wish;

/// The game's step of its platform object. It may throw, and an exception of
/// its own passes through the mod's frame to the game's handler.
type Step = unsafe extern "system-unwind" fn(platform: usize, frame: usize) -> usize;

/// The game's asking for a save.
type Save = unsafe extern "system-unwind" fn(platform: usize, name: *mut GameString);

/// The game's jump to a second of a replay, which answers whether it did.
type Jump = unsafe extern "system-unwind" fn(replay: usize, seconds: f32) -> u8;

/// The game's setting of a replay's pace, which goes back to the one before
/// where `back` is not 0.
type Pace = unsafe extern "system-unwind" fn(replay: usize, pace: f32, back: u8) -> u8;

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
    jump: Jump,
    pace: Pace,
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

/// Checks the build and every byte, then has free roam recorded and asks
/// `policy` once a frame.
pub fn install(policy: Policy) -> Result<(), InstallError> {
    let image = Image::main().ok_or(InstallError::NoImage)?;
    let stamp = image.stamp().ok_or(InstallError::NoStamp)?;
    let build = game::build(stamp).ok_or(InstallError::OtherBuild(stamp))?;
    let replays = build
        .replays
        .as_ref()
        .ok_or(InstallError::NotOnThisBuild(build.name))?;
    let spot = &replays.step;
    let address = |rva| image.address(rva).ok_or(PatchError::OutOfReach);
    let no = address(replays.no.thunk)?.to_le_bytes();
    let yes = address(replays.yes.thunk)?.to_le_bytes();
    image.check(&[
        (spot.run, spot.bytes),
        (replays.save, &replays.save_bytes),
        (replays.asking, &replays.asking_bytes),
        (replays.length, &replays.length_bytes),
        (replays.free_roam_answer, &no),
        (replays.no.thunk, &replays.no.thunk_bytes),
        (replays.no.code, &replays.no.code_bytes),
        (replays.yes.thunk, &replays.yes.thunk_bytes),
        (replays.yes.code, &replays.yes.code_bytes),
        (replays.jump, &replays.jump_bytes),
        (replays.bar, &replays.bar_bytes),
        (replays.moment, &replays.moment_bytes),
        (replays.over, &replays.over_bytes),
        (replays.pace, &replays.pace_bytes),
        (replays.pacing, &replays.pacing_bytes),
        (replays.walk, &replays.walk_bytes),
        (replays.frame, &replays.frame_bytes),
        (replays.seconds, &replays.seconds_bytes),
        (replays.lengths, &replays.lengths_bytes),
        (replays.replay_length, &replays.replay_length_bytes),
        (replays.handed_lengths, &replays.handed_lengths_bytes),
        (replays.scene, &replays.scene_bytes),
        (replays.camera, &replays.camera_bytes),
    ])?;
    let step = address(spot.thunk)?;
    let save = address(replays.save)?;
    let jump = address(replays.jump)?;
    // SAFETY: the thunk goes to the step of the platform object, and the bytes checked around its call show the object in rcx and the frame in rdx.
    let step = unsafe { std::mem::transmute::<usize, Step>(step) };
    // SAFETY: the thunk goes to the function that asks for a save, which takes the platform object in rcx and the name in rdx, as the checked bytes behind it show.
    let save = unsafe { std::mem::transmute::<usize, Save>(save) };
    // SAFETY: the thunk goes to the jump of a replay, which takes the replay in rcx and the seconds in xmm1, as the checked bytes behind it and before the bar's call show.
    let jump = unsafe { std::mem::transmute::<usize, Jump>(jump) };
    let pace = address(replays.pace)?;
    // SAFETY: the thunk goes to the setting of a replay's pace, whose checked bytes show the replay in rcx, the pace in xmm1 and in r8b whether to go back.
    let pace = unsafe { std::mem::transmute::<usize, Pace>(pace) };
    let installed = Installed {
        step,
        save,
        jump,
        pace,
        policy,
    };
    if INSTALLED.set(installed).is_err() {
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
    overwrite(image, replays.free_roam_answer, &no, &yes)?;
    Ok(())
}

unsafe extern "system-unwind" fn on_step(platform: usize, frame: usize) -> usize {
    let Some(installed) = INSTALLED.get() else {
        return 0;
    };
    match guard(Wish::Nothing, || {
        (installed.policy)(
            &Recording::read(platform),
            Playing::read(platform),
            &Frame::read(platform, frame),
        )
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
        Wish::JumpTo(seconds) => {
            if let Some(replay) = playing::replay(platform) {
                // SAFETY: the game's own function with the replay its platform object plays right now, on the thread its bar jumps from.
                unsafe { (installed.jump)(replay, seconds) };
            }
        }
        Wish::Pace(pace) => {
            if let Some(replay) = playing::replay(platform) {
                // SAFETY: as for the jump, and the setting only writes two numbers of the replay.
                unsafe { (installed.pace)(replay, pace, 0) };
            }
        }
        Wish::LastFor(seconds) => {
            frame::set_seconds(frame, seconds);
        }
    }
    // SAFETY: the game's own function with the arguments the game passed.
    unsafe { (installed.step)(platform, frame) }
}
