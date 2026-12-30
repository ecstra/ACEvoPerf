//! Hands the view of the menus, the map and the driving screen a script of
//! the mod's as the game makes it. There is one such view, and it runs the
//! script in each page it loads.

use std::ffi::{CStr, c_char};
use std::sync::OnceLock;

use engine::guard::guard;
use engine::patch::{Cave, Image, PatchError, call_instead};

use super::InstallError;
use super::read::place;
use crate::faster_ui::places::{LIMIT_CALL, LIMIT_CALL_LEN, Places, TABLE_LIMIT};

/// What the pages read out of the game, and how often.
const SCRIPT: &CStr =
    match CStr::from_bytes_with_nul(concat!(include_str!("../page_script.js"), "\0").as_bytes()) {
        Ok(script) => script,
        Err(_) => c"",
    };

/// The view's own function for a limit of its caches.
type Limit = unsafe extern "system-unwind" fn(view: usize, what: u32, count: u32) -> usize;

/// The engine's function for one more script.
type AddScript = unsafe extern "system-unwind" fn(view: usize, script: *const c_char) -> usize;

/// Set before any call reaches the mod.
static ADD_SCRIPT: OnceLock<AddScript> = OnceLock::new();

/// Stands where the game sets up its new view, once all bytes are checked.
// #[gamma::skip(reason = "only the game's own exe has the bytes this changes")]
pub(super) fn install(game: Image, library: Image, places: &Places) -> Result<(), InstallError> {
    // SAFETY: the checked bytes at its start take the view and the script, and the rest of it nothing more.
    let add = unsafe { std::mem::transmute::<usize, AddScript>(library.at(places.add_script)?) };
    if ADD_SCRIPT.set(add).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    let ours: Limit = on_new_view;
    let cave = Cave::to(game, ours as usize)?;
    let own = places.new_view_bytes.get(LIMIT_CALL..);
    let own = own.and_then(|bytes| bytes.get(..LIMIT_CALL_LEN));
    let site = places.new_view.checked_add(LIMIT_CALL);
    let (Some(own), Some(site)) = (own, site) else {
        return Err(PatchError::OutOfReach.into());
    };
    call_instead(game, site, own, cave.address())?;
    Ok(())
}

/// The game sets a limit of the view it has just made.
unsafe extern "system-unwind" fn on_new_view(view: usize, what: u32, count: u32) -> usize {
    guard((), || {
        if let Some(add) = ADD_SCRIPT.get() {
            // SAFETY: the engine's own function with a view that is whole, before any page is loaded in it, and a text it copies.
            unsafe { add(view, SCRIPT.as_ptr()) };
        }
    });
    // SAFETY: a view of the engine's, which starts with its function table.
    let table = unsafe { place::<usize>(view, 0).read() };
    // SAFETY: the place in that table the game's own instruction called.
    let limit = unsafe { place::<Limit>(table, TABLE_LIMIT).read() };
    // SAFETY: the view's own function with what the game passed.
    unsafe { limit(view, what, count) }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    static ADDED: Mutex<Vec<(usize, String)>> = Mutex::new(Vec::new());

    unsafe extern "system-unwind" fn add(view: usize, script: *const c_char) -> usize {
        // SAFETY: a text that ends in a nought.
        let script = unsafe { CStr::from_ptr(script) }.to_str().unwrap();
        ADDED.lock().unwrap().push((view, script.to_owned()));
        1
    }

    unsafe extern "system-unwind" fn limit(view: usize, what: u32, count: u32) -> usize {
        assert_eq!(ADDED.lock().unwrap()[0].0, view);
        usize::try_from(what * 1_000 + count).unwrap()
    }

    #[test]
    fn a_new_view_gets_the_script_and_its_limit() {
        ADD_SCRIPT.set(add).unwrap();
        let mut table = vec![0_usize; 64];
        let own: Limit = limit;
        table[TABLE_LIMIT / 8] = own as usize;
        let view = [table.as_ptr().expose_provenance()];
        let at = view.as_ptr().expose_provenance();
        // SAFETY: a stand in for a view with its table.
        assert_eq!(unsafe { on_new_view(at, 4, 128) }, 4_128);
        let added = std::mem::take(&mut *ADDED.lock().unwrap());
        let [(view, script)] = added.as_slice() else {
            panic!("the script is handed in {} times", added.len());
        };
        assert_eq!(*view, at);
        assert_eq!(script.as_str(), include_str!("../page_script.js"));
        assert!(script.contains("modelReadSchedule"));
    }
}
