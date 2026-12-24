//! The game's making of its texture pool anew, at each known build's own
//! spot. Where a sizing comes to another size, every texture lets go of its
//! tiles, the game waits for the card, makes the new pool, frees the old one
//! and loads each texture again. Here a feature can hear that it happened,
//! since what the mod itself had mapped into a texture is gone then too
//! (BUG-026). And it can have the old pool make room for the new one first.
//! Without that the card holds both for a moment, a third of a 6 GB card too
//! much, and Windows moves other things off it.
//!
//! The old pool's memory is only given up, not freed, so the game still finds
//! its object where it was and frees it itself. A loading thread that asks
//! for it in between finds it too.

use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};

use acevo_sys::game::{self, layout};

use crate::gpu_timer::com;
use crate::guard::guard;
use crate::patch::{Cave, Image, PatchError, code, redirect_call};
use crate::process::read_pointer;

/// The game's own function behind the call. It may throw, and an exception
/// of its own passes through the mod's frame to the game's handler.
type Make = unsafe extern "system-unwind" fn(streaming: usize, megabytes: usize);

/// What runs around the call.
struct Remake {
    make: Make,
    /// Gives a heap's room on the card to whoever asks next.
    evict: fn(heap: *mut c_void) -> bool,
}

/// Set before any call reaches the mod.
static REMAKE: OnceLock<Remake> = OnceLock::new();

/// Whether the spot is patched. Only an install takes it.
static PATCHED: Mutex<bool> = Mutex::new(false);

/// How often the pool was made anew.
static TIMES: AtomicU64 = AtomicU64::new(0);

/// Whether the old pool makes room before the new one comes.
static ROOM_FIRST: AtomicBool = AtomicBool::new(false);

