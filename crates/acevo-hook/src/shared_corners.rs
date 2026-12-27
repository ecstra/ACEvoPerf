//! The lists that name the corners of the models' triangles, at each known
//! build's own spots. As the game makes one, a feature may give a second one
//! of the same length, which goes right behind it into the same buffer. So
//! the game loads it, counts it and frees it with its own.
//!
//! Draws that only write depth go by the second one, see `pass_draws`. All
//! else goes by the game's, and what the game reads back of a list says no
//! more than its own.

use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{OnceLock, PoisonError, RwLock};

use acevo_sys::game::{self, ModelLists, layout};

use crate::guard::guard;
use crate::pass_draws::{self, Indices, take_over};
use crate::patch::{Cave, Image, PatchError, code, redirect_call};

/// A level of a model's detail as the game makes its list.
#[derive(Clone, Copy, Debug)]
pub struct Model<'a> {
    /// The corners of its triangles, three for each.
    pub list: &'a [u16],
    /// The corners themselves, one behind the other, each this long.
    pub corners: &'a [u8],
    pub corner_bytes: usize,
    /// For each corner one of the outline its shadow is drawn by, or nothing
    /// where the model has none of its own.
    pub outline: &'a [u8],
}

/// What a feature does with each list, on the game's thread that makes it or
/// lets go of it.
#[derive(Clone, Copy, Debug)]
pub struct Policy {
    /// The second list of a model, or none. One of another length is not
    /// taken.
    pub share: fn(&Model) -> Option<Vec<u16>>,
    /// The game let go of a list with a second one of so many bytes.
    pub gone: fn(u64),
}

/// What the game keeps for a list.
#[repr(C)]
struct Holder {
    bytes: u64,
    format: u32,
    memory: *const c_void,
    buffer: *mut c_void,
    view: Indices,
}

const _: () = assert!(std::mem::offset_of!(Holder, bytes) == layout::LIST_BYTES);
const _: () = assert!(std::mem::offset_of!(Holder, view) == layout::LIST_VIEW);

/// A level of a model's detail in the game's memory, most of it pointers.
type Level = *const *const u8;

/// The game's own making of a list. It may throw, and an exception of its own
/// passes through the mod's frame to the game's handler.
type Make = unsafe extern "system-unwind" fn(
    holder: *mut Holder,
    memory: *const c_void,
    loads: *const c_void,
    numbers: *const u16,
    bytes: u64,
    wide: u32,
    name: *const c_void,
) -> *mut Holder;

type Gone = unsafe extern "system-unwind" fn(holder: *mut Holder);

struct Installed {
    make: Make,
    gone: Gone,
    policy: Policy,
}

/// Set before any call reaches the mod.
static INSTALLED: OnceLock<Installed> = OnceLock::new();

/// Where on the card a list with a second one behind it lies, and its bytes.
/// The game's threads that load models write here for a moment and the ones
/// that record draws read, and no call is made while it is held.
static LISTS: RwLock<Option<HashMap<u64, u32>>> = RwLock::new(None);

/// Whether every draw goes by the game's list for now.
static RESTING: AtomicBool = AtomicBool::new(false);

