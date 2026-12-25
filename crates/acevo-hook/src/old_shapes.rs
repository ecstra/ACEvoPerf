//! How the physics deletes solid shapes it is done with, at each known
//! build's own spot. It takes a group of them out of its world and then
//! deletes them one after the other, thousands in one step (BUG-028). Here a
//! feature gets each group to delete where it does not hold the physics up.

use std::sync::OnceLock;

use acevo_sys::game::{self, OldShapes, layout};

use crate::guard::guard;
use crate::patch::{Cave, Image, PatchError, code, overwrite};
use crate::process::{read_memory, read_pointer};

/// The first function of a group of shapes, which deletes it and, with a 1,
/// frees its memory.
type Delete = unsafe extern "system-unwind" fn(group: usize, free: u32) -> usize;

/// What stands where the game deleted a group itself.
type Handed = unsafe extern "system-unwind" fn(group: usize);

/// Five bytes that do nothing, `nop dword ptr [rax+rax]`.
const FIVE_NOPS: [u8; 5] = [0x0F, 0x1F, 0x44, 0x00, 0x00];

/// A group of solid shapes that nothing in the game knows any more. It is
/// deleted as it is dropped, on whichever thread that is.
///
/// A group owns all its shapes and what they are made of. The physics engine
/// shares one thing between them all, a spare block of memory, which it
/// takes and puts back by an atomic exchange. The rest is the heap's.
#[derive(Debug)]
pub struct Group {
    address: usize,
}

impl Drop for Group {
    fn drop(&mut self) {
        let delete = read_pointer(self.address).and_then(read_pointer);
        let Some(delete) = delete.filter(|own| *own != 0) else {
            return;
        };
        // SAFETY: the first function of every group of shapes deletes it and takes these two, as the bytes checked at the install call it.
        let delete = unsafe { std::mem::transmute::<usize, Delete>(delete) };
        // SAFETY: the game handed the group out to be deleted, once, and this value is the only one that has it.
        unsafe { delete(self.address, 1) };
    }
}

/// Takes a group on the physics' thread and answers at once. One that is
/// dropped there is deleted there, as the game did it.
pub type Take = fn(Group);

/// Set before any call reaches the mod.
static TAKE: OnceLock<Take> = OnceLock::new();

