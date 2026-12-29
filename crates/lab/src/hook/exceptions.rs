//! Every exception raised in the game's process, recorded by a vectored
//! handler into a ring that the diagnostics drain.

pub mod ring;

use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};

use engine::guard::guard;
use engine::sys::win32::{
    AddVectoredExceptionHandler, EXCEPTION_CONTINUE_SEARCH, EXCEPTION_POINTERS, GetCurrentThreadId,
    RtlCaptureStackBackTrace, STATUS_STACK_OVERFLOW,
};

use ring::{MAX_FRAMES, Record, Ring, frames_from_raise, is_skipped};

/// The ring every thread's exceptions go into.
static RING: Ring = Ring::new();

static INSTALLED: AtomicBool = AtomicBool::new(false);

/// How many return addresses the handler captures, enough to find the raise
/// below the handler's and Windows' dispatcher frames and keep a full record
/// past it.
const CAPTURED: u32 = 40;

/// Why the handler was not installed.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error("the exception handler is already installed")]
    AlreadyInstalled,
    #[error("Windows refused the exception handler")]
    Refused,
}

/// Installs the handler first in the chain, for the rest of the process.
/// It records each exception and passes it on, so every other handler sees
/// it as before.
pub fn install() -> Result<(), InstallError> {
    if INSTALLED.swap(true, Ordering::AcqRel) {
        return Err(InstallError::AlreadyInstalled);
    }
    // SAFETY: the handler is a plain function that lives as long as the process and is never removed.
    let handle = unsafe { AddVectoredExceptionHandler(1, Some(handler)) };
    if handle.is_null() {
        INSTALLED.store(false, Ordering::Release);
        return Err(InstallError::Refused);
    }
    Ok(())
}

/// Moves every exception recorded since the last drain into `out`, oldest
/// first, and answers how many were overwritten before they could be read.
pub fn drain(out: &mut Vec<Record>) -> u64 {
    RING.drain(out)
}

/// Windows calls this on the thread that raised, before any other handler.
/// It allocates nothing, takes no lock and never unwinds into the game.
unsafe extern "system" fn handler(info: *mut EXCEPTION_POINTERS) -> i32 {
    guard((), || record(info));
    EXCEPTION_CONTINUE_SEARCH
}

fn record(info: *mut EXCEPTION_POINTERS) {
    // SAFETY: Windows hands the handler exception pointers that stay valid for the call.
    let Some(pointers) = (unsafe { info.as_ref() }) else {
        return;
    };
    // SAFETY: the record the pointers name stays valid for the call as well.
    let Some(exception) = (unsafe { pointers.ExceptionRecord.as_ref() }) else {
        return;
    };
    let code = exception.ExceptionCode.cast_unsigned();
    if is_skipped(code) {
        return;
    }
    let given = usize::try_from(exception.NumberParameters).unwrap_or(0);
    let mut params = [0; 4];
    for (param, &value) in params
        .iter_mut()
        .zip(&exception.ExceptionInformation)
        .take(given)
    {
        *param = value;
    }
    let address = exception.ExceptionAddress.addr();
    let mut frames = [0; MAX_FRAMES];
    // A thread out of stack has no room left to walk it.
    let frame_count = if code == STATUS_STACK_OVERFLOW.cast_unsigned() {
        0
    } else {
        capture(address, &mut frames)
    };
    // SAFETY: GetCurrentThreadId only reads the calling thread's id.
    let thread_id = unsafe { GetCurrentThreadId() };
    RING.push(&Record {
        code,
        thread_id,
        address,
        params,
        frames,
        frame_count,
    });
}

/// The calling thread's return addresses from the raise down.
fn capture(raised_at: usize, frames: &mut [usize; MAX_FRAMES]) -> usize {
    let mut captured = [ptr::null_mut::<c_void>(); CAPTURED as usize];
    // SAFETY: the buffer holds CAPTURED pointers, the call writes no more than it is asked for, and the hash is optional.
    let count =
        unsafe { RtlCaptureStackBackTrace(1, CAPTURED, captured.as_mut_ptr(), ptr::null_mut()) };
    let mut addresses = [0; CAPTURED as usize];
    for (address, frame) in addresses.iter_mut().zip(&captured) {
        *address = frame.addr();
    }
    let walked = addresses.get(..usize::from(count)).unwrap_or_default();
    frames_from_raise(walked, raised_at, frames)
}
