//! Where the physics engine takes the place of the list it writes its finds
//! on the ground into, at each known build's own spot. The game's own list
//! lies in the ground and is one for all threads. Here each thread that comes
//! by gets the place of a list of its own, which it writes and reads back
//! before it leaves the engine's function.

use std::cell::{Cell, UnsafeCell};
use std::sync::atomic::{AtomicU32, Ordering};

use engine::guard::guard;
use engine::patch::code::jump;
use engine::patch::{Cave, PatchError};
use game::{Unknown, running};

use super::places::{LIST, LIST_BYTES, Places};

/// The one instruction in front of the way to the mod, `mov rcx,rax`, which
/// hands it the ground's own data.
const PASSES_DATA: [u8; 3] = [0x48, 0x8B, 0xC8];

/// Answers where the list is, for the ground's own `data`.
type Place = extern "system" fn(data: usize) -> usize;

/// A list as long as the game's own, whose numbers are of 64 bits.
#[repr(C, align(16))]
struct List([u64; LIST_BYTES / 8]);

thread_local! {
    static OWN: UnsafeCell<List> = const { UnsafeCell::new(List([0; LIST_BYTES / 8])) };
    static CAME: Cell<bool> = const { Cell::new(false) };
}

/// The threads that came by.
static THREADS: AtomicU32 = AtomicU32::new(0);

/// Why all threads share the ground's one list.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error(transparent)]
    Game(#[from] Unknown),
    #[error("the mod does not know where {0} looks for the ground below a tyre")]
    NotOnThisBuild(&'static str),
    #[error(transparent)]
    Patch(#[from] PatchError),
}

/// Checks the build and every byte, then hands out the lists.
// #[gamma::skip(reason = "only the game's own exe has the bytes this changes")]
pub fn install() -> Result<(), InstallError> {
    let (image, version) = running()?;
    let ground = Places::of(version).ok_or(InstallError::NotOnThisBuild(version.name()))?;
    image.check(&[ground.list.place(), ground.most, ground.each])?;
    let ours: Place = on_place;
    let cave = Cave::with(image, &[&PASSES_DATA[..], &jump(ours as usize)].concat())?;
    ground.list.call_instead(image, cave.address())?;
    Ok(())
}

/// How many threads came by.
pub fn threads() -> u32 {
    THREADS.load(Ordering::Relaxed)
}

/// Any thread of the physics is about to look for the ground.
extern "system" fn on_place(data: usize) -> usize {
    guard(data.wrapping_add(LIST), || {
        if !CAME.replace(true) {
            THREADS.fetch_add(1, Ordering::Relaxed);
        }
        OWN.with(|list| list.get().expose_provenance())
    })
}

#[cfg(test)]
mod tests {
    use std::sync::Barrier;
    use std::thread;

    use super::*;

    #[test]
    fn threads_at_the_same_ground_have_lists_apart() {
        const COUNT: usize = 6;
        // all at once, so no list is that of a thread which is gone
        let all_came = Barrier::new(COUNT);
        let mut places = thread::scope(|scope| {
            let threads: Vec<_> = (0..COUNT)
                .map(|_| {
                    scope.spawn(|| {
                        let place = on_place(0x1000);
                        all_came.wait();
                        assert_eq!(on_place(0x1000), place);
                        // however often, it is one thread
                        assert_eq!(on_place(0x2000), place);
                        place
                    })
                })
                .collect();
            let places = threads.into_iter().map(|thread| thread.join().unwrap());
            places.collect::<Vec<_>>()
        });
        places.sort_unstable();
        for pair in places.windows(2) {
            assert!(pair[1] - pair[0] >= LIST_BYTES, "{pair:X?}");
        }
        for place in places {
            // neither in the ground nor where the engine's numbers may not lie
            assert!(place > 0x1000 + LIST);
            assert_eq!(place % 16, 0);
        }
        // each is counted once, and there is no other test that comes by
        assert_eq!(threads(), u32::try_from(COUNT).unwrap());
    }
}
