//! The lists that name the corners of the models' triangles, at each known
//! build's own spots. As the game makes one, features may have more go right
//! behind it into the same buffer. So the game loads it, counts it and frees
//! it with its own, and what the game reads back of a list says no more than
//! its own.
//!
//! - A second list of the same length, by which draws go that only write
//!   depth, see `pass_draws`. All else goes by the game's.
//! - A box around each few triangles in a row, by which `visible_triangles`
//!   leaves all of them out at once.

use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{OnceLock, PoisonError, RwLock};

use acevo_sys::game::{self, CallSpot, ModelLists, layout};

use crate::guard::guard;
use crate::pass_draws::{self, Indices, take_over};
use crate::patch::{Cave, Image, PatchError, code, redirect_call};

/// A level of a model's detail as the game makes its list, whose numbers have
/// 16 bits or 32.
#[derive(Clone, Copy, Debug)]
pub struct Model<'a, Number = u16> {
    /// The corners of its triangles, three for each.
    pub list: &'a [Number],
    /// The corners themselves, one behind the other, each this long.
    pub corners: &'a [u8],
    pub corner_bytes: usize,
    /// For each corner one of the outline its shadow is drawn by, or nothing
    /// where the model has none of its own. The card may bend a model that
    /// has them by itself.
    pub outline: &'a [u8],
}

/// How a feature gives a list a second one, on the game's thread that makes
/// it or lets go of it.
#[derive(Clone, Copy, Debug)]
pub struct Sharing {
    /// The second list of a model, or none. One of another length is not
    /// taken.
    pub share: fn(&Model) -> Option<Vec<u16>>,
    /// The game let go of a list with a second one of so many bytes.
    pub gone: fn(u64),
}

/// How many triangles in a row have a box, the last of them maybe fewer.
pub const BLOCK: usize = 32;

/// The least and the most of each coordinate their corners have.
pub type Around = [[f32; 3]; 2];

/// How a feature gives a list its boxes, on the same threads.
#[derive(Clone, Copy, Debug)]
pub struct Boxing {
    /// The boxes of a model whose list has numbers of 16 bits, one for each
    /// block, or none. Too many or too few are not taken.
    pub short: fn(&Model) -> Option<Vec<Around>>,
    /// The same with 32.
    pub long: fn(&Model<u32>) -> Option<Vec<Around>>,
    /// The game let go of a list with so many bytes of boxes.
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
    numbers: *const c_void,
    bytes: u64,
    wide: u32,
    name: *const c_void,
) -> *mut Holder;

type Gone = unsafe extern "system-unwind" fn(holder: *mut Holder);

struct Installed {
    make: Make,
    gone: Gone,
}

/// Set before any call reaches the mod.
static INSTALLED: OnceLock<Installed> = OnceLock::new();

/// Whether the game's calls all go to the mod.
static PATCHED: AtomicBool = AtomicBool::new(false);

static SHARING: OnceLock<Sharing> = OnceLock::new();
static BOXING: OnceLock<Boxing> = OnceLock::new();

/// What lies behind a list in its buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Behind {
    /// The bytes of the list itself.
    pub(crate) own: u32,
    /// Whether a second one of as many starts there.
    pub(crate) second: bool,
    pub(crate) boxes: Option<Boxes>,
}

/// Where its boxes are, and what they are around.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Boxes {
    /// How far behind the start of the list they start, in bytes, and how
    /// many they take.
    pub(crate) at: u32,
    pub(crate) bytes: u32,
    /// The card's address of the corners they were made of.
    pub(crate) corners: u64,
}

/// What lies behind each list that has more, by where on the card the list
/// is. The game's threads that load models write here for a moment and the
/// ones that record draws read, and no call is made while it is held.
static LISTS: RwLock<Option<HashMap<u64, Behind>>> = RwLock::new(None);

/// Whether every draw goes by the game's list for now, and whether none is
/// checked by its boxes.
static RESTING: AtomicBool = AtomicBool::new(false);
static BOXES_RESTING: AtomicBool = AtomicBool::new(false);

