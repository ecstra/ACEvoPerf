//! The pictures the game's menus hold, read for the diagnostics at each known
//! build's own spots. Once a frame the game steps its menus. Its calls of
//! that step are pointed at a stub that keeps the interface object, so what
//! hangs on it can be read from then on.

mod read;

pub use read::{EnginePictures, MenuPictures};

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use acevo_sys::game;

use crate::patch::{Cave, Image, PatchError, redirect_call};
use crate::pools::stub;

/// Where the stub keeps the interface object, and behind it the step's third
/// argument, which nothing reads. The game's thread writes them through the
/// stub, and the diagnostics read them.
static SLOTS: [AtomicUsize; 2] = [const { AtomicUsize::new(0) }; 2];

static INSTALLED: AtomicBool = AtomicBool::new(false);

/// Why the menu's pictures go unread.
#[derive(Debug, thiserror::Error)]
pub enum CaptureError {
    #[error("the game's exe was not found in the process")]
    NoImage,
    #[error("the exe's build stamp could not be read")]
    NoStamp,
    #[error("the exe's build stamp is {0:#010X}, not a build whose patch spots the mod knows")]
    OtherBuild(u32),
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
    let image = Image::main().ok_or(CaptureError::NoImage)?;
    let stamp = image.stamp().ok_or(CaptureError::NoStamp)?;
    let build = game::build(stamp).ok_or(CaptureError::OtherBuild(stamp))?;
    let menu = build
        .menu_pictures
        .as_ref()
        .ok_or(CaptureError::NotOnThisBuild(build.name))?;
    let [first, second, third] = &menu.steps;
    let [loads, other_loads] = menu.waiting;
    let [loads_bytes, other_loads_bytes] = &menu.waiting_bytes;
    image.check(&[
        (first.run, first.bytes),
        (second.run, second.bytes),
        (third.run, third.bytes),
        (menu.handler, &menu.handler_bytes),
        (menu.engine, &menu.engine_bytes),
        (loads, loads_bytes),
        (other_loads, other_loads_bytes),
        (menu.handed, &menu.handed_bytes),
    ])?;
    for step in &menu.steps {
        let original = image.address(step.thunk).ok_or(PatchError::OutOfReach)?;
        let cave = Cave::reserve(image, stub::STUB_LEN)?;
        cave.fill(&stub::stub((&raw const SLOTS).addr(), original))?;
        let call = step
            .run
            .checked_add(step.call_at)
            .ok_or(PatchError::OutOfReach)?;
        redirect_call(image, call, step.thunk, cave.address())?;
    }
    Ok(())
}
