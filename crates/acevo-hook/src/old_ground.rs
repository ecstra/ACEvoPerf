//! How the game drops a square of the free roam ground that is no longer
//! near, at each known build's own spot. The job that lays the ground out
//! does so, and every frame waits for that job (BUILD-048). Here a feature
//! gets the square's file to give back where nobody waits.

use std::ptr;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering};

use acevo_sys::game::{self, OldGround, layout};

use crate::guard::guard;
use crate::patch::{Cave, Image, PatchError, code, redirect_call};

/// Deletes all a square holds.
type Delete = unsafe extern "system-unwind" fn(square: usize);

/// One of the two functions of a shared count, which ends what it counts or
/// the count itself.
type End = unsafe extern "system-unwind" fn(count: usize);

/// A square's share of the file it was loaded from, a plain block of memory.
/// The share is given up as this is dropped, on whichever thread that is,
/// and whoever gives up the last one gives the block back to Windows.
#[derive(Debug)]
pub struct File {
    /// The shared count, as Microsoft's C++ library lays it out.
    count: usize,
}

impl Drop for File {
    fn drop(&mut self) {
        // SAFETY: the square held a share that this value took over, so the count is alive until it is given up here.
        let last = unsafe { give_up(self.count, layout::COUNT_SHARES) };
        if !last {
            return;
        }
        // SAFETY: the last share is gone, so what is counted goes too, by the first function in the count's table.
        unsafe { end(self.count, 0) };
        // SAFETY: all shares together hold one of the count itself, which the last of them gives up.
        if unsafe { give_up(self.count, layout::COUNT_ITSELF) } {
            // SAFETY: nobody knows the count any more, and its second function frees it.
            unsafe { end(self.count, 1) };
        }
    }
}

/// Gives up one of the number `at` bytes into the shared count, and answers
/// whether it was the last.
///
/// # Safety
/// `count` is a live shared count, and the caller owns what it gives up.
unsafe fn give_up(count: usize, at: usize) -> bool {
    let number = ptr::with_exposed_provenance_mut::<u32>(count.wrapping_add(at));
    // SAFETY: the count is alive, as the caller vouches, and the game changes its numbers by atomic additions alone.
    let number = unsafe { AtomicU32::from_ptr(number) };
    number.fetch_sub(1, Ordering::AcqRel) == 1
}

/// Calls the function of this number in the shared count's table.
///
/// # Safety
/// `count` is a shared count whose turn it is to be ended that way.
unsafe fn end(count: usize, number: usize) {
    // SAFETY: a shared count starts with the address of its table.
    let table = unsafe { ptr::with_exposed_provenance::<usize>(count).read() };
    let own = ptr::with_exposed_provenance::<End>(table).wrapping_add(number);
    // SAFETY: the table holds these two functions first, as the bytes checked at the install call them.
    let own = unsafe { own.read() };
    // SAFETY: both take the count alone.
    unsafe { own(count) };
}

/// Takes a file on the job's thread and answers at once. One that is dropped
/// there is given back there, as the game did it.
pub type Take = fn(File);

struct Installed {
    delete: Delete,
    take: Take,
}

/// Set before any call reaches the mod.
static INSTALLED: OnceLock<Installed> = OnceLock::new();