/// Why the physics deletes its shapes itself as it always did.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error("the game's exe was not found in the process")]
    NoImage,
    #[error("the exe's build stamp could not be read")]
    NoStamp,
    #[error("the exe's build stamp is {0:#010X}, not a build whose patch spots the mod knows")]
    OtherBuild(u32),
    #[error("the mod does not know how {0} deletes solid shapes")]
    NotOnThisBuild(&'static str),
    #[error("the physics' old shapes are already looked after")]
    AlreadyInstalled,
    #[error(transparent)]
    Patch(#[from] PatchError),
}

/// Checks the build and every byte, then hands `take` each group the physics
/// is done with.
pub fn install(take: Take) -> Result<(), InstallError> {
    // the first install changed the bytes checked below
    if TAKE.get().is_some() {
        return Err(InstallError::AlreadyInstalled);
    }
    let image = Image::main().ok_or(InstallError::NoImage)?;
    let stamp = image.stamp().ok_or(InstallError::NoStamp)?;
    let build = game::build(stamp).ok_or(InstallError::OtherBuild(stamp))?;
    let old = build
        .old_shapes
        .as_ref()
        .ok_or(InstallError::NotOnThisBuild(build.name))?;
    check(image, old)?;
    if TAKE.set(take).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    let cave = Cave::reserve(image, code::JUMP_LEN)?;
    let ours: Handed = on_delete;
    cave.fill(&code::jump(ours as usize))?;
    let rva = old
        .group
        .checked_add(old.delete_at)
        .ok_or(PatchError::OutOfReach)?;
    let site = image.address(rva).ok_or(PatchError::OutOfReach)?;
    let call = code::call(site, cave.address()).ok_or(PatchError::OutOfReach)?;
    let (own, with) = replaced(old, call).ok_or(PatchError::OutOfReach)?;
    overwrite(image, rva, own, &with)?;
    Ok(())
}

/// The bytes that delete a group, and `call` in their place, filled up.
fn replaced(old: &OldShapes, call: [u8; 5]) -> Option<(&[u8], [u8; OldShapes::DELETE_LEN])> {
    let end = old.delete_at.checked_add(OldShapes::DELETE_LEN)?;
    let own = old.group_bytes.get(old.delete_at..end)?;
    let mut with = [code::NOP; OldShapes::DELETE_LEN];
    let (first, rest) = with.split_first_chunk_mut()?;
    *first = call;
    rest.copy_from_slice(&FIVE_NOPS);
    Some((own, with))
}

fn check(image: Image, old: &OldShapes) -> Result<(), PatchError> {
    image.check(&[
        (old.group, &old.group_bytes),
        (old.in_world, &old.in_world_bytes),
    ])
}

/// The physics is done with a group and would delete it here.
unsafe extern "system-unwind" fn on_delete(address: usize) {
    let group = Group { address };
    match TAKE.get() {
        // a failure in there drops the group, which deletes it here
        Some(take) if !in_world(address) => guard((), || take(group)),
        _ => drop(group),
    }
}

/// Whether the physics still has the group in its world. It takes each out
/// before it deletes any, and one that is still in may only go on its own
/// thread.
fn in_world(address: usize) -> bool {
    let mut byte = [1];
    let read = address
        .checked_add(layout::SHAPE_IN_WORLD)
        .is_some_and(|at| read_memory(at, &mut byte));
    !read || byte != [0]
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::thread::{self, ThreadId};

    use super::*;

    /// A group as far as the mod looks at it, its functions, its number and
    /// whether it is in the world.
    #[repr(C)]
    struct Made {
        functions: *const Delete,
        number: usize,
        between: [u8; layout::SHAPE_IN_WORLD - 16],
        in_world: u8,
    }

    static FUNCTIONS: [Delete; 1] = [delete];
    static DELETED: Mutex<Vec<(usize, u32, ThreadId)>> = Mutex::new(Vec::new());
    static TAKEN: Mutex<Vec<Group>> = Mutex::new(Vec::new());

    /// The number the feature fails on.
    const FAILS: usize = 13;

    unsafe extern "system-unwind" fn delete(group: usize, free: u32) -> usize {
        let number = number_of(group);
        let row = (number, free, thread::current().id());
        DELETED.lock().unwrap().push(row);
        group
    }

    fn number_of(group: usize) -> usize {
        read_pointer(group + 8).unwrap()
    }

    fn made(number: usize, in_world: u8) -> Made {
        Made {
            functions: FUNCTIONS.as_ptr(),
            number,
            between: [0; _],
            in_world,
        }
    }

    fn hand(made: &Made) {
        // SAFETY: the stand in for a group's first function only reads it, and every group outlives the test.
        unsafe { on_delete(std::ptr::from_ref(made).expose_provenance()) };
    }

    fn deleted() -> Vec<(usize, u32, ThreadId)> {
        std::mem::take(&mut *DELETED.lock().unwrap())
    }

    #[test]
    fn a_group_that_left_the_world_is_deleted_where_the_feature_drops_it() {
        let physics = thread::current().id();
        let groups = [made(1, 0), made(2, 0), made(3, 1), made(FAILS, 0)];
        let [one, two, still_in, failing] = &groups;

        // nobody takes them yet, so the game's own way
        hand(one);
        assert_eq!(deleted(), [(1, 1, physics)]);

        TAKE.set(|group| {
            assert_ne!(number_of(group.address), FAILS, "the mod's own work failed");
            TAKEN.lock().unwrap().push(group);
        })
        .unwrap();
        assert!(matches!(install(drop), Err(InstallError::AlreadyInstalled)));
        hand(one);
        hand(two);
        assert_eq!(deleted(), []);
        // one that is still in the world, and one the feature fails on, go right there
        hand(still_in);
        hand(failing);
        assert_eq!(deleted(), [(3, 1, physics), (FAILS, 1, physics)]);

        let taken = std::mem::take(&mut *TAKEN.lock().unwrap());
        let aside = thread::spawn(move || {
            drop(taken);
            thread::current().id()
        });
        let aside = aside.join().unwrap();
        assert_ne!(aside, physics);
        assert_eq!(deleted(), [(1, 1, aside), (2, 1, aside)]);
    }

    #[test]
    fn a_group_that_does_not_read_is_left_alone() {
        assert!(in_world(0));
        assert!(in_world(usize::MAX));
        drop(Group { address: 0 });
        let nothing = [0_usize; 9];
        drop(Group {
            address: std::ptr::from_ref(&nothing).addr(),
        });
    }

    #[test]
    fn the_call_and_what_fills_it_up_take_the_deleting_s_place() {
        let old = game::V0_10_2.old_shapes.as_ref().unwrap();
        let (own, with) = replaced(old, [0xE8, 1, 2, 3, 4]).unwrap();
        assert_eq!(own, [0x48, 0x8B, 0x01, 0xBA, 1, 0, 0, 0, 0xFF, 0x10]);
        assert_eq!(with, [0xE8, 1, 2, 3, 4, 0x0F, 0x1F, 0x44, 0, 0]);
    }

    #[test]
    fn a_program_whose_bytes_differ_is_left_alone() {
        // the test's own program has none of the game's code
        let old = game::V0_10_2.old_shapes.as_ref().unwrap();
        assert!(matches!(
            check(Image::main().unwrap(), old),
            Err(PatchError::BytesDiffer { rva }) if rva == old.group
        ));
    }
}
