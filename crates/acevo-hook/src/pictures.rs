//! The game's finished pictures, taken at each known build's own spot, the
//! end of a frame before Windows gets the picture. A development build asks
//! for the picture of the frame it is in, and a thread of its own collects
//! it once the card has copied it. A frame nobody asks for is left as it is.

mod copy;
mod texels;

use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError, TryLockError};

use acevo_core::bmp::Picture;
use acevo_sys::d3d12::IID_ID3D12_RESOURCE;
use acevo_sys::dxgi::IDxgiSwapChain3Vtbl;
use acevo_sys::game::{self, layout};

use crate::gpu_timer::com::{self, Owned};
use crate::guard::guard;
use crate::patch::{Cave, Image, PatchError, code, redirect_call};
use crate::process::read_pointer;
use copy::Copier;

pub use copy::PictureError;

/// The game's own last call before it hands the picture on. It may throw,
/// and an exception of its own passes through the mod's frame to the game's
/// handler.
type Done = unsafe extern "system-unwind" fn(renderer: usize);

/// Set before any call reaches the mod.
static DONE: OnceLock<Done> = OnceLock::new();

/// No picture's number.
const NONE: u32 = u32::MAX;

/// The number of the picture asked for in this frame, and of the one the
/// card copies or failed to, for whoever collects it.
static ASKED: AtomicU32 = AtomicU32::new(NONE);
static UNDER_WAY: AtomicU32 = AtomicU32::new(NONE);

/// The copier and what came of its last start. The game's thread takes it
/// where a picture is asked for, and whoever collects one after that, so
/// neither waits for the other.
struct Desk {
    copier: Option<Copier>,
    started: Result<(), PictureError>,
}

static DESK: Mutex<Desk> = Mutex::new(Desk {
    copier: None,
    started: Ok(()),
});

/// Why no picture can be taken.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error("the game's exe was not found in the process")]
    NoImage,
    #[error("the exe's build stamp could not be read")]
    NoStamp,
    #[error("the exe's build stamp is {0:#010X}, not a build whose patch spots the mod knows")]
    OtherBuild(u32),
    #[error("the mod does not know where {0} finishes a picture")]
    NotOnThisBuild(&'static str),
    #[error("the pictures are already taken")]
    AlreadyInstalled,
    #[error(transparent)]
    Patch(#[from] PatchError),
}

/// Checks the build and every byte, then looks at the end of each frame
/// whether its picture is asked for.
pub fn install() -> Result<(), InstallError> {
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
    if DONE.set(done).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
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

/// Asks for the picture of the frame the game is in, under a number of the
/// caller's. One nobody collected yet is let go of, so an old picture is
/// never taken for a new one of the same number.
pub fn ask(number: u32) {
    UNDER_WAY.store(NONE, Ordering::Release);
    ASKED.store(number, Ordering::Release);
}

/// The picture of this number, once the card has copied it, or why there is
/// none. Each is handed out once.
pub fn collect(number: u32) -> Option<Result<Picture, PictureError>> {
    let is_this_one = || number != NONE && UNDER_WAY.load(Ordering::Acquire) == number;
    if !is_this_one() {
        return None;
    }
    let desk = DESK.lock().unwrap_or_else(PoisonError::into_inner);
    if !is_this_one() {
        return None;
    }
    let taken = match (&desk.started, &desk.copier) {
        (Err(error), _) => Err(*error),
        (Ok(()), Some(copier)) if copier.is_done() => {
            copier.picture().ok_or(PictureError::Failed("reading"))
        }
        (Ok(()), _) => return None,
    };
    UNDER_WAY.store(NONE, Ordering::Release);
    Some(taken)
}

unsafe extern "system-unwind" fn on_done(renderer: usize) {
    guard((), || {
        let number = ASKED.swap(NONE, Ordering::AcqRel);
        if number != NONE {
            take(renderer, number);
        }
    });
    if let Some(done) = DONE.get() {
        // SAFETY: the game's own function with the argument the game passed.
        unsafe { done(renderer) };
    }
}

/// Starts the copy of this frame's picture. One that is still being
/// collected leaves this one out.
fn take(renderer: usize, number: u32) {
    let mut desk = match DESK.try_lock() {
        Ok(desk) => desk,
        Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
        Err(TryLockError::WouldBlock) => return,
    };
    desk.started = start(&mut desk.copier, renderer);
    UNDER_WAY.store(number, Ordering::Release);
}

fn start(copier: &mut Option<Copier>, renderer: usize) -> Result<(), PictureError> {
    let queue = held(renderer, layout::RENDERER_QUEUE, layout::QUEUE_HOLDER)
        .ok_or(PictureError::Missing("queue"))?;
    let chain = held(renderer, layout::RENDERER_CHAIN, layout::CHAIN_HOLDER)
        .ok_or(PictureError::Missing("swap chain"))?;
    let picture = current_picture(chain).ok_or(PictureError::Failed("GetBuffer"))?;
    let copier = match copier {
        Some(copier) => copier,
        None => copier.insert(Copier::new(&picture)?),
    };
    copier.start(queue, &picture)
}

/// The object one of the renderer's holders stands for, its second pointer
/// or the first where that is null, as the game takes it.
fn held(renderer: usize, holder: usize, [first, second]: [usize; 2]) -> Option<*mut c_void> {
    let holder = read_pointer(renderer.checked_add(holder)?)?;
    let pointer = |at: usize| read_pointer(holder.checked_add(at)?).filter(|&found| found != 0);
    let object = ptr::with_exposed_provenance_mut(pointer(second).or_else(|| pointer(first))?);
    com::plausible(object).then_some(object)
}

/// The picture the swap chain shows next.
fn current_picture(chain: *mut c_void) -> Option<Owned> {
    // SAFETY: the chain is the game's live IDXGISwapChain3, whose slot 36 the game's own checked code calls the same way.
    let table = unsafe { com::vtbl::<IDxgiSwapChain3Vtbl>(chain) };
    // SAFETY: the call only reads the number of the current picture.
    let number = unsafe { (table.get_current_back_buffer_index)(chain) };
    let mut out = ptr::null_mut();
    // SAFETY: the id and the out pointer outlive the call, which writes a new reference or nothing.
    let result = unsafe { (table.get_buffer)(chain, number, &IID_ID3D12_RESOURCE, &raw mut out) };
    if result < 0 {
        None
    } else {
        Owned::from_out(out)
    }
}
