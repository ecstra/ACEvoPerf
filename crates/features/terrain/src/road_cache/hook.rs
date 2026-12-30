//! How the game drops the finer shapes of a model nobody looks at, at each
//! known build's own spot. A piece of road keeps them. All other models lose
//! them as they always did, and a road goes whole once the game is done with
//! it, by another way.

#![expect(
    unsafe_code,
    reason = "the hook this fix has in the game, and the functions of the game behind it"
)]

use std::sync::OnceLock;

use engine::guard::guard;
use engine::patch::PatchError;
use engine::process::read_counts;
use game::{Unknown, running};

use super::places::{KIND, Places, ROAD};

/// Drops all shapes of a model finer than `step`.
type Drop = unsafe extern "system-unwind" fn(model: usize, step: i32);

struct Installed {
    drop: Drop,
    kept: fn(),
}

/// Set before any call reaches the mod.
static INSTALLED: OnceLock<Installed> = OnceLock::new();

/// Why roads lose their detail behind the camera.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error(transparent)]
    Game(#[from] Unknown),
    #[error("the mod does not know how {0} drops the detail of a road")]
    NotOnThisBuild(&'static str),
    #[error("the detail of roads is already looked after")]
    AlreadyInstalled,
    #[error(transparent)]
    Patch(#[from] PatchError),
}

/// Checks the build and every byte, then keeps the roads and tells `kept` of
/// each time.
// #[gamma::skip(reason = "only the game's own exe has the bytes this changes")]
pub fn install(kept: fn()) -> Result<(), InstallError> {
    let (image, version) = running()?;
    let roads = Places::of(version).ok_or(InstallError::NotOnThisBuild(version.name()))?;
    image.check(&[
        roads.drop.place(),
        (roads.drop.thunk, &roads.thunk_bytes),
        (roads.function, roads.function_bytes),
        roads.kind,
        roads.road,
    ])?;
    let drop = image.at(roads.drop.thunk)?;
    // SAFETY: the call checked above hands the thunk the model and the step alone, and its answer is not read.
    let drop = unsafe { std::mem::transmute::<usize, Drop>(drop) };
    if INSTALLED.set(Installed { drop, kept }).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    let ours: Drop = on_drop;
    roads.drop.go_to_ours(image, ours as usize)?;
    Ok(())
}

/// The game goes to drop what is finer than `step`.
unsafe extern "system-unwind" fn on_drop(model: usize, step: i32) {
    let Some(installed) = INSTALLED.get() else {
        return;
    };
    let is_kept = guard(false, || {
        let is_a_road = read_counts(model.wrapping_add(KIND)) == Some([ROAD]);
        if is_a_road {
            (installed.kept)();
        }
        is_a_road
    });
    if !is_kept {
        // SAFETY: the game's own function with what the game passed.
        unsafe { (installed.drop)(model, step) };
    }
}

#[cfg(test)]
mod tests {
    use std::ptr;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicU32, Ordering};

    use super::*;

    static DROPPED: Mutex<Vec<(usize, i32)>> = Mutex::new(Vec::new());
    static KEPT: AtomicU32 = AtomicU32::new(0);

    unsafe extern "system-unwind" fn drop(model: usize, step: i32) {
        DROPPED.lock().unwrap().push((model, step));
    }

    #[test]
    fn roads_alone_keep_their_detail() {
        let kept = || {
            KEPT.fetch_add(1, Ordering::Relaxed);
        };
        assert!(INSTALLED.set(Installed { drop, kept }).is_ok());
        let model = |kind: u32| {
            let mut words = [0_u32; 0x40];
            words[KIND / 4] = kind;
            words
        };
        let (house, road, tree) = (model(5), model(ROAD), model(7));
        let at = |model: &[u32; 0x40]| ptr::from_ref(model).expose_provenance();
        // where no model is, the game sees to it itself
        for (model, step) in [(at(&house), 0), (at(&road), 0), (at(&tree), 1), (8, 2)] {
            // SAFETY: the stand in for the game's function reads nothing at the model.
            unsafe { on_drop(model, step) };
        }
        let dropped = DROPPED.lock().unwrap().clone();
        assert_eq!(dropped, [(at(&house), 0), (at(&tree), 1), (8, 2)]);
        assert_eq!(KEPT.load(Ordering::Relaxed), 1);
    }
}
