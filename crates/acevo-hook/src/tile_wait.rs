//! The texture tile pool's slot wait in 0.10.1. A texture load takes tiles
//! from the pool in a loop at RVA `0x1E82A10`, and where the pool is full
//! it yields its fiber and tries again, until a cancel flag its caller
//! passed is set. Freed tiles come back only as the game thread draws
//! frames, so a wait the game thread itself waits on never ends (BUG-001).
//! The loop's yield call is pointed at a stub that hands each pass to the
//! policy a feature sets, then yields as before.

mod stub;

use std::sync::OnceLock;

use acevo_sys::game::v0_10_1 as build;

use crate::guard::guard;
use crate::patch::{Cave, Image, PatchError, redirect_call};
use crate::process;

/// One pass of the loop through its yield, waiting for a free tile.
#[derive(Debug)]
pub struct SlotWait {
    flag: usize,
    streamer: usize,
}

impl SlotWait {
    /// The renderer's frame counter, which moves only as the game thread
    /// draws frames.
    pub fn frame_counter(&self) -> Option<u32> {
        let mut pointer = [0; size_of::<usize>()];
        let at = self.streamer.checked_add(build::FRAME_COUNTER_POINTER)?;
        if !process::read_memory(at, &mut pointer) {
            return None;
        }
        let mut counter = [0; 4];
        process::read_memory(usize::from_le_bytes(pointer), &mut counter)
            .then(|| u32::from_le_bytes(counter))
    }

    /// Sets the loop's cancel flag. On its next pass the loop gives its
    /// tiles back and returns, and its caller puts the texture's requested
    /// tier back. Answers whether the flag was written.
    pub fn cancel(&self) -> bool {
        process::write_memory(self.flag, &[1])
    }
}

/// What a feature does with each pass. It runs on the game's resource
/// manager workers, so it answers at once.
pub type Policy = fn(&SlotWait);

static POLICY: OnceLock<Policy> = OnceLock::new();

/// Why the slot wait is not watched.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error("the game's exe was not found in the process")]
    NoImage,
    #[error("the exe's build stamp could not be read")]
    NoStamp,
    #[error("the exe's build stamp is {0:#010X}, not 0.10.1's")]
    OtherBuild(u32),
    #[error("the slot wait is already watched")]
    AlreadyInstalled,
    #[error(transparent)]
    Patch(#[from] PatchError),
}

/// What installing did beyond the patch itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Installed {
    /// Whether the stub's unwind data was registered, so stack walks pass
    /// through it. The patch works either way.
    pub unwind_registered: bool,
}

/// Checks the build and the bytes, then points the loop's yield at the stub,
/// which hands every pass to `policy`.
pub fn install(policy: Policy) -> Result<Installed, InstallError> {
    let image = Image::main().ok_or(InstallError::NoImage)?;
    let stamp = image.stamp().ok_or(InstallError::NoStamp)?;
    if stamp != build::EXE_STAMP {
        return Err(InstallError::OtherBuild(stamp));
    }
    image.check(&[
        (build::SLOT_WAIT_YIELD, &build::SLOT_WAIT_YIELD_BYTES),
        (
            build::SLOT_WAIT_FLAG_CHECK,
            &build::SLOT_WAIT_FLAG_CHECK_BYTES,
        ),
        (
            build::SLOT_WAIT_POOL_READ,
            &build::SLOT_WAIT_POOL_READ_BYTES,
        ),
    ])?;
    if POLICY.set(policy).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    let original = image
        .address(build::YIELD_THUNK)
        .ok_or(PatchError::OutOfReach)?;
    let callback = on_slot_wait as extern "system" fn(usize, usize, usize);
    let cave = Cave::place(image, &stub::cave(callback as usize, original))?;
    let unwind_registered = cave.register_unwind(stub::FUNCTION_ENTRY_AT);
    let call = build::SLOT_WAIT_YIELD + build::SLOT_WAIT_YIELD_CALL_AT;
    redirect_call(image, call, build::YIELD_THUNK, cave.address())?;
    Ok(Installed { unwind_registered })
}

/// The stub calls this with the yield's context, the loop's cancel flag and
/// the streaming object, then yields.
extern "system" fn on_slot_wait(_yield_context: usize, flag: usize, streamer: usize) {
    guard((), || {
        if let Some(policy) = POLICY.get() {
            policy(&SlotWait { flag, streamer });
        }
    });
}
