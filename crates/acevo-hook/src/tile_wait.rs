//! The texture tile pool's slot wait, at each known build's own spots. A
//! texture load takes tiles from the pool in a loop, and where the pool is full
//! it yields its fiber and tries again, until a cancel flag its caller
//! passed is set. Freed tiles come back only as the game thread draws
//! frames, so a wait the game thread itself waits on never ends (BUG-001).
//! The loop's yield call is pointed at a stub that hands each pass to the
//! policy a feature sets, then yields as before.

mod stub;

use std::sync::OnceLock;

use acevo_sys::game::{self, layout};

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
        let at = self.streamer.checked_add(layout::FRAME_COUNTER_POINTER)?;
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
    #[error("the exe's build stamp is {0:#010X}, not a build whose patch spots the mod knows")]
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
    let build = game::build(stamp).ok_or(InstallError::OtherBuild(stamp))?;
    image.check(&[
        (build.slot_wait_yield, &build.slot_wait_yield_bytes),
        (
            build.slot_wait_flag_check,
            &game::SLOT_WAIT_FLAG_CHECK_BYTES,
        ),
        (build.slot_wait_pool_read, &game::SLOT_WAIT_POOL_READ_BYTES),
    ])?;
    if POLICY.set(policy).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    let original = image
        .address(build.yield_thunk)
        .ok_or(PatchError::OutOfReach)?;
    let callback = on_slot_wait as extern "system" fn(usize, usize, usize);
    let cave = Cave::reserve(image, stub::CAVE_LEN)?;
    cave.fill(&stub::cave(callback as usize, original))?;
    let unwind_registered = cave.register_unwind(stub::FUNCTION_ENTRY_AT);
    let call = build.slot_wait_yield + game::SLOT_WAIT_YIELD_CALL_AT;
    redirect_call(image, call, build.yield_thunk, cave.address())?;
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

#[cfg(test)]
mod tests {
    use std::arch::asm;
    use std::ptr;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    #[test]
    fn every_build_with_patch_spots_is_a_known_build_by_the_same_name() {
        for build in game::BUILDS {
            assert_eq!(
                acevo_core::game_build::known_build(build.stamp),
                Some(build.name)
            );
        }
        assert_eq!(
            game::build(0x6B22_C5E3).map(|build| build.name),
            Some("0.10.2+release.122")
        );
        assert_eq!(
            game::build(0x6B1B_DFE2).map(|build| build.name),
            Some("0.10.1+release.112")
        );
        assert!(game::build(0x6A9E_C72A).is_none());
    }

    #[test]
    fn each_build_s_calls_land_on_its_own_thunks() {
        let lands = |at: usize, bytes: &[u8], call_at: usize| {
            let rel: [u8; 4] = bytes[call_at + 1..call_at + 5].try_into().unwrap();
            assert_eq!(bytes[call_at], 0xE8, "a call at {at:#x}");
            (at + call_at + 5).wrapping_add_signed(i32::from_le_bytes(rel) as isize)
        };
        for build in game::BUILDS {
            assert_eq!(
                lands(
                    build.slot_wait_yield,
                    &build.slot_wait_yield_bytes,
                    game::SLOT_WAIT_YIELD_CALL_AT
                ),
                build.yield_thunk,
                "{}",
                build.name
            );
            assert_eq!(
                lands(
                    build.pool_sizing_handoff,
                    &build.pool_sizing_handoff_bytes,
                    game::POOL_SIZING_CALL_AT
                ),
                build.pool_sizing_thunk,
                "{}",
                build.name
            );
            assert_eq!(
                build.slot_wait_pool_read - build.slot_wait_flag_check,
                0x16,
                "{}",
                build.name
            );
        }
    }

    #[test]
    fn the_frame_counter_is_read_through_the_streaming_object() {
        let counter: u32 = 0x73BC;
        let mut object = vec![0_u8; layout::FRAME_COUNTER_POINTER + 8];
        object[layout::FRAME_COUNTER_POINTER..]
            .copy_from_slice(&(&raw const counter).addr().to_le_bytes());
        let wait = SlotWait {
            flag: 0,
            streamer: object.as_ptr().addr(),
        };
        assert_eq!(wait.frame_counter(), Some(0x73BC));
    }

    #[test]
    fn a_streaming_object_that_cannot_be_read_gives_no_counter() {
        let wait = SlotWait {
            flag: 0,
            streamer: 0x1000,
        };
        assert_eq!(wait.frame_counter(), None);
    }

    #[test]
    fn cancelling_sets_the_loop_s_flag() {
        let mut flag = 0_u8;
        let wait = SlotWait {
            flag: (&raw mut flag).addr(),
            streamer: 0,
        };
        assert!(wait.cancel());
        // SAFETY: the flag is a live local, written through the process's memory functions above.
        assert_eq!(unsafe { ptr::read_volatile(&raw const flag) }, 1);
    }

    static SEEN: [AtomicUsize; 3] = [const { AtomicUsize::new(0) }; 3];

    fn record(wait: &SlotWait) {
        SEEN[0].store(wait.flag, Ordering::SeqCst);
        SEEN[1].store(wait.streamer, Ordering::SeqCst);
    }

    extern "system" fn fake_yield(context: usize) {
        SEEN[2].store(context, Ordering::SeqCst);
    }

    #[test]
    fn the_stub_hands_the_policy_the_flag_and_the_object_then_yields_with_the_context() {
        POLICY.set(record).unwrap();
        let cave = Cave::reserve(Image::main().unwrap(), stub::CAVE_LEN).unwrap();
        let callback = on_slot_wait as extern "system" fn(usize, usize, usize);
        let original = fake_yield as extern "system" fn(usize);
        cave.fill(&stub::cave(callback as usize, original as usize))
            .unwrap();
        assert!(cave.register_unwind(stub::FUNCTION_ENTRY_AT));
        let (context, flag, streamer) = (0x1111_usize, 0x2222_usize, 0x3333_usize);
        // SAFETY: the stub keeps every register the ABI says a call keeps and uses only the shadow space made for it here, as the game's loop does before its call.
        unsafe {
            asm!(
                "sub rsp, 0x20",
                "call {stub}",
                "add rsp, 0x20",
                stub = in(reg) cave.address(),
                in("rcx") context,
                in("rdi") flag,
                in("r14") streamer,
                clobber_abi("system"),
            );
        }
        assert_eq!(
            SEEN.each_ref().map(|seen| seen.load(Ordering::SeqCst)),
            [flag, streamer, context]
        );
    }
}