/// Why the models keep one list each.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error("the game's exe was not found in the process")]
    NoImage,
    #[error("the exe's build stamp could not be read")]
    NoStamp,
    #[error("the exe's build stamp is {0:#010X}, not a build whose patch spots the mod knows")]
    OtherBuild(u32),
    #[error("the mod does not know where {0} makes the lists of its models' corners")]
    NotOnThisBuild(&'static str),
    #[error("the models' corners are already shared")]
    AlreadyInstalled,
    #[error(transparent)]
    Draws(#[from] pass_draws::InstallError),
    #[error(transparent)]
    Patch(#[from] PatchError),
}

/// Checks the build and every byte, then has `policy` give each model a
/// second list.
pub fn install(policy: Policy) -> Result<(), InstallError> {
    // the first install changed the bytes checked below
    if INSTALLED.get().is_some() {
        return Err(InstallError::AlreadyInstalled);
    }
    let image = Image::main().ok_or(InstallError::NoImage)?;
    let stamp = image.stamp().ok_or(InstallError::NoStamp)?;
    let build = game::build(stamp).ok_or(InstallError::OtherBuild(stamp))?;
    let lists = build
        .model_lists
        .as_ref()
        .ok_or(InstallError::NotOnThisBuild(build.name))?;
    check(image, lists)?;
    // without the draws a second list would only take memory
    pass_draws::listen()?;
    let at = |rva: usize| image.address(rva).ok_or(PatchError::OutOfReach);
    let installed = Installed {
        // SAFETY: the start of the game's function, whose bytes are checked above, and the ones at its call show its seven arguments.
        make: unsafe { std::mem::transmute::<usize, Make>(at(lists.made.function)?) },
        // SAFETY: as above, with the holder alone.
        gone: unsafe { std::mem::transmute::<usize, Gone>(at(lists.gone.function)?) },
        policy,
    };
    if INSTALLED.set(installed).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    // the making goes last, so no second list is there that is not let go of
    let gone: Gone = on_gone;
    take_over(image, &lists.gone, gone as usize)?;
    let make: MakeWithLevel = on_make;
    let code = with_level(make as usize);
    let cave = Cave::reserve(image, code.len())?;
    cave.fill(&code)?;
    let call = lists
        .make
        .run
        .checked_add(lists.make.call_at)
        .ok_or(PatchError::OutOfReach)?;
    redirect_call(image, call, lists.make.thunk, cave.address())?;
    Ok(())
}

fn check(image: Image, lists: &ModelLists) -> Result<(), PatchError> {
    let mut runs: Vec<(usize, &[u8])> = vec![
        (lists.make.run, lists.make.bytes),
        (lists.bytes, &lists.bytes_bytes),
        (lists.view, &lists.view_bytes),
        (lists.fill, &lists.fill_bytes),
        (lists.source, &lists.source_bytes),
        (lists.bones, &lists.bones_bytes),
    ];
    for thunk in [&lists.made, &lists.gone] {
        runs.push((thunk.at, &thunk.jump));
        runs.push((thunk.function, thunk.bytes));
    }
    runs.extend(lists.corners.iter().map(|(at, bytes)| (*at, &bytes[..])));
    runs.extend(lists.steps.iter().map(|(at, bytes)| (*at, &bytes[..])));
    image.check(&runs)
}

/// Has every draw go by the game's list from now on, or by the second ones
/// again. A development build holds the two against each other.
pub fn rest(resting: bool) {
    RESTING.store(resting, Ordering::Relaxed);
}

/// The list of so many bytes at this address of the card has a second one
/// right behind it.
pub(crate) fn remember(at: u64, bytes: u32) {
    let mut lists = LISTS.write().unwrap_or_else(PoisonError::into_inner);
    lists.get_or_insert_default().insert(at, bytes);
}

/// The second list behind this one, where it has one.
pub(crate) fn second(first: Indices) -> Option<Indices> {
    if RESTING.load(Ordering::Relaxed) {
        return None;
    }
    let lists = LISTS.read().unwrap_or_else(PoisonError::into_inner);
    let bytes = *lists.as_ref()?.get(&first.at)?;
    let at = first.at.checked_add(u64::from(bytes))?;
    (bytes == first.bytes).then_some(Indices { at, ..first })
}

/// The game's making with the level it makes the list for behind it.
type MakeWithLevel = unsafe extern "system-unwind" fn(
    holder: *mut Holder,
    memory: *const c_void,
    loads: *const c_void,
    numbers: *const u16,
    bytes: u64,
    wide: u32,
    name: *const c_void,
    level: Level,
) -> *mut Holder;

/// Hands the level in `rsi` on to `make` as its eighth argument, whose place
/// the game leaves free at this call. It touches the stack in no other way,
/// so it needs no unwind data.
fn with_level(make: usize) -> Vec<u8> {
    const LEVEL: [u8; 5] = [0x48, 0x89, 0x74, 0x24, 0x40]; // mov [rsp+40h],rsi
    LEVEL.into_iter().chain(code::jump(make)).collect()
}

/// The game is about to make a list with numbers of 16 bits.
unsafe extern "system-unwind" fn on_make(
    holder: *mut Holder,
    memory: *const c_void,
    loads: *const c_void,
    numbers: *const u16,
    bytes: u64,
    wide: u32,
    name: *const c_void,
    level: Level,
) -> *mut Holder {
    let Some(installed) = INSTALLED.get() else {
        return ptr::null_mut();
    };
    // SAFETY: the level and the numbers are the game's, which its own function reads next, and nothing changes them meanwhile.
    let both = guard(None, || unsafe {
        with_second(&installed.policy, numbers, bytes, level)
    });
    let Some((both, own)) = both else {
        // SAFETY: the game's own function with the arguments the game passed.
        return unsafe { (installed.make)(holder, memory, loads, numbers, bytes, wide, name) };
    };
    let all = bytes.saturating_mul(2);
    // SAFETY: as above, with twice the bytes and the numbers for them, which the function copies before it answers.
    let made = unsafe { (installed.make)(holder, memory, loads, both.as_ptr(), all, wide, name) };
    if made.is_null() {
        return made;
    }
    // what the game reads of its list from here on is what it asked for
    // SAFETY: the holder is the one the game's function just filled, and only this thread knows it yet.
    unsafe { (*made).bytes = bytes };
    // SAFETY: as above.
    let view = unsafe { &mut (*made).view };
    view.bytes = own;
    remember(view.at, own);
    made
}

/// The game's numbers and the second list behind them, and the bytes of each,
/// where the policy gives the model one.
///
/// # Safety
///
/// `numbers` has this many bytes of whole numbers, and `level` is a level of
/// a model with its corners in the game's memory.
unsafe fn with_second(
    policy: &Policy,
    numbers: *const u16,
    bytes: u64,
    level: Level,
) -> Option<(Vec<u16>, u32)> {
    let own = u32::try_from(bytes).ok()?;
    let count = usize::try_from(own).ok()? / size_of::<u16>();
    if numbers.is_null() || level.is_null() {
        return None;
    }
    // SAFETY: as the caller's contract says.
    let list = unsafe { std::slice::from_raw_parts(numbers, count) };
    // SAFETY: as above.
    let model = unsafe { model_of(list, level) };
    let second = (policy.share)(&model).filter(|second| second.len() == count)?;
    Some(([list, &second].concat(), own))
}

/// # Safety
///
/// `level` is a level of a model with its corners in the game's memory, which
/// stay as they are for as long as the answer lives.
unsafe fn model_of(list: &[u16], level: Level) -> Model<'_> {
    let bones = level.wrapping_byte_add(layout::LEVEL_HAS_BONES);
    // SAFETY: the byte lies in the level, as the caller's contract says.
    let bones = unsafe { bones.cast::<u8>().read() } != 0;
    let source = level.wrapping_byte_add(layout::LEVEL_SOURCE);
    // SAFETY: as above, for the pointer.
    let source = unsafe { source.cast::<Level>().read() };
    let source = if source.is_null() { level } else { source };
    let (corners, corner_bytes) = if bones {
        (
            layout::LEVEL_CORNERS_WITH_BONES,
            layout::CORNER_WITH_BONES_BYTES,
        )
    } else {
        (layout::LEVEL_CORNERS, layout::CORNER_BYTES)
    };
    Model {
        list,
        // SAFETY: the level that has the corners is one like the first, with the start and the end of each kind.
        corners: unsafe { all_of(source.wrapping_byte_add(corners)) },
        corner_bytes,
        // SAFETY: as above.
        outline: unsafe { all_of(source.wrapping_byte_add(layout::LEVEL_OUTLINES)) },
    }
}

/// The bytes between the two pointers at `range`, none where there are none.
///
/// # Safety
///
/// The start and the end of live bytes stand there, or two nulls.
unsafe fn all_of<'a>(range: Level) -> &'a [u8] {
    // SAFETY: as the caller's contract says.
    let [start, end] = unsafe { range.cast::<[*const u8; 2]>().read() };
    let bytes = end.addr().saturating_sub(start.addr());
    if start.is_null() || bytes == 0 {
        return &[];
    }
    // SAFETY: as the caller's contract says.
    unsafe { std::slice::from_raw_parts(start, bytes) }
}

/// The game lets go of a list. Its memory is given back some frames later, so
/// what is recorded already may still draw by it.
unsafe extern "system-unwind" fn on_gone(holder: *mut Holder) {
    let Some(installed) = INSTALLED.get() else {
        return;
    };
    // SAFETY: the holder is the game's, which its own function reads next.
    let at = unsafe { (*holder).view.at };
    let forgotten = {
        let mut lists = LISTS.write().unwrap_or_else(PoisonError::into_inner);
        lists.as_mut().and_then(|lists| lists.remove(&at))
    };
    if let Some(bytes) = forgotten {
        guard((), || (installed.policy.gone)(u64::from(bytes)));
    }
    // SAFETY: the game's own function with its own argument.
    unsafe { (installed.gone)(holder) };
}

#[cfg(test)]
mod tests;
