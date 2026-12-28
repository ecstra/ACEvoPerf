//! The end of a frame, at each known build's own spot. Every list of the
//! frame is on its way to the card by then, its picture is finished, and
//! Windows has not got it yet. Each part of the mod that works between two
//! frames gets called here, on the game's own thread.

use std::ffi::c_void;
use std::ptr;
use std::sync::{Mutex, OnceLock, PoisonError};

use acevo_sys::game::{self, layout};

use crate::gpu_timer::com;
use crate::guard::guard;
use crate::patch::{Cave, Image, PatchError, code, redirect_call};
use crate::process::read_pointer;

/// The game's own last call before it hands the picture on. It may throw,
/// and an exception of its own passes through the mod's frame to the game's
/// handler.
type Done = unsafe extern "system-unwind" fn(renderer: usize);

/// Set before any call reaches the mod.
static DONE: OnceLock<Done> = OnceLock::new();

/// Who is called, the pictures, the ground, the remaking of the renderer, the
/// watch over what is drawn, the check of single triangles and the pause of
/// the world.
static LISTENERS: [OnceLock<Listener>; 6] = [const { OnceLock::new() }; 6];

/// Whether the spot is patched. Only an install takes it.
static PATCHED: Mutex<bool> = Mutex::new(false);

pub(crate) type Listener = fn(&FrameEnd);

/// Why nobody hears of a frame's end.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error("the game's exe was not found in the process")]
    NoImage,
    #[error("the exe's build stamp could not be read")]
    NoStamp,
    #[error("the exe's build stamp is {0:#010X}, not a build whose patch spots the mod knows")]
    OtherBuild(u32),
    #[error("the mod does not know where {0} ends a frame")]
    NotOnThisBuild(&'static str),
    #[error("the end of a frame has no place for another listener")]
    Full,
    #[error(transparent)]
    Patch(#[from] PatchError),
}

/// What there is at the end of a frame, for as long as the call lasts.
pub struct FrameEnd {
    renderer: usize,
}

impl FrameEnd {
    /// The queue the game draws with, a live `ID3D12CommandQueue`.
    pub(crate) fn queue(&self) -> Option<*mut c_void> {
        self.held(layout::RENDERER_QUEUE, layout::QUEUE_HOLDER)
    }

    /// The swap chain, a live `IDXGISwapChain3`.
    pub(crate) fn chain(&self) -> Option<*mut c_void> {
        self.held(layout::RENDERER_CHAIN, layout::CHAIN_HOLDER)
    }

    /// Where the streaming object lies.
    pub(crate) fn streaming(&self) -> Option<usize> {
        read_pointer(self.renderer.checked_add(layout::FRAMES_STREAMING)?)
    }

    /// The object one of the renderer's holders stands for, its second
    /// pointer or the first where that is null, as the game takes it.
    fn held(&self, holder: usize, [first, second]: [usize; 2]) -> Option<*mut c_void> {
        let holder = read_pointer(self.renderer.checked_add(holder)?)?;
        let pointer = |at: usize| read_pointer(holder.checked_add(at)?).filter(|&found| found != 0);
        let object = ptr::with_exposed_provenance_mut(pointer(second).or_else(|| pointer(first))?);
        com::plausible(object).then_some(object)
    }
}

/// Checks the build and every byte, then calls `listener` at the end of each
/// frame.
pub(crate) fn listen(listener: Listener) -> Result<(), InstallError> {
    let mut patched = PATCHED.lock().unwrap_or_else(PoisonError::into_inner);
    if !*patched {
        patch()?;
        *patched = true;
    }
    drop(patched);
    if LISTENERS.iter().any(|place| place.set(listener).is_ok()) {
        Ok(())
    } else {
        Err(InstallError::Full)
    }
}

fn patch() -> Result<(), InstallError> {
    let image = Image::main().ok_or(InstallError::NoImage)?;
    let stamp = image.stamp().ok_or(InstallError::NoStamp)?;
    let build = game::build(stamp).ok_or(InstallError::OtherBuild(stamp))?;
    let end = build
        .frame_end
        .as_ref()
        .ok_or(InstallError::NotOnThisBuild(build.name))?;
    let spot = &end.done;
    image.check(&[
        (spot.run, spot.bytes),
        (end.queue, &end.queue_bytes),
        (end.queue_of, &end.queue_of_bytes),
        (end.chain_of, &end.chain_of_bytes),
    ])?;
    let done = image.address(spot.thunk).ok_or(PatchError::OutOfReach)?;
    // SAFETY: the thunk goes to the game's own call at the end of a frame, and the bytes checked before it show the renderer in rcx.
    let done = unsafe { std::mem::transmute::<usize, Done>(done) };
    DONE.get_or_init(|| done);
    let cave = Cave::reserve(image, code::JUMP_LEN)?;
    let ours: Done = on_done;
    cave.fill(&code::jump(ours as usize))?;
    let call = spot
        .run
        .checked_add(spot.call_at)
        .ok_or(PatchError::OutOfReach)?;
    redirect_call(image, call, spot.thunk, cave.address())?;
    Ok(())
}

unsafe extern "system-unwind" fn on_done(renderer: usize) {
    let end = FrameEnd { renderer };
    for listener in LISTENERS.iter().filter_map(OnceLock::get) {
        guard((), || listener(&end));
    }
    if let Some(done) = DONE.get() {
        // SAFETY: the game's own function with the argument the game passed.
        unsafe { done(renderer) };
    }
}
