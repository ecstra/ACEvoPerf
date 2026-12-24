//! The remaking of the game's renderer, at each known build's own spots. On
//! a graphics change the game empties its queue of memory to free, destroys
//! the old renderer into that queue, builds the new one and sizes its
//! memory pools with the old one still counted (BUG-002). Here a feature is
//! told of each renderer and may correct the remainder the pools are sized
//! from. When memory is freed stays the game's own, since freeing the old
//! renderer before the new one is built hung the graphics card (BUG-006).

mod flow;
mod jump;

use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

use acevo_sys::game::{self, CallSpot, RendererRemake, layout};

use crate::patch::{Cave, Image, PatchError, redirect_call};
use crate::process;

pub use flow::Policy;
use flow::{Flow, Game};

/// The remaking under way, set before any call reaches the mod.
static FLOW: OnceLock<Flow> = OnceLock::new();

/// Where the game keeps its reserve for the world.
static RESERVE_AT: OnceLock<usize> = OnceLock::new();

/// The largest reserve taken as one, well past the 800 MB the game uses.
const LARGEST_RESERVE_MB: i32 = 8192;

/// The streaming object of the sizing under way, or of the last one.
static STREAMING: AtomicUsize = AtomicUsize::new(0);

/// Why the remaking is left to the game.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error("the game's exe was not found in the process")]
    NoImage,
    #[error("the exe's build stamp could not be read")]
    NoStamp,
    #[error("the exe's build stamp is {0:#010X}, not a build whose patch spots the mod knows")]
    OtherBuild(u32),
    #[error("the mod does not know where {0} remakes its renderer")]
    NotOnThisBuild(&'static str),
    #[error("the remaking of the renderer is already watched")]
    AlreadyInstalled,
    #[error(transparent)]
    Patch(#[from] PatchError),
}

/// The megabytes the game leaves out of its remainder for the world.
pub fn world_reserve_mb() -> Option<i64> {
    let mut bytes = [0; 4];
    process::read_memory(*RESERVE_AT.get()?, &mut bytes)
        .then(|| i32::from_le_bytes(bytes))
        .filter(|reserve| (0..=LARGEST_RESERVE_MB).contains(reserve))
        .map(i64::from)
}

/// The budget Windows gave the game as it first asked, in MB, which the game
/// counts its remainders from. There is one from its first remainder on.
pub fn budget_mb() -> Option<i64> {
    let budget = read_mb(layout::STREAMING_BUDGET)?;
    (budget > 0).then(|| i64::from(budget))
}

/// Lets the game's texture pool be as large as `limit`, and answers whether
/// it may be now. The game loads its limit after the remainder it asks for
/// the pool, so a sizing under way goes by the new one.
pub fn raise_texture_limit_mb(limit: i32) -> bool {
    let place = STREAMING
        .load(Ordering::Relaxed)
        .checked_add(layout::STREAMING_TEXTURE_LIMIT);
    match read_mb(layout::STREAMING_TEXTURE_LIMIT) {
        Some(own) if own >= limit => true,
        Some(own) if own > 0 => {
            place.is_some_and(|place| process::write_memory(place, &limit.to_le_bytes()))
        }
        Some(_) | None => false,
    }
}

/// A number of megabytes in the streaming object.
fn read_mb(place: usize) -> Option<i32> {
    let streaming = STREAMING.load(Ordering::Relaxed);
    let mut bytes = [0; 4];
    (streaming != 0 && process::read_memory(streaming.checked_add(place)?, &mut bytes))
        .then(|| i32::from_le_bytes(bytes))
}

/// Checks the build and every byte, then points the remaking's calls at the
/// mod, which hands `policy` what it needs.
pub fn install(policy: Policy) -> Result<(), InstallError> {
    let image = Image::main().ok_or(InstallError::NoImage)?;
    let stamp = image.stamp().ok_or(InstallError::NoStamp)?;
    let build = game::build(stamp).ok_or(InstallError::OtherBuild(stamp))?;
    let remake = build
        .renderer_remake
        .as_ref()
        .ok_or(InstallError::NotOnThisBuild(build.name))?;
    let [mesh_remainder, texture_remainder] = &remake.remainder;
    let runs =
        [&remake.build, mesh_remainder, texture_remainder].map(|spot| (spot.run, spot.bytes));
    image.check(&runs)?;
    image.check(&[
        (remake.texture_limit, &remake.texture_limit_bytes),
        (remake.budget, &remake.budget_bytes),
    ])?;
    let address = |rva| image.address(rva).ok_or(PatchError::OutOfReach);
    if FLOW
        .set(Flow::new(originals(image, remake)?, policy))
        .is_err()
        || RESERVE_AT.set(address(remake.world_reserve_mb)?).is_err()
    {
        return Err(InstallError::AlreadyInstalled);
    }
    let cave = Cave::reserve(image, jump::CAVE_LEN)?;
    cave.fill(&jump::cave([
        on_build as extern "system-unwind" fn(usize, usize, usize) -> usize as usize,
        on_remainder as extern "system-unwind" fn(usize) -> i64 as usize,
    ]))?;
    let point = |spot: &CallSpot, jump: usize| {
        let target = cave
            .address()
            .checked_add(jump)
            .ok_or(PatchError::OutOfReach)?;
        let call = spot
            .run
            .checked_add(spot.call_at)
            .ok_or(PatchError::OutOfReach)?;
        redirect_call(image, call, spot.thunk, target)
    };
    point(&remake.build, jump::BUILD_AT)?;
    point(mesh_remainder, jump::REMAINDER_AT)?;
    point(texture_remainder, jump::REMAINDER_AT)?;
    Ok(())
}

/// The game's own functions behind the calls, by their thunks.
fn originals(image: Image, remake: &RendererRemake) -> Result<Game, PatchError> {
    let address = |spot: &CallSpot| image.address(spot.thunk).ok_or(PatchError::OutOfReach);
    let [remainder, _] = &remake.remainder;
    let build = address(&remake.build)?;
    let remainder = address(remainder)?;
    // SAFETY: the thunk goes to the renderer's constructor, which takes its memory, the core object and the settings and answers the memory.
    let build = unsafe { std::mem::transmute::<usize, flow::Builds>(build) };
    // SAFETY: the thunk goes to the remainder's function, which takes the streaming object in rcx and answers a signed 64 bit number.
    let remainder = unsafe { std::mem::transmute::<usize, flow::Answers>(remainder) };
    Ok(Game { build, remainder })
}

extern "system-unwind" fn on_build(memory: usize, core: usize, settings: usize) -> usize {
    FLOW.get()
        .map_or(0, |flow| flow.build(memory, core, settings))
}

extern "system-unwind" fn on_remainder(streaming: usize) -> i64 {
    STREAMING.store(streaming, Ordering::Relaxed);
    FLOW.get().map_or(-1, |flow| flow.remainder(streaming))
}
