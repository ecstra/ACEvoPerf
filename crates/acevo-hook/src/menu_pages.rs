//! The pages of the game's menu, at each known build's own spot where the
//! game keeps the address of one that has loaded. The car selection, the
//! pause and the driving screen are pages of it. Each part of the mod that
//! wants to know of them gets called here.

use std::ptr;
use std::slice;
use std::sync::{Mutex, OnceLock, PoisonError};

use acevo_sys::game::{self, menu_pages::DRIVING_PAGE};

use crate::guard::guard;
use crate::listeners::Listeners;
use crate::patch::{Cave, Image, PatchError, code, redirect_call};

/// The game's keeping of the address of a page that has loaded, `length`
/// bytes at `address`, in a string of its own, which it answers. It may throw,
/// and an exception of its own passes through the mod's frame to the game's
/// handler.
type Keep = unsafe extern "system-unwind" fn(string: usize, address: usize, length: usize) -> usize;

/// Hears whether the page that has loaded is the driving screen. A helper of
/// the game's that runs the menu's engine calls it, so it only takes note.
pub(crate) type Listener = fn(drives: bool);

/// Set before any call reaches the mod.
static KEEP: OnceLock<Keep> = OnceLock::new();

static LISTENERS: Listeners<Listener> = Listeners::new();

/// Whether the spot is patched. Only an install takes it.
static PATCHED: Mutex<bool> = Mutex::new(false);

/// Why nobody hears of the menu's pages.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error("the game's exe was not found in the process")]
    NoImage,
    #[error("the exe's build stamp could not be read")]
    NoStamp,
    #[error("the exe's build stamp is {0:#010X}, not a build whose patch spots the mod knows")]
    OtherBuild(u32),
    #[error("the mod does not know where {0} loads the pages of its menu")]
    NotOnThisBuild(&'static str),
    #[error(transparent)]
    Patch(#[from] PatchError),
}

/// Checks the build and every byte, then calls `listener` as each page has
/// loaded. The game's call is taken over by the first who asks for it.
pub(crate) fn listen(listener: Listener) -> Result<(), InstallError> {
    let mut patched = PATCHED.lock().unwrap_or_else(PoisonError::into_inner);
    if !*patched {
        patch()?;
        *patched = true;
    }
    drop(patched);
    LISTENERS.add(listener);
    Ok(())
}

fn patch() -> Result<(), InstallError> {
    let image = Image::main().ok_or(InstallError::NoImage)?;
    let stamp = image.stamp().ok_or(InstallError::NoStamp)?;
    let build = game::build(stamp).ok_or(InstallError::OtherBuild(stamp))?;
    let pages = build
        .menu_pages
        .as_ref()
        .ok_or(InstallError::NotOnThisBuild(build.name))?;
    let spot = &pages.keep;
    image.check(&[(spot.run, spot.bytes), (pages.look, &pages.look_bytes)])?;
    let keep = image.address(spot.thunk).ok_or(PatchError::OutOfReach)?;
    // SAFETY: the thunk goes to the string's own taking over of bytes, and the bytes checked at the call show the string, the bytes and how many.
    let keep = unsafe { std::mem::transmute::<usize, Keep>(keep) };
    KEEP.get_or_init(|| keep);
    let cave = Cave::reserve(image, code::JUMP_LEN)?;
    let ours: Keep = on_keep;
    cave.fill(&code::jump(ours as usize))?;
    let call = spot
        .run
        .checked_add(spot.call_at)
        .ok_or(PatchError::OutOfReach)?;
    redirect_call(image, call, spot.thunk, cave.address())?;
    Ok(())
}

unsafe extern "system-unwind" fn on_keep(string: usize, address: usize, length: usize) -> usize {
    if address != 0 {
        // SAFETY: the game just counted these bytes and is about to copy them.
        let bytes =
            unsafe { slice::from_raw_parts(ptr::with_exposed_provenance::<u8>(address), length) };
        let drives = drives(bytes);
        for listener in LISTENERS.iter() {
            guard((), || listener(drives));
        }
    }
    let Some(keep) = KEEP.get() else {
        return string;
    };
    // SAFETY: the game's own function with the arguments the game passed.
    unsafe { keep(string, address, length) }
}

/// Whether the page at this address is the driving screen, as the game tells
/// it.
fn drives(address: &[u8]) -> bool {
    address
        .windows(DRIVING_PAGE.len())
        .any(|part| part == DRIVING_PAGE)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the stand in for the game's function and the listeners were told,
    /// in order.
    #[derive(Debug, PartialEq, Eq)]
    enum Told {
        Loaded(bool),
        Kept(usize, usize, usize),
    }

    static TOLD: Mutex<Vec<Told>> = Mutex::new(Vec::new());

    fn tell(told: Told) {
        TOLD.lock().unwrap().push(told);
    }

    fn told() -> Vec<Told> {
        std::mem::take(&mut *TOLD.lock().unwrap())
    }

    unsafe extern "system-unwind" fn keep(string: usize, address: usize, length: usize) -> usize {
        tell(Told::Kept(string, address, length));
        string + 1
    }

    #[test]
    fn everyone_who_asked_hears_of_each_page_and_the_game_keeps_its_address() {
        KEEP.get_or_init(|| keep);
        *PATCHED.lock().unwrap() = true;
        let loads = |address: &str| {
            let at = address.as_ptr().expose_provenance();
            // SAFETY: the address outlives the call.
            let answer = unsafe { on_keep(5, at, address.len()) };
            assert_eq!(answer, 6, "{address}");
            (told(), Told::Kept(5, at, address.len()))
        };
        // nobody has asked yet
        let (heard, kept) = loads("coui://uiresources/hud.html");
        assert_eq!(heard, [kept]);

        assert!(listen(|drives| tell(Told::Loaded(drives))).is_ok());
        assert!(listen(|_| panic!("the mod's own work failed")).is_ok());
        assert!(listen(|drives| tell(Told::Loaded(drives))).is_ok());
        // as the game's own log has them
        for (address, drives) in [
            ("coui://uiresources/hud.html", true),
            ("coui://uiresources/hud.html?lang=en", true),
            ("coui://uiresources/ingame.html", false),
            ("coui://uiresources/menu.html", false),
            ("coui://uiresources/custom/hud/display", false),
            ("/hud.htm", false),
            ("", false),
        ] {
            let (heard, kept) = loads(address);
            assert_eq!(heard, [Told::Loaded(drives), Told::Loaded(drives), kept]);
        }
        // SAFETY: nothing is read where there is no address.
        assert_eq!(unsafe { on_keep(5, 0, 27) }, 6);
        assert_eq!(told(), [Told::Kept(5, 0, 27)]);
    }

    #[test]
    fn a_game_nobody_knows_keeps_its_call() {
        // the test's own program is none of the game's builds
        assert!(matches!(
            patch(),
            Err(InstallError::OtherBuild(_) | InstallError::NoStamp)
        ));
    }
}
