//! The free roam ground's texture loads, at each known build's own spots.
//! Near a new square of the ground the game loads its finest levels with no
//! look at the texture tile pool (BUG-002). Here a feature is asked before
//! each such load and may hold it back, and it says how many tiles the
//! game's texture streamer keeps free in each of its passes. Another may
//! keep the game from loading the finest levels of the heights at all. The
//! game asks again on every frame for a load that did not start.

mod stub;
mod wanted;

use std::sync::{Mutex, OnceLock, PoisonError};

use acevo_sys::game::{self, GroundLoads, layout};

use crate::guard::guard;
use crate::patch::{Cave, Image, PatchError, code, overwrite, redirect_call};
use crate::process::{read_counts, read_pointer};

pub use wanted::GroundLoad;

/// The game's answer to a load, a `std::future`, whose first word is null
/// where nothing is under way.
type Future = [usize; 2];

/// The game's own load of a texture up to a level. It may throw, and an
/// exception of its own passes through the mod's frame to the game's handler.
type Load = unsafe extern "system-unwind" fn(
    texture: usize,
    answer: *mut Future,
    loading_threads: usize,
    level: i32,
) -> *mut Future;

/// What a feature decides, on the game's own threads, so it answers at once.
#[derive(Clone, Copy, Debug)]
pub struct Policy {
    /// Whether this load may start now. Asked as the game builds a frame.
    pub may_load: fn(&GroundLoad) -> bool,
    /// The tiles the streamer keeps free in the pass it starts on this
    /// frame. Asked on one of the game's loading threads.
    pub margin: fn(u32) -> u32,
}

/// The finest level the game may load of a square's heights, counted from
/// the coarsest on, or none where it may load them all. Asked as the game
/// builds a frame.
pub type Finest = fn() -> Option<i32>;

/// The game's own load, set before any call reaches the mod.
static ORIGINAL: OnceLock<Load> = OnceLock::new();

/// What the features answer, each set once the loads go through the mod.
static POLICY: OnceLock<Policy> = OnceLock::new();
static FINEST: OnceLock<Finest> = OnceLock::new();

/// The tiles the streamer keeps free on top of its margin, asked as it
/// counts its room.
static ON_TOP: OnceLock<fn() -> u32> = OnceLock::new();

/// Whether the loads go through the mod. Only an install takes it.
static PATCHED: Mutex<bool> = Mutex::new(false);

/// The tiles the streamer keeps free by itself.
const OWN_MARGIN: u32 = 1024;