/// Why the models' lists have nothing behind them.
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
    #[error("something is put behind the lists of the models' corners already")]
    AlreadyInstalled,
    #[error(transparent)]
    Draws(#[from] pass_draws::InstallError),
    #[error(transparent)]
    Patch(#[from] PatchError),
}

/// Checks the build and every byte, then has each model get a second list
/// from here on.
pub fn install_sharing(sharing: Sharing) -> Result<(), InstallError> {
    // without the draws a second list would only take memory
    pass_draws::listen()?;
    patched()?;
    if SHARING.set(sharing).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    Ok(())
}

/// The same for the boxes.
pub fn install_boxing(boxing: Boxing) -> Result<(), InstallError> {
    patched()?;
    if BOXING.set(boxing).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    Ok(())
}

/// The game's functions, taken over by the first who asks for them.
fn patched() -> Result<(), InstallError> {
    if INSTALLED.get().is_none() {
        patch()?;
        PATCHED.store(true, Ordering::Release);
    }
    // where the patching failed half way the bytes are no longer the game's
    let whole = PATCHED.load(Ordering::Acquire);
    whole.then_some(()).ok_or(InstallError::AlreadyInstalled)
}

fn patch() -> Result<(), InstallError> {
    let image = Image::main().ok_or(InstallError::NoImage)?;
    let stamp = image.stamp().ok_or(InstallError::NoStamp)?;
    let build = game::build(stamp).ok_or(InstallError::OtherBuild(stamp))?;
    let lists = build
        .model_lists
        .as_ref()
        .ok_or(InstallError::NotOnThisBuild(build.name))?;
    check(image, lists)?;
    let at = |rva: usize| image.address(rva).ok_or(PatchError::OutOfReach);
    let installed = Installed {
        // SAFETY: the start of the game's function, whose bytes are checked above, and the ones at its calls show its seven arguments.
        make: unsafe { std::mem::transmute::<usize, Make>(at(lists.made.function)?) },
        // SAFETY: as above, with the holder alone.
        gone: unsafe { std::mem::transmute::<usize, Gone>(at(lists.gone.function)?) },
    };
    if INSTALLED.set(installed).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    // the making goes last, so nothing is put behind a list that is not let go of
    let gone: Gone = on_gone;
    take_over(image, &lists.gone, gone as usize)?;
    let make: MakeWithLevel = on_make;
    let code = with_level(make as usize);
    let cave = Cave::reserve(image, code.len())?;
    cave.fill(&code)?;
    for own in &lists.make {
        let CallSpot { run, call_at, .. } = own;
        let call = run.checked_add(*call_at).ok_or(PatchError::OutOfReach)?;
        redirect_call(image, call, own.thunk, cave.address())?;
    }
    Ok(())
}

fn check(image: Image, lists: &ModelLists) -> Result<(), PatchError> {
    let mut runs: Vec<(usize, &[u8])> = vec![
        (lists.bytes, &lists.bytes_bytes),
        (lists.view, &lists.view_bytes),
        (lists.fill, &lists.fill_bytes),
        (lists.source, &lists.source_bytes),
        (lists.bones, &lists.bones_bytes),
        (lists.corners_view, &lists.corners_view_bytes),
        (lists.corners_fill, &lists.corners_fill_bytes),
    ];
    runs.extend(lists.make.iter().map(|make| (make.run, make.bytes)));
    for thunk in [&lists.made, &lists.gone] {
        runs.push((thunk.at, &thunk.jump));
        runs.push((thunk.function, thunk.bytes));
    }
    runs.extend(lists.corners.iter().map(|(at, bytes)| (*at, &bytes[..])));
    runs.extend(lists.steps.iter().map(|(at, bytes)| (*at, &bytes[..])));
    runs.extend(lists.on_card.iter().map(|(at, bytes)| (*at, &bytes[..])));
    image.check(&runs)
}

/// Has every draw go by the game's list from now on, or by the second ones
/// again. A development build holds the two against each other.
pub fn rest(resting: bool) {
    RESTING.store(resting, Ordering::Relaxed);
}

/// The same for the boxes, which nobody asks while they rest.
pub fn rest_boxes(resting: bool) {
    BOXES_RESTING.store(resting, Ordering::Relaxed);
}

/// The list at this address of the card has this behind it.
pub(crate) fn remember(at: u64, behind: Behind) {
    let mut lists = LISTS.write().unwrap_or_else(PoisonError::into_inner);
    lists.get_or_insert_default().insert(at, behind);
}

/// What lies behind this list, if anything does.
fn behind(list: Indices) -> Option<Behind> {
    let lists = LISTS.read().unwrap_or_else(PoisonError::into_inner);
    let behind = *lists.as_ref()?.get(&list.at)?;
    (behind.own == list.bytes).then_some(behind)
}

/// The second list behind this one, where it has one.
pub(crate) fn second(first: Indices) -> Option<Indices> {
    if RESTING.load(Ordering::Relaxed) {
        return None;
    }
    let own = behind(first).filter(|own| own.second)?.own;
    let at = first.at.checked_add(u64::from(own))?;
    Some(Indices { at, ..first })
}

/// How far behind the start of this list its boxes start, where it has any
/// and they are around the corners at this address of the card.
pub(crate) fn boxes(list: Indices, corners: u64) -> Option<u32> {
    if BOXES_RESTING.load(Ordering::Relaxed) {
        return None;
    }
    let boxes = behind(list)?.boxes?;
    (boxes.corners == corners).then_some(boxes.at)
}

/// The game's making with the level it makes the list for behind it.
type MakeWithLevel = unsafe extern "system-unwind" fn(
    holder: *mut Holder,
    memory: *const c_void,
    loads: *const c_void,
    numbers: *const c_void,
    bytes: u64,
    wide: u32,
    name: *const c_void,
    level: Level,
) -> *mut Holder;

/// Hands the level in `rsi` on to `make` as its eighth argument, whose place
/// the game leaves free at both calls. It touches the stack in no other way,
/// so it needs no unwind data.
fn with_level(make: usize) -> Vec<u8> {
    const LEVEL: [u8; 5] = [0x48, 0x89, 0x74, 0x24, 0x40]; // mov [rsp+40h],rsi
    LEVEL.into_iter().chain(code::jump(make)).collect()
}

/// The game is about to make a list.
unsafe extern "system-unwind" fn on_make(
    holder: *mut Holder,
    memory: *const c_void,
    loads: *const c_void,
    numbers: *const c_void,
    bytes: u64,
    wide: u32,
    name: *const c_void,
    level: Level,
) -> *mut Holder {
    let Some(installed) = INSTALLED.get() else {
        return ptr::null_mut();
    };
    // SAFETY: the level and the numbers are the game's, which its own function reads next, and nothing changes them meanwhile.
    let more = guard(None, || unsafe { with_more(numbers, bytes, wide, level) });
    let Some((all, behind)) = more else {
        // SAFETY: the game's own function with the arguments the game passed.
        return unsafe { (installed.make)(holder, memory, loads, numbers, bytes, wide, name) };
    };
    let (start, length) = (all.as_ptr().cast(), all.len() as u64);
    // SAFETY: as above, with more bytes and the numbers for them, which the function copies before it answers.
    let made = unsafe { (installed.make)(holder, memory, loads, start, length, wide, name) };
    if made.is_null() {
        return made;
    }
    // what the game reads of its list from here on is what it asked for
    // SAFETY: the holder is the one the game's function just filled, and only this thread knows it yet.
    unsafe { (*made).bytes = bytes };
    // SAFETY: as above.
    let view = unsafe { &mut (*made).view };
    view.bytes = behind.own;
    remember(view.at, behind);
    made
}

/// The bytes of the game's list and of all that goes behind it, or none where
/// nothing does.
///
/// # Safety
///
/// `numbers` has this many bytes of whole numbers, of 32 bits each where
/// `wide` is one, and `level` is a level of a model with its corners in the
/// game's memory.
unsafe fn with_more(
    numbers: *const c_void,
    bytes: u64,
    wide: u32,
    level: Level,
) -> Option<(Vec<u8>, Behind)> {
    let own = u32::try_from(bytes).ok()?;
    let length = usize::try_from(own).ok()?;
    if numbers.is_null() || level.is_null() {
        return None;
    }
    let (second, around) = match wide {
        0 => {
            // SAFETY: as the caller's contract says.
            let list = unsafe { std::slice::from_raw_parts(numbers.cast(), length / 2) };
            // SAFETY: as above.
            let model = unsafe { model_of(list, level) };
            (second_of(&model), boxes_of(&model, |boxing| boxing.short))
        }
        1 => {
            // SAFETY: as the caller's contract says.
            let list = unsafe { std::slice::from_raw_parts(numbers.cast(), length / 4) };
            // SAFETY: as above.
            let model = unsafe { model_of(list, level) };
            (None, boxes_of(&model, |boxing| boxing.long))
        }
        _ => return None,
    };
    // SAFETY: as above.
    let corners = around
        .as_ref()
        .and_then(|_| unsafe { corners_on_card(level) });
    if second.is_none() && corners.is_none() {
        return None;
    }
    // SAFETY: as above, and any byte is one.
    let mut all = unsafe { std::slice::from_raw_parts(numbers.cast(), length) }.to_vec();
    if let Some(second) = &second {
        all.extend_from_slice(bytes_of(second));
    }
    let mut boxes = None;
    if let (Some(around), Some(corners)) = (around, corners) {
        // the shaders read words
        all.resize(all.len().next_multiple_of(size_of::<u32>()), 0);
        let around = bytes_of(&around);
        boxes = Some(Boxes {
            at: u32::try_from(all.len()).ok()?,
            bytes: u32::try_from(around.len()).ok()?,
            corners,
        });
        all.extend_from_slice(around);
    }
    let behind = Behind {
        own,
        second: second.is_some(),
        boxes,
    };
    Some((all, behind))
}

/// The second list a model gets.
fn second_of(model: &Model) -> Option<Vec<u16>> {
    let share = SHARING.get()?.share;
    guard(None, || share(model)).filter(|second| second.len() == model.list.len())
}

/// The boxes it gets, by the feature's own way for its kind of numbers.
fn boxes_of<Number>(
    model: &Model<Number>,
    way: impl FnOnce(&Boxing) -> fn(&Model<Number>) -> Option<Vec<Around>>,
) -> Option<Vec<Around>> {
    let around = way(BOXING.get()?);
    let blocks = (model.list.len() / 3).div_ceil(BLOCK);
    guard(None, || around(model)).filter(|boxes| !boxes.is_empty() && boxes.len() == blocks)
}

/// What is plain numbers from its first byte to its last.
///
/// # Safety
///
/// It has no byte that is not part of a number.
unsafe trait Numbers {}

// SAFETY: a number.
unsafe impl Numbers for u16 {}
// SAFETY: six numbers of the same size.
unsafe impl Numbers for Around {}

fn bytes_of<T: Numbers>(of: &[T]) -> &[u8] {
    // SAFETY: all of its bytes are parts of numbers, as the trait's contract says, and live as long as it does.
    unsafe { std::slice::from_raw_parts(of.as_ptr().cast(), size_of_val(of)) }
}

/// # Safety
///
/// `level` is a level of a model with its corners in the game's memory, which
/// stay as they are for as long as the answer lives.
unsafe fn model_of<Number>(list: &[Number], level: Level) -> Model<'_, Number> {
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

/// The card's address of the corners the level is drawn with, which the game
/// has made by the time it makes the list.
///
/// # Safety
///
/// `level` is a level of a model.
unsafe fn corners_on_card(level: Level) -> Option<u64> {
    let holder = level.wrapping_byte_add(layout::LEVEL_ON_CARD);
    // SAFETY: the pointer lies in the level, as the caller's contract says.
    let holder = unsafe { holder.cast::<*const u64>().read() };
    if holder.is_null() {
        return None;
    }
    let view = holder.wrapping_byte_add(layout::CORNERS_VIEW);
    // SAFETY: the holder is one the game made for corners, whose view starts with their address.
    let at = unsafe { view.read() };
    (at != 0).then_some(at)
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
    if let Some(Behind { own, second, boxes }) = forgotten {
        if let Some(sharing) = SHARING.get().filter(|_| second) {
            guard((), || (sharing.gone)(u64::from(own)));
        }
        if let (Some(boxing), Some(boxes)) = (BOXING.get(), boxes) {
            guard((), || (boxing.gone)(u64::from(boxes.bytes)));
        }
    }
    // SAFETY: the game's own function with its own argument.
    unsafe { (installed.gone)(holder) };
}

#[cfg(test)]
mod tests;
