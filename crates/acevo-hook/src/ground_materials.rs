//! The materials of the free roam ground, at each known build's own spots.
//! Once a frame the game sets the ground's own values, and there a listener
//! gets every material as the game holds it, with the numbers of its
//! textures, on one frame in eight. The writes of all materials to the card pass one call, and there
//! it hears what is written where. Nothing here changes what the game does.

mod read;

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering};

use acevo_sys::game::{self, layout};

use crate::guard::guard;
use crate::patch::{Cave, Image, PatchError, code, redirect_call};
use crate::process::read_words;

pub use read::GroundMaterial;

/// The game's own setting of values. It may throw, and an exception of its
/// own passes through the mod's frames to the game's handler, here and below.
type Set = unsafe extern "system-unwind" fn(values: usize, from: usize, at: usize, bytes: usize);

/// The game's own writing into the card's material memory, which it queues.
type Upload = unsafe extern "system-unwind" fn(
    memory: usize,
    at: usize,
    values: usize,
    bytes: usize,
    offset: usize,
);

/// A material's values on their way to the card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Written {
    /// What the values are on the card, which tells one material from
    /// another.
    pub owner: usize,
    /// Where they go in the memory all materials share, and their length.
    pub at: u64,
    pub bytes: u64,
}

/// Who hears of it, on the game's own threads, so it answers at once.
#[derive(Clone, Copy, Debug)]
pub struct Listener {
    pub frame: fn(Vec<GroundMaterial>),
    pub written: fn(&Written),
}

struct Installed {
    set: Set,
    upload: Upload,
    listener: Listener,
}

/// Set before any call reaches the mod.
static INSTALLED: OnceLock<Installed> = OnceLock::new();

/// The materials are read on one frame in so many, since reading them takes
/// some 50 microseconds and a measured run should not feel it.
const EVERY: u32 = 8;

static FRAMES: AtomicU32 = AtomicU32::new(0);

/// Why nothing is heard of the ground's materials.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error("the game's exe was not found in the process")]
    NoImage,
    #[error("the exe's build stamp could not be read")]
    NoStamp,
    #[error("the exe's build stamp is {0:#010X}, not a build whose patch spots the mod knows")]
    OtherBuild(u32),
    #[error("the mod does not know where {0} keeps its ground's materials")]
    NotOnThisBuild(&'static str),
    #[error("the ground's materials are already watched")]
    AlreadyInstalled,
    #[error(transparent)]
    Patch(#[from] PatchError),
}

/// Checks the build and every byte, then tells `listener` of the ground's
/// materials once a frame and of every write to the card's material memory.
pub fn install(listener: Listener) -> Result<(), InstallError> {
    let image = Image::main().ok_or(InstallError::NoImage)?;
    let stamp = image.stamp().ok_or(InstallError::NoStamp)?;
    let build = game::build(stamp).ok_or(InstallError::OtherBuild(stamp))?;
    let ground = build
        .ground_materials
        .as_ref()
        .ok_or(InstallError::NotOnThisBuild(build.name))?;
    image.check(&[
        (ground.set.run, ground.set.bytes),
        (ground.list, &ground.list_bytes),
        (ground.find, &ground.find_bytes),
        (ground.upload.run, ground.upload.bytes),
    ])?;
    let set = image
        .address(ground.set.thunk)
        .ok_or(PatchError::OutOfReach)?;
    let upload = image
        .address(ground.upload.thunk)
        .ok_or(PatchError::OutOfReach)?;
    let installed = Installed {
        // SAFETY: the thunk goes to the game's function that sets values, and the bytes checked before its call show all four arguments.
        set: unsafe { std::mem::transmute::<usize, Set>(set) },
        // SAFETY: the thunk goes to the game's function that queues a write, and the bytes checked before its call show all five arguments.
        upload: unsafe { std::mem::transmute::<usize, Upload>(upload) },
        listener,
    };
    if INSTALLED.set(installed).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    let ours: Set = on_set;
    let set_jump = code::jump(ours as usize);
    let ours: Upload = on_upload;
    let upload_jump = code::jump(ours as usize);
    for (spot, jump) in [(&ground.set, set_jump), (&ground.upload, upload_jump)] {
        let cave = Cave::reserve(image, code::JUMP_LEN)?;
        cave.fill(&jump)?;
        let call = spot
            .run
            .checked_add(spot.call_at)
            .ok_or(PatchError::OutOfReach)?;
        redirect_call(image, call, spot.thunk, cave.address())?;
    }
    Ok(())
}

unsafe extern "system-unwind" fn on_set(values: usize, from: usize, at: usize, bytes: usize) {
    let Some(installed) = INSTALLED.get() else {
        return;
    };
    // SAFETY: the game's own function with the arguments the game passed.
    unsafe { (installed.set)(values, from, at, bytes) };
    if !FRAMES.fetch_add(1, Ordering::Relaxed).is_multiple_of(EVERY) {
        return;
    }
    guard((), || {
        let materials = from
            .checked_sub(layout::GROUND_VALUES)
            .and_then(read::materials);
        if let Some(materials) = materials {
            (installed.listener.frame)(materials);
        }
    });
}

unsafe extern "system-unwind" fn on_upload(
    memory: usize,
    at: usize,
    values: usize,
    bytes: usize,
    offset: usize,
) {
    let Some(installed) = INSTALLED.get() else {
        return;
    };
    guard((), || {
        if let Some(written) = written(at, bytes) {
            (installed.listener.written)(&written);
        }
    });
    // SAFETY: the game's own function with the arguments the game passed.
    unsafe { (installed.upload)(memory, at, values, bytes, offset) };
}

/// What a write is, from the address of its place, which lies in what the
/// values are on the card.
fn written(at: usize, bytes: usize) -> Option<Written> {
    let [place] = read_words(at)?;
    Some(Written {
        owner: at.checked_sub(layout::ON_CARD_AT)?,
        at: place,
        bytes: u64::try_from(bytes).ok()?,
    })
}
