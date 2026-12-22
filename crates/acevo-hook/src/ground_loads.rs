//! The free roam ground's texture loads, at each known build's own spots.
//! Near a new square of the ground the game loads its finest levels with no
//! look at the texture tile pool (BUG-002). Here a feature is asked before
//! each such load and may hold it back, and it says how many tiles the
//! game's texture streamer keeps free in each of its passes. The game asks
//! again on every frame for a load that did not start.

mod stub;
mod wanted;

use std::sync::OnceLock;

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

struct Installed {
    original: Load,
    policy: Policy,
}

/// Set before any call reaches the mod.
static INSTALLED: OnceLock<Installed> = OnceLock::new();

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
    if INSTALLED.set(Installed { original, policy }).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    let ours: Load = on_load;
    let margin = on_margin as extern "system" fn(usize) -> u32;
    let code = stub::cave(ours as usize, margin as usize);
    let cave = Cave::reserve(image, code.len())?;
    cave.fill(&code)?;
    take_margin(image, ground, &cave)?;
    for spot in [heights, picture] {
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

unsafe extern "system-unwind" fn on_load(
    texture: usize,
    answer: *mut Future,
    loading_threads: usize,
    level: i32,
) -> *mut Future {
    let Some(installed) = INSTALLED.get() else {
        return answer;
    };
    // a texture the mod cannot read loads as the game has it
    let may_load = guard(true, || {
        GroundLoad::read(texture, level).is_none_or(|load| (installed.policy.may_load)(&load))
    });
    if !may_load {
        // SAFETY: the game's own place for the answer, 16 bytes on its stack that the load would fill.
        unsafe { answer.write([0, 0]) };
        return answer;
    }
    // SAFETY: the game's own function with the arguments the game passed.
    unsafe { (installed.original)(texture, answer, loading_threads, level) }
}

extern "system" fn on_margin(streaming: usize) -> u32 {
    guard(OWN_MARGIN, || {
        INSTALLED
            .get()
            .zip(frame_of(streaming))
            .map_or(OWN_MARGIN, |(installed, frame)| {
                (installed.policy.margin)(frame)
            })
    })
}

/// The renderer's frame counter, through the streaming object.
fn frame_of(streaming: usize) -> Option<u32> {
    let counter = read_pointer(streaming.checked_add(layout::FRAME_COUNTER_POINTER)?)?;
    let [frame] = read_counts(counter)?;
    Some(frame)
}