/// Why the game gives the files of its old ground back itself.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error("the game's exe was not found in the process")]
    NoImage,
    #[error("the exe's build stamp could not be read")]
    NoStamp,
    #[error("the exe's build stamp is {0:#010X}, not a build whose patch spots the mod knows")]
    OtherBuild(u32),
    #[error("the mod does not know how {0} drops its ground")]
    NotOnThisBuild(&'static str),
    #[error("the old ground is already looked after")]
    AlreadyInstalled,
    #[error(transparent)]
    Patch(#[from] PatchError),
}

/// Checks the build and every byte, then hands `take` the file of each
/// square the game drops.
pub fn install(take: Take) -> Result<(), InstallError> {
    let image = Image::main().ok_or(InstallError::NoImage)?;
    let stamp = image.stamp().ok_or(InstallError::NoStamp)?;
    let build = game::build(stamp).ok_or(InstallError::OtherBuild(stamp))?;
    let old = build
        .old_ground
        .as_ref()
        .ok_or(InstallError::NotOnThisBuild(build.name))?;
    check(image, old)?;
    let delete = image
        .address(old.drop.thunk)
        .ok_or(PatchError::OutOfReach)?;
    // SAFETY: the call checked above hands the thunk the square alone, and its answer is not read.
    let delete = unsafe { std::mem::transmute::<usize, Delete>(delete) };
    if INSTALLED.set(Installed { delete, take }).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    let ours: Delete = on_drop;
    let cave = Cave::reserve(image, code::JUMP_LEN)?;
    cave.fill(&code::jump(ours as usize))?;
    let call = old
        .drop
        .run
        .checked_add(old.drop.call_at)
        .ok_or(PatchError::OutOfReach)?;
    redirect_call(image, call, old.drop.thunk, cave.address())?;
    Ok(())
}

fn check(image: Image, old: &OldGround) -> Result<(), PatchError> {
    image.check(&[
        (old.drop.run, old.drop.bytes),
        (old.drop.thunk, &old.thunk_bytes),
        (old.delete, &old.delete_bytes),
    ])
}

/// The game drops a square. The file is taken out first, and the game
/// deletes the rest as it always did.
unsafe extern "system-unwind" fn on_drop(square: usize) {
    let Some(installed) = INSTALLED.get() else {
        return;
    };
    let place = square.wrapping_add(layout::SQUARE_FILE);
    let place = ptr::with_exposed_provenance_mut::<usize>(place);
    // SAFETY: the game is about to read the same word itself, and nobody else knows the square any more.
    let count = unsafe { place.replace(0) };
    // SAFETY: the game's own function with the argument the game passed, which passes over a square with no file.
    unsafe { (installed.delete)(square) };
    if count != 0 {
        let file = File { count };
        // a failure in there drops the file, which gives it back here
        guard((), || (installed.take)(file));
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::sync::atomic::AtomicUsize;
    use std::thread::{self, ThreadId};

    use super::*;

    /// A shared count as far as the game's code looks at it.
    #[repr(C)]
    struct Count {
        table: *const End,
        shares: AtomicU32,
        itself: AtomicU32,
        number: usize,
    }

    #[derive(Debug, PartialEq)]
    enum Told {
        /// The game deletes a square whose file it still sees or not.
        Deleted(bool),
        /// What is counted went, and the count itself.
        Gone(usize, ThreadId),
        Freed(usize, ThreadId),
    }

    static TABLE: [End; 2] = [gone, freed];
    static TOLD: Mutex<Vec<Told>> = Mutex::new(Vec::new());
    static KEPT: Mutex<Vec<File>> = Mutex::new(Vec::new());

    /// The number of the count the feature fails on.
    const FAILS: usize = 13;

    fn number_of(count: usize) -> usize {
        // SAFETY: every count of the test outlives it.
        unsafe { &*ptr::with_exposed_provenance::<Count>(count) }.number
    }

    unsafe extern "system-unwind" fn gone(count: usize) {
        let row = Told::Gone(number_of(count), thread::current().id());
        TOLD.lock().unwrap().push(row);
    }

    unsafe extern "system-unwind" fn freed(count: usize) {
        let row = Told::Freed(number_of(count), thread::current().id());
        TOLD.lock().unwrap().push(row);
    }

    unsafe extern "system-unwind" fn delete(square: usize) {
        // SAFETY: every square of the test is as long as the words the mod looks at.
        let file =
            unsafe { ptr::with_exposed_provenance::<usize>(square + layout::SQUARE_FILE).read() };
        TOLD.lock().unwrap().push(Told::Deleted(file != 0));
    }

    fn told() -> Vec<Told> {
        std::mem::take(&mut *TOLD.lock().unwrap())
    }

    fn count(number: usize, shares: u32, itself: u32) -> Count {
        Count {
            table: TABLE.as_ptr(),
            shares: AtomicU32::new(shares),
            itself: AtomicU32::new(itself),
            number,
        }
    }

    /// The game drops a square with this count.
    fn drop_square(count: Option<&Count>) {
        let square: [AtomicUsize; 24] = [const { AtomicUsize::new(0) }; 24];
        let own = count.map_or(0, |count| ptr::from_ref(count).expose_provenance());
        square[layout::SQUARE_FILE / 8].store(own, Ordering::Relaxed);
        // SAFETY: the stand in for the game's function reads one word of the square, which outlives the call.
        unsafe { on_drop(square.as_ptr().expose_provenance()) };
    }

    #[test]
    fn a_square_s_file_goes_where_the_feature_drops_it() {
        assert_eq!(layout::SQUARE_FILE % 8, 0);
        let installed = Installed {
            delete,
            take: |file| {
                assert_ne!(number_of(file.count), FAILS, "the mod's own work failed");
                KEPT.lock().unwrap().push(file);
            },
        };
        assert!(INSTALLED.set(installed).is_ok());
        let here = thread::current().id();

        // the job goes on, and the game sees no file in the square
        let only = count(1, 1, 1);
        drop_square(Some(&only));
        assert_eq!(told(), [Told::Deleted(false)]);
        let kept = std::mem::take(&mut *KEPT.lock().unwrap());
        let aside = thread::spawn(move || {
            drop(kept);
            thread::current().id()
        });
        let aside = aside.join().unwrap();
        assert_ne!(aside, here);
        assert_eq!(told(), [Told::Gone(1, aside), Told::Freed(1, aside)]);

        // one that something else of the game's still holds only loses a share
        let shared = count(2, 2, 1);
        drop_square(Some(&shared));
        KEPT.lock().unwrap().clear();
        assert_eq!(told(), [Told::Deleted(false)]);
        assert_eq!(shared.shares.load(Ordering::Relaxed), 1);
        assert_eq!(shared.itself.load(Ordering::Relaxed), 1);

        // and one whose count is still watched leaves the count behind
        let watched = count(3, 1, 2);
        drop_square(Some(&watched));
        KEPT.lock().unwrap().clear();
        assert_eq!(told(), [Told::Deleted(false), Told::Gone(3, here)]);
        assert_eq!(watched.itself.load(Ordering::Relaxed), 1);

        // a square with no file has nothing to hand over
        drop_square(None);
        assert_eq!(told(), [Told::Deleted(false)]);
        assert!(KEPT.lock().unwrap().is_empty());

        // one the feature fails on goes right there
        let failing = count(FAILS, 1, 1);
        drop_square(Some(&failing));
        assert_eq!(
            told(),
            [
                Told::Deleted(false),
                Told::Gone(FAILS, here),
                Told::Freed(FAILS, here)
            ]
        );
    }

    #[test]
    fn an_exe_whose_ground_nobody_knows_is_left_alone() {
        assert!(matches!(
            install(drop),
            Err(InstallError::OtherBuild(_) | InstallError::NoStamp)
        ));
    }

    #[test]
    fn a_program_whose_bytes_differ_is_left_alone() {
        // the test's own program has none of the game's code
        let old = game::V0_10_2.old_ground.as_ref().unwrap();
        assert!(matches!(
            check(Image::main().unwrap(), old),
            Err(PatchError::BytesDiffer { rva }) if rva == old.drop.run
        ));
    }
}
