//! The game's finished pictures, taken at each known build's own spot, the
//! end of a frame before Windows gets the picture. A development build asks
//! for the picture of the frame it is in, and a thread of its own collects
//! it once the card has copied it. A frame nobody asks for is left as it is.

mod copy;
mod texels;

use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, PoisonError, TryLockError};

use base::bmp::Picture;
use engine::com::{self, Owned};
use engine::orders;
use engine::sys::d3d12::IID_ID3D12_RESOURCE;
use engine::sys::dxgi::IDxgiSwapChain3Vtbl;
use game::frame_end::{self, FrameEnd};

use copy::Copier;

pub use copy::PictureError;
pub use game::frame_end::InstallError;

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

/// Looks at the end of each frame whether its picture is asked for, where
/// the build is one the mod knows that spot of.
pub fn install() -> Result<(), InstallError> {
    frame_end::listen(on_frame_end)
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

fn on_frame_end(end: &FrameEnd) {
    let number = ASKED.swap(NONE, Ordering::AcqRel);
    if number != NONE {
        take(end, number);
    }
}

/// Starts the copy of this frame's picture. One that is still being
/// collected leaves this one out.
fn take(end: &FrameEnd, number: u32) {
    let mut desk = match DESK.try_lock() {
        Ok(desk) => desk,
        Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
        Err(TryLockError::WouldBlock) => return,
    };
    desk.started = start(&mut desk.copier, end);
    UNDER_WAY.store(number, Ordering::Release);
}

fn start(copier: &mut Option<Copier>, end: &FrameEnd) -> Result<(), PictureError> {
    let queue = end.queue().ok_or(PictureError::Missing("queue"))?;
    let chain = end.chain().ok_or(PictureError::Missing("swap chain"))?;
    // the chain tells this frame's picture only once the one before is shown
    orders::settle(queue);
    let picture = current_picture(chain).ok_or(PictureError::Failed("GetBuffer"))?;
    let copier = match copier {
        Some(copier) => copier,
        None => copier.insert(Copier::new(&picture)?),
    };
    copier.start(queue, &picture)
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