/// Why the ground's loads are left as the game has them.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error("the game's exe was not found in the process")]
    NoImage,
    #[error("the exe's build stamp could not be read")]
    NoStamp,
    #[error("the exe's build stamp is {0:#010X}, not a build whose patch spots the mod knows")]
    OtherBuild(u32),
    #[error("the mod does not know where {0} loads its ground")]
    NotOnThisBuild(&'static str),
    #[error("the ground's loads are already watched")]
    AlreadyInstalled,
    #[error(transparent)]
    Patch(#[from] PatchError),
}

/// Checks the build and every byte, then asks `policy` before each of the
/// ground's loads and for the streamer's margin.
pub fn install(policy: Policy) -> Result<(), InstallError> {
    go_through_the_mod()?;
    POLICY.set(policy).or(Err(InstallError::AlreadyInstalled))
}

/// Checks the build and every byte, then has the game load the heights no
/// finer than `finest` says.
pub fn hold_heights(finest: Finest) -> Result<(), InstallError> {
    go_through_the_mod()?;
    FINEST.set(finest).or(Err(InstallError::AlreadyInstalled))
}

/// Checks the build and every byte, then has the streamer keep these tiles
/// free on top of its margin.
pub(crate) fn keep_on_top(tiles: fn() -> u32) -> Result<(), InstallError> {
    go_through_the_mod()?;
    ON_TOP.set(tiles).or(Err(InstallError::AlreadyInstalled))
}

/// Points the loads and the margin at the mod, once for all features.
fn go_through_the_mod() -> Result<(), InstallError> {
    let mut patched = PATCHED.lock().unwrap_or_else(PoisonError::into_inner);
    if !*patched {
        patch()?;
        *patched = true;
    }
    Ok(())
}

fn patch() -> Result<(), InstallError> {
    let image = Image::main().ok_or(InstallError::NoImage)?;
    let stamp = image.stamp().ok_or(InstallError::NoStamp)?;
    let build = game::build(stamp).ok_or(InstallError::OtherBuild(stamp))?;
    let ground = build
        .ground_loads
        .as_ref()
        .ok_or(InstallError::NotOnThisBuild(build.name))?;
    let [heights, picture] = &ground.loads;
    image.check(&[
        (heights.run, heights.bytes),
        (picture.run, picture.bytes),
        (ground.margin, ground.margin_bytes),
    ])?;
    let original = image.address(heights.thunk).ok_or(PatchError::OutOfReach)?;
    // SAFETY: the thunk goes to the game's function that loads a texture up to a level, and the bytes checked before both its calls show each argument's place.
    let original = unsafe { std::mem::transmute::<usize, Load>(original) };
    ORIGINAL.get_or_init(|| original);
    let ours: Load = on_load;
    let margin = on_margin as extern "system" fn(usize) -> u32;
    let code = stub::cave(ours as usize, margin as usize);
    let cave = Cave::reserve(image, code.len())?;
    cave.fill(&code)?;
    let of_heights: Load = on_heights;
    let heights_cave = Cave::reserve(image, code::JUMP_LEN)?;
    heights_cave.fill(&code::jump(of_heights as usize))?;
    take_margin(image, ground, &cave)?;
    for (spot, cave) in [(heights, &heights_cave), (picture, &cave)] {
        let call = spot
            .run
            .checked_add(spot.call_at)
            .ok_or(PatchError::OutOfReach)?;
        redirect_call(image, call, spot.thunk, cave.address())?;
    }
    Ok(())
}

/// Puts a call to the cave in the place of the instruction that loads the
/// streamer's margin, which is as long.
fn take_margin(image: Image, ground: &GroundLoads, cave: &Cave) -> Result<(), PatchError> {
    let load = ground
        .margin
        .checked_add(ground.margin_load_at)
        .ok_or(PatchError::OutOfReach)?;
    let target = cave
        .address()
        .checked_add(stub::MARGIN_AT)
        .ok_or(PatchError::OutOfReach)?;
    let site = image.address(load).ok_or(PatchError::OutOfReach)?;
    let call = code::call(site, target).ok_or(PatchError::OutOfReach)?;
    let own = ground
        .margin_bytes
        .get(ground.margin_load_at..)
        .and_then(|bytes| bytes.first_chunk::<5>())
        .ok_or(PatchError::BytesDiffer { rva: load })?;
    overwrite(image, load, own, &call)
}

/// A square's heights are to load. The mod may hold them to a coarser level.
unsafe extern "system-unwind" fn on_heights(
    texture: usize,
    answer: *mut Future,
    loading_threads: usize,
    level: i32,
) -> *mut Future {
    let level = guard(Some(level), || {
        let finest = FINEST.get().and_then(|finest| finest());
        wanted::level_to_load(texture, level, finest)
    });
    match level {
        // SAFETY: the arguments the game passed, but for a level no finer.
        Some(level) => unsafe { on_load(texture, answer, loading_threads, level) },
        // SAFETY: the game's own place for the answer.
        None => unsafe { not_now(answer) },
    }
}

unsafe extern "system-unwind" fn on_load(
    texture: usize,
    answer: *mut Future,
    loading_threads: usize,
    level: i32,
) -> *mut Future {
    let Some(original) = ORIGINAL.get() else {
        return answer;
    };
    // a texture the mod cannot read loads as the game has it
    let may_load = guard(true, || {
        POLICY.get().is_none_or(|policy| {
            GroundLoad::read(texture, level).is_none_or(|load| (policy.may_load)(&load))
        })
    });
    if !may_load {
        // SAFETY: the game's own place for the answer.
        return unsafe { not_now(answer) };
    }
    // SAFETY: the game's own function with the arguments the game passed.
    unsafe { original(texture, answer, loading_threads, level) }
}

/// Answers that no load is under way, so the game asks again.
///
/// # Safety
///
/// `answer` is the place the game gave the load for its answer.
unsafe fn not_now(answer: *mut Future) -> *mut Future {
    // SAFETY: 16 bytes on the game's stack that the load would fill, as the caller says.
    unsafe { answer.write([0, 0]) };
    answer
}

extern "system" fn on_margin(streaming: usize) -> u32 {
    guard(OWN_MARGIN, || {
        let margin = POLICY
            .get()
            .zip(frame_of(streaming))
            .map_or(OWN_MARGIN, |(policy, frame)| (policy.margin)(frame));
        margin.saturating_add(ON_TOP.get().map_or(0, |tiles| tiles()))
    })
}

/// The renderer's frame counter, through the streaming object.
fn frame_of(streaming: usize) -> Option<u32> {
    let counter = read_pointer(streaming.checked_add(layout::FRAME_COUNTER_POINTER)?)?;
    let [frame] = read_counts(counter)?;
    Some(frame)
}
