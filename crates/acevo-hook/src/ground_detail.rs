//! The detail of the free roam ground, at each known build's own spots. For
//! every tile near the car the game asks whether its level of the square's
//! heights is loaded, and draws a coarser tile where it is not. Here a
//! feature answers for the levels it brings in by itself, and gets the queue
//! the game draws with at the end of each frame.

mod card;
mod square;
mod stub;

use std::sync::{Mutex, MutexGuard, OnceLock, TryLockError};

use acevo_sys::game;

use crate::frame_end;
use crate::guard::guard;
use crate::patch::{Cave, Image, PatchError, redirect_call};
use square::Squares;

pub use crate::frame_end::FrameEnd;
pub use card::{BATCH, BLOCK_BYTES, Card, CardError, Fill, Heights, Queue};

/// The game's own answer, the finest level of a texture that is loaded.
type Loaded = unsafe extern "system-unwind" fn(texture: usize) -> i32;

/// The mod's answer in its place, with the tile the stub hands on.
type Answer = extern "system-unwind" fn(texture: usize, level: u32, x: i32, z: i32) -> i32;

/// What the game asks about a tile whose level it has not loaded itself.
#[derive(Debug)]
pub struct Question<'a> {
    /// The card's texture of the heights the tile is drawn with.
    pub heights: &'a Heights,
    /// The tile's level, zero for the finest, and its place among the tiles
    /// of that level.
    pub level: u8,
    pub x: i32,
    pub z: i32,
    /// The finest level the game has loaded of these heights, past every
    /// level where it has none.
    pub loaded: u8,
}

/// What a feature decides and does, all on the one thread the game builds
/// its frames on, so it answers at once.
#[derive(Clone, Copy, Debug)]
pub struct Policy {
    /// Whether the tile's detail is there all the same.
    pub is_there: fn(&Question<'_>) -> bool,
    /// The heights of a square are not laid out as the mod knows them.
    pub unknown: fn(),
    /// Every question of a frame was asked and its lists are on their way to
    /// the card.
    pub end_frame: fn(&FrameEnd),
}

struct Installed {
    loaded: Loaded,
    policy: Policy,
}

/// Set before any call reaches the mod.
static INSTALLED: OnceLock<Installed> = OnceLock::new();

/// Who else hears of a tile the feature has no detail for, for a development
/// build.
static WATCHER: OnceLock<fn(&Question<'_>)> = OnceLock::new();

/// The squares asked about. It is taken before any lock of the feature's,
/// and only on the one thread.
static SQUARES: Mutex<Squares> = Mutex::new(Squares::new());

/// Why the ground's detail is left to the game.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error("the game's exe was not found in the process")]
    NoImage,
    #[error("the exe's build stamp could not be read")]
    NoStamp,
    #[error("the exe's build stamp is {0:#010X}, not a build whose patch spots the mod knows")]
    OtherBuild(u32),
    #[error("the mod does not know where {0} asks for its ground")]
    NotOnThisBuild(&'static str),
    #[error("the ground's detail is already answered for")]
    AlreadyInstalled,
    #[error(transparent)]
    FrameEnd(#[from] frame_end::InstallError),
    #[error(transparent)]
    Patch(#[from] PatchError),
}

/// Checks the build and every byte, then has `policy` answer for the tiles
/// whose level the game has not loaded.
pub fn install(policy: Policy) -> Result<(), InstallError> {
    let image = Image::main().ok_or(InstallError::NoImage)?;
    let stamp = image.stamp().ok_or(InstallError::NoStamp)?;
    let build = game::build(stamp).ok_or(InstallError::OtherBuild(stamp))?;
    let detail = build
        .ground_detail
        .as_ref()
        .ok_or(InstallError::NotOnThisBuild(build.name))?;
    let ask = &detail.ask;
    image.check(&[
        (ask.run, ask.bytes),
        (detail.place, &detail.place_bytes),
        (detail.level, &detail.level_bytes),
        (detail.memory, &detail.memory_bytes),
        (detail.card_texture, &detail.card_texture_bytes),
    ])?;
    let loaded = image.address(ask.thunk).ok_or(PatchError::OutOfReach)?;
    // SAFETY: the thunk goes to the game's function that names a texture's finest loaded level, and the bytes checked around its call show the texture in rcx and the answer in eax.
    let loaded = unsafe { std::mem::transmute::<usize, Loaded>(loaded) };
    if INSTALLED.set(Installed { loaded, policy }).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    // the frame's end first, since an answer without it would never change
    frame_end::listen(on_frame_end)?;
    let ours: Answer = on_ask;
    let code = stub::stub(ours as usize);
    let cave = Cave::reserve(image, code.len())?;
    cave.fill(&code)?;
    let call = ask
        .run
        .checked_add(ask.call_at)
        .ok_or(PatchError::OutOfReach)?;
    redirect_call(image, call, ask.thunk, cave.address())?;
    Ok(())
}

extern "system-unwind" fn on_ask(texture: usize, level: u32, x: i32, z: i32) -> i32 {
    /// The game's word for a texture with nothing loaded.
    const NOTHING: i32 = -1;
    let Some(installed) = INSTALLED.get() else {
        return NOTHING;
    };
    // SAFETY: the game's own function with the argument the game passed.
    let own = unsafe { (installed.loaded)(texture) };
    guard(own, || {
        answer(&installed.policy, texture, own, (level, x, z)).unwrap_or(own)
    })
}

/// The answer that has the game draw the tile, where the feature has its
/// detail and the game has not.
fn answer(
    policy: &Policy,
    texture: usize,
    own: i32,
    (level, x, z): (u32, i32, i32),
) -> Option<i32> {
    let mut squares = squares()?;
    let Some(square) = squares.of(texture) else {
        (policy.unknown)();
        return None;
    };
    let missing = square.missing(own, level)?;
    let question = Question {
        heights: &square.heights,
        level: missing.level,
        x,
        z,
        loaded: missing.loaded,
    };
    let is_there = (policy.is_there)(&question);
    if !is_there && let Some(watcher) = WATCHER.get() {
        watcher(&question);
    }
    is_there.then_some(missing.wanted)
}

/// Tells `watcher` of each tile the feature has no detail for. Answers
/// whether it is the first to ask.
pub fn watch(watcher: fn(&Question<'_>)) -> bool {
    WATCHER.set(watcher).is_ok()
}

fn on_frame_end(end: &FrameEnd) {
    if let Some(mut squares) = squares() {
        squares.end_frame();
    }
    if let Some(installed) = INSTALLED.get() {
        (installed.policy.end_frame)(end);
    }
}

/// The lock, or nothing where another thread holds it, which none does.
fn squares() -> Option<MutexGuard<'static, Squares>> {
    match SQUARES.try_lock() {
        Ok(squares) => Some(squares),
        Err(TryLockError::Poisoned(poisoned)) => Some(poisoned.into_inner()),
        Err(TryLockError::WouldBlock) => None,
    }
}

impl FrameEnd {
    /// The queue the game drew this frame with.
    pub fn draws_with(&self) -> Option<Queue<'_>> {
        Queue::of(self.queue()?)
    }
}