/// Why the making of the pool is left as it is.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error("the game's exe was not found in the process")]
    NoImage,
    #[error("the exe's build stamp could not be read")]
    NoStamp,
    #[error("the exe's build stamp is {0:#010X}, not a build whose patch spots the mod knows")]
    OtherBuild(u32),
    #[error("the mod does not know where {0} makes its texture pool anew")]
    NotOnThisBuild(&'static str),
    #[error(transparent)]
    Patch(#[from] PatchError),
}

/// How often the game has made its texture pool anew so far. Each time, no
/// texture had a tile mapped any more. It counts from the first `watch` on.
pub fn times() -> u64 {
    TIMES.load(Ordering::Acquire)
}

/// Has the old pool make room on the card before each new one is made.
pub fn make_room_first() -> Result<(), InstallError> {
    watch()?;
    ROOM_FIRST.store(true, Ordering::Release);
    Ok(())
}

/// Checks the build and every byte, then counts each making of the pool.
/// More than one part of the mod may ask for it.
pub fn watch() -> Result<(), InstallError> {
    let mut patched = PATCHED.lock().unwrap_or_else(PoisonError::into_inner);
    if !*patched {
        patch()?;
        *patched = true;
    }
    drop(patched);
    Ok(())
}

fn patch() -> Result<(), InstallError> {
    let image = Image::main().ok_or(InstallError::NoImage)?;
    let stamp = image.stamp().ok_or(InstallError::NoStamp)?;
    let build = game::build(stamp).ok_or(InstallError::OtherBuild(stamp))?;
    let remake = build
        .pool_remake
        .as_ref()
        .ok_or(InstallError::NotOnThisBuild(build.name))?;
    let spot = &remake.make;
    image.check(&[
        (spot.run, spot.bytes),
        (remake.old, &remake.old_bytes),
        (remake.memory, &remake.memory_bytes),
    ])?;
    let make = image.address(spot.thunk).ok_or(PatchError::OutOfReach)?;
    // SAFETY: the thunk goes to the function that makes the new pool, and the bytes checked before its call show both arguments.
    let make = unsafe { std::mem::transmute::<usize, Make>(make) };
    REMAKE.get_or_init(|| Remake {
        make,
        evict: com::evict,
    });
    let cave = Cave::reserve(image, code::JUMP_LEN)?;
    let ours: Make = on_make;
    cave.fill(&code::jump(ours as usize))?;
    let call = spot
        .run
        .checked_add(spot.call_at)
        .ok_or(PatchError::OutOfReach)?;
    redirect_call(image, call, spot.thunk, cave.address())?;
    Ok(())
}

unsafe extern "system-unwind" fn on_make(streaming: usize, megabytes: usize) {
    // before the call, since the tiles are gone whatever comes of it
    TIMES.fetch_add(1, Ordering::AcqRel);
    if let Some(remake) = REMAKE.get() {
        remake.run(streaming, megabytes, ROOM_FIRST.load(Ordering::Acquire));
    }
}

impl Remake {
    /// Has the game make the new pool, after the old one made room where
    /// `room_first` says so. The game has just waited until the card was
    /// done with the old one.
    fn run(&self, streaming: usize, megabytes: usize, room_first: bool) {
        if room_first {
            // where Windows refuses, the game's own way is still right
            guard(false, || memory_of(streaming).is_some_and(self.evict));
        }
        // SAFETY: the game's own function with the arguments the game passed.
        unsafe { (self.make)(streaming, megabytes) };
    }
}

/// The texture pool's memory, a live `ID3D12Heap`, where there is a pool.
fn memory_of(streaming: usize) -> Option<*mut c_void> {
    let pointer = |at: usize| read_pointer(at).filter(|&found| found != 0);
    let object = pointer(streaming.checked_add(layout::STREAMING_TILES_HEAP)?)?;
    let memory = pointer(object.checked_add(layout::HEAP_MEMORY)?)?;
    let memory = ptr::with_exposed_provenance_mut(memory);
    com::plausible(memory).then_some(memory)
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;
    use crate::gpu_timer::com::Owned;
    use crate::software_gpu;

    thread_local! {
        /// What ran, in order, each test on a thread of its own.
        static RAN: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }

    fn ran(what: String) {
        RAN.with_borrow_mut(|all| all.push(what));
    }

    /// Makes the new pool as the game does, which looks for an old one to
    /// free at the end.
    unsafe extern "system-unwind" fn make(streaming: usize, megabytes: usize) {
        let old = read_pointer(streaming + layout::STREAMING_TILES_HEAP);
        ran(match old {
            Some(0) => format!("makes {megabytes} MB with no old one"),
            Some(_) => format!("makes {megabytes} MB with the old one there"),
            None => format!("makes {megabytes} MB"),
        });
    }

    fn evict(heap: *mut c_void) -> bool {
        ran(format!("room of {:#x}", heap.addr()));
        true
    }

    const REMAKE: Remake = Remake { make, evict };

    /// A pool's memory on the software card.
    fn heap() -> Owned {
        let device = software_gpu::device().unwrap();
        com::create_texture_memory(device.as_ptr(), 1 << 20).unwrap()
    }

    /// What runs where a pool of 1,570 MB is made with an old one there,
    /// whose object has this pointer to its memory.
    fn remade(memory: usize, room_first: bool) -> Vec<String> {
        let mut object = [0_usize; 7];
        object[layout::HEAP_MEMORY / size_of::<usize>()] = memory;
        remade_from(object.as_mut_ptr().expose_provenance(), room_first)
    }

    /// The same with this pointer to the object.
    fn remade_from(object: usize, room_first: bool) -> Vec<String> {
        let mut streaming = vec![0; layout::STREAMING_TILES_HEAP + 8];
        streaming[layout::STREAMING_TILES_HEAP..].copy_from_slice(&object.to_le_bytes());
        REMAKE.run(streaming.as_mut_ptr().expose_provenance(), 1570, room_first);
        RAN.with_borrow_mut(std::mem::take)
    }

    #[test]
    fn the_old_pool_makes_room_before_the_new_one_and_stays_where_it_was() {
        let heap = heap();
        let memory = heap.as_ptr().expose_provenance();
        assert_eq!(
            remade(memory, true),
            [
                format!("room of {memory:#x}"),
                "makes 1570 MB with the old one there".to_owned(),
            ]
        );
    }

    #[test]
    fn unasked_the_game_makes_the_new_pool_beside_the_old_one() {
        let heap = heap();
        assert_eq!(
            remade(heap.as_ptr().expose_provenance(), false),
            ["makes 1570 MB with the old one there"]
        );
    }

    #[test]
    fn a_first_pool_has_none_to_make_room() {
        assert_eq!(remade_from(0, true), ["makes 1570 MB with no old one"]);
    }

    #[test]
    fn an_old_pool_that_does_not_read_as_one_is_left_to_the_game() {
        let not_one = [0x5000_usize; 4];
        for memory in [0, 0x10, not_one.as_ptr().addr()] {
            assert_eq!(
                remade(memory, true),
                ["makes 1570 MB with the old one there"]
            );
        }
        assert_eq!(
            remade_from(0x10, true),
            ["makes 1570 MB with the old one there"]
        );
        REMAKE.run(0x10, 1570, true);
        assert_eq!(RAN.with_borrow_mut(std::mem::take), ["makes 1570 MB"]);
    }

    #[test]
    fn windows_takes_a_real_pool_s_room_and_it_can_still_be_freed() {
        let heap = heap();
        assert!(com::evict(heap.as_ptr()));
        drop(heap);
    }

    #[test]
    fn each_making_of_the_pool_is_counted() {
        let before = times();
        // SAFETY: no game is set in a test, so nothing but the count runs.
        unsafe { on_make(0x10, 1570) };
        assert_eq!(times(), before + 1);
    }

    #[test]
    fn an_exe_the_mod_does_not_know_is_left_alone() {
        assert!(matches!(watch(), Err(InstallError::OtherBuild(_))));
        assert!(matches!(
            make_room_first(),
            Err(InstallError::OtherBuild(_))
        ));
        assert!(!ROOM_FIRST.load(Ordering::Acquire));
    }
}
