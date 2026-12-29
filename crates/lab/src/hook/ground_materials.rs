//! The materials of the free roam ground, at each known build's own spots.
//! Once a frame the game sets the ground's own values, and there a listener
//! gets every material as the game holds it, with the numbers of its
//! textures. The writes of all materials to the card pass one call, and
//! there it hears what is written where. Nothing here changes what the game
//! does.

pub mod places;
mod read;

use std::sync::OnceLock;

use engine::guard::guard;
use engine::patch::PatchError;
use engine::process::read_words;
use game::{Unknown, running};

use self::places::Places;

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

/// The ground as the game draws it in a frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ground {
    pub materials: Vec<GroundMaterial>,
    /// Its own values, which hold the table that leads to the materials'.
    pub own: GroundMaterial,
}

/// Who hears of it, on the game's own threads, so it answers at once.
#[derive(Clone, Copy, Debug)]
pub struct Listener {
    pub frame: fn(Ground),
    pub written: fn(&Written),
}

struct Installed {
    set: Set,
    upload: Upload,
    listener: Listener,
}

/// Set before any call reaches the mod.
static INSTALLED: OnceLock<Installed> = OnceLock::new();

/// Why nothing is heard of the ground's materials.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error(transparent)]
    Game(#[from] Unknown),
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
    let (image, version) = running()?;
    let ground = Places::of(version).ok_or(InstallError::NotOnThisBuild(version.name()))?;
    image.check(&[
        ground.set.place(),
        (ground.list, &ground.list_bytes),
        (ground.find, &ground.find_bytes),
        ground.upload.place(),
    ])?;
    let set = image.at(ground.set.thunk)?;
    let upload = image.at(ground.upload.thunk)?;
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
    ground.set.go_to_ours(image, ours as usize)?;
    let ours: Upload = on_upload;
    ground.upload.go_to_ours(image, ours as usize)?;
    Ok(())
}

unsafe extern "system-unwind" fn on_set(values: usize, from: usize, at: usize, bytes: usize) {
    let Some(installed) = INSTALLED.get() else {
        return;
    };
    // SAFETY: the game's own function with the arguments the game passed.
    unsafe { (installed.set)(values, from, at, bytes) };
    guard((), || {
        let materials = from
            .checked_sub(places::GROUND_VALUES)
            .and_then(read::materials);
        if let Some((materials, own)) = materials.zip(read::own(values)) {
            (installed.listener.frame)(Ground { materials, own });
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
        owner: at.checked_sub(places::ON_CARD_AT)?,
        at: place,
        bytes: u64::try_from(bytes).ok()?,
    })
}
