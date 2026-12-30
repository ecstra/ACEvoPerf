//! The end of a frame, at each known build's own spot. Every list of the
//! frame is on its way to the card by then, its picture is finished, and
//! Windows has not got it yet. Each part of the mod that works between two
//! frames gets called here, on the game's own thread.

pub mod places;

use std::ffi::c_void;
use std::ptr;
use std::sync::{Mutex, OnceLock, PoisonError};

use engine::com;
use engine::guard::guard;
use engine::listeners::Listeners;
use engine::patch::PatchError;
use engine::process::{read_memory, read_pointer};

use self::places::{
    CHAIN_HOLDER, FRAMES_STREAMING, MAKES_FRAMES, Places, RENDERER_CHAIN, RENDERER_QUEUE,
};
use crate::layout::QUEUE_HOLDER;
use crate::{Unknown, running};

/// The game's own last call before it hands the picture on. It may throw,
/// and an exception of its own passes through the mod's frame to the game's
/// handler.
type Done = unsafe extern "system-unwind" fn(renderer: usize);

/// Set before any call reaches the mod.
static DONE: OnceLock<Done> = OnceLock::new();

static LISTENERS: Listeners<Listener> = Listeners::new();

/// Whether the spot is patched. Only an install takes it.
static PATCHED: Mutex<bool> = Mutex::new(false);

pub type Listener = fn(&FrameEnd);

/// Why nobody hears of a frame's end.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error(transparent)]
    Game(#[from] Unknown),
    #[error("the mod does not know where {0} ends a frame")]
    NotOnThisBuild(&'static str),
    #[error(transparent)]
    Patch(#[from] PatchError),
}

/// What there is at the end of a frame, for as long as the call lasts.
pub struct FrameEnd {
    renderer: usize,
}

impl FrameEnd {
    /// The queue the game draws with, a live `ID3D12CommandQueue`.
    pub fn queue(&self) -> Option<*mut c_void> {
        self.held(RENDERER_QUEUE, QUEUE_HOLDER)
    }

    /// The swap chain, a live `IDXGISwapChain3`.
    pub fn chain(&self) -> Option<*mut c_void> {
        self.held(RENDERER_CHAIN, CHAIN_HOLDER)
    }

    /// Where the streaming object lies.
    pub fn streaming(&self) -> Option<usize> {
        read_pointer(self.renderer.checked_add(FRAMES_STREAMING)?)
    }

    /// Whether DLSS or FSR makes frames of its own between the game's.
    pub fn makes_frames(&self) -> bool {
        MAKES_FRAMES.into_iter().any(|at| {
            let mut mark = [0];
            let read = self
                .renderer
                .checked_add(at)
                .is_some_and(|at| read_memory(at, &mut mark));
            read && mark != [0]
        })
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
pub fn listen(listener: Listener) -> Result<(), InstallError> {
    let mut patched = PATCHED.lock().unwrap_or_else(PoisonError::into_inner);
    if !*patched {
        patch()?;
        *patched = true;
    }
    drop(patched);
    LISTENERS.add(listener);
    Ok(())
}

fn patch() -> Result<(), InstallError> {
    let (image, version) = running()?;
    let end = Places::of(version).ok_or(InstallError::NotOnThisBuild(version.name()))?;
    image.check(&[
        end.done.place(),
        (end.queue, &end.queue_bytes),
        (end.queue_of, &end.queue_of_bytes),
        (end.chain_of, &end.chain_of_bytes),
        (end.dlss_makes, &end.dlss_makes_bytes),
        (end.fsr_makes, &end.fsr_makes_bytes),
    ])?;
    let done = image.at(end.done.thunk)?;
    // SAFETY: the thunk goes to the game's own call at the end of a frame, and the bytes checked before it show the renderer in rcx.
    let done = unsafe { std::mem::transmute::<usize, Done>(done) };
    DONE.get_or_init(|| done);
    let ours: Done = on_done;
    end.done.go_to_ours(image, ours as usize)?;
    Ok(())
}

unsafe extern "system-unwind" fn on_done(renderer: usize) {
    let end = FrameEnd { renderer };
    for listener in LISTENERS.iter() {
        guard((), || listener(&end));
    }
    if let Some(done) = DONE.get() {
        // SAFETY: the game's own function with the argument the game passed.
        unsafe { done(renderer) };
    }
}
