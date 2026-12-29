//! The free roam ground's texture loads, at each known build's own spots.
//! Near a new square of the ground the game loads its finest levels with no
//! look at the texture tile pool. Here a feature is asked before each such
//! load and may hold it back, and it says how many tiles the game's texture
//! streamer keeps free in each of its passes. Another may keep the game from
//! loading the finest levels of the heights at all. The game asks again on
//! every frame for a load that did not start.

#![expect(
    unsafe_code,
    reason = "the hook two fixes share in the game, and the function of the game behind it"
)]

pub mod places;
mod stub;
mod wanted;

use std::sync::{Mutex, OnceLock, PoisonError};

use engine::guard::guard;
use engine::patch::{Cave, Image, PatchError, call_instead};
use engine::process::{read_counts, read_pointer};
use game::layout::FRAME_COUNTER_POINTER;
use game::{Unknown, running};

use self::places::Places;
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

/// Whether the loads go through the mod. Only an install takes it.
static PATCHED: Mutex<bool> = Mutex::new(false);

/// The tiles the streamer keeps free by itself.
const OWN_MARGIN: u32 = 1024;

/// Why the ground's loads are left as the game has them.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error(transparent)]
    Game(#[from] Unknown),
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
    let (image, version) = running()?;
    let ground = Places::of(version).ok_or(InstallError::NotOnThisBuild(version.name()))?;
    let [heights, picture] = &ground.loads;
    image.check(&[
        heights.place(),
        picture.place(),
        (ground.margin, ground.margin_bytes),
    ])?;
    let original = image.at(heights.thunk)?;
    // SAFETY: the thunk goes to the game's function that loads a texture up to a level, and the bytes checked before both its calls show each argument's place.
    let original = unsafe { std::mem::transmute::<usize, Load>(original) };
    ORIGINAL.get_or_init(|| original);
    let ours: Load = on_load;
    let margin = on_margin as extern "system" fn(usize) -> u32;
    let cave = Cave::with(image, &stub::cave(ours as usize, margin as usize))?;
    let of_heights: Load = on_heights;
    let heights_cave = Cave::to(image, of_heights as usize)?;
    take_margin(image, ground, &cave)?;
    heights.go_to(image, heights_cave.address())?;
    picture.go_to(image, cave.address())?;
    Ok(())
}

/// Puts a call to the cave in the place of the instruction that loads the
/// streamer's margin, which is as long.
fn take_margin(image: Image, ground: &Places, cave: &Cave) -> Result<(), PatchError> {
    let load = ground
        .margin
        .checked_add(ground.margin_load_at)
        .ok_or(PatchError::OutOfReach)?;
    let target = cave
        .address()
        .checked_add(stub::MARGIN_AT)
        .ok_or(PatchError::OutOfReach)?;
    let own = ground
        .margin_bytes
        .get(ground.margin_load_at..)
        .and_then(|bytes| bytes.first_chunk::<5>())
        .ok_or(PatchError::BytesDiffer { rva: load })?;
    call_instead(image, load, own, target)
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
        POLICY
            .get()
            .zip(frame_of(streaming))
            .map_or(OWN_MARGIN, |(policy, frame)| (policy.margin)(frame))
    })
}

/// The renderer's frame counter, through the streaming object.
fn frame_of(streaming: usize) -> Option<u32> {
    let counter = read_pointer(streaming.checked_add(FRAME_COUNTER_POINTER)?)?;
    let [frame] = read_counts(counter)?;
    Some(frame)
}
