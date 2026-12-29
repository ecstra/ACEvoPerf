//! The pictures the game's menus hold, read for the diagnostics at each known
//! build's own spots. Once a frame the game steps its menus. Its calls of
//! that step are pointed at a stub that keeps the interface object, so what
//! hangs on it can be read from then on.

pub mod places;
mod read;

pub use read::{EnginePictures, MenuPictures};

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use engine::patch::{Cave, PatchError};
use game::pools::stub;
use game::{Unknown, running};

use self::places::Places;

/// Where the stub keeps the interface object, and behind it the step's third
/// argument, which nothing reads. The game's thread writes them through the
/// stub, and the diagnostics read them.
static SLOTS: [AtomicUsize; 2] = [const { AtomicUsize::new(0) }; 2];

static INSTALLED: AtomicBool = AtomicBool::new(false);

/// Why the menu's pictures go unread.
#[derive(Debug, thiserror::Error)]
pub enum CaptureError {
    #[error(transparent)]
    Game(#[from] Unknown),
    #[error("the mod does not know where {0} keeps its menu's pictures")]
    NotOnThisBuild(&'static str),
    #[error("the menu's pictures are already read")]
    AlreadyInstalled,
    #[error(transparent)]
    Patch(#[from] PatchError),
}

/// The menu's pictures as they stand now, once the game stepped its menus.
pub fn now() -> Option<MenuPictures> {
    let [interface, _] = &SLOTS;
    read::pictures(interface.load(Ordering::Relaxed))
}

/// Checks the build and every byte, then points the calls of the menus' step
/// at the stub.
pub fn install_capture() -> Result<(), CaptureError> {
    if INSTALLED.swap(true, Ordering::AcqRel) {
        return Err(CaptureError::AlreadyInstalled);
    }
    let (image, version) = running()?;
    let menu = Places::of(version).ok_or(CaptureError::NotOnThisBuild(version.name()))?;
    let [first, second, third] = &menu.steps;
    let [loads, other_loads] = menu.waiting;
    let [loads_bytes, other_loads_bytes] = &menu.waiting_bytes;
    image.check(&[
        first.place(),
        second.place(),
        third.place(),
        (menu.handler, &menu.handler_bytes),
        (menu.engine, &menu.engine_bytes),
        (loads, loads_bytes),
        (other_loads, other_loads_bytes),
        (menu.handed, &menu.handed_bytes),
    ])?;
    for step in &menu.steps {
        let stub = stub::stub((&raw const SLOTS).addr(), image.at(step.thunk)?);
        step.go_to(image, Cave::with(image, &stub)?.address())?;
    }
    Ok(())
}
