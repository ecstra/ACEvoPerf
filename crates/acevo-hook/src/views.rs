//! Has the game draw the views of a headset or of three screens into its
//! normal window, at each known build's own spots, so a test needs neither
//! (BUILD-052). The switches are the game's own. Its window has them, and the
//! renderer reads them there as it is made.

use std::ptr;
use std::sync::OnceLock;

use acevo_sys::game::{self, layout};

use crate::guard::guard;
use crate::patch::{Cave, Image, PatchError, code, redirect_call};

/// Makes the first renderer in this memory, out of what starts with the
/// pointer to the window.
type Make =
    unsafe extern "system-unwind" fn(memory: usize, app: *const usize, c: usize, d: usize) -> usize;

/// How many views the game is to draw, and how they lie.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Views {
    /// Both eyes of a headset.
    Stereo,
    /// Three screens side by side.
    Triple,
    /// Two for each eye, one of them of the middle alone.
    Quad,
}

/// Why the game draws the one view it always does.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error("the mod does not know this build's switches for more views")]
    NotOnThisBuild,
    #[error("the views are already asked for")]
    AlreadyInstalled,
    #[error(transparent)]
    Patch(#[from] PatchError),
}

/// The game's own making, and the places of the switches to set, set before
/// any call reaches the mod.
static INSTALLED: OnceLock<(Make, Vec<usize>)> = OnceLock::new();

/// Checks the build and every byte, then sets the switches of these views in
/// the window as the first renderer is made.
pub fn ask_for(views: Views) -> Result<(), InstallError> {
    let image = Image::main().ok_or(InstallError::NotOnThisBuild)?;
    let switches = image
        .stamp()
        .and_then(game::build)
        .and_then(|build| build.view_switches.as_ref())
        .ok_or(InstallError::NotOnThisBuild)?;
    let make = &switches.make;
    image.check(&[
        (switches.run, switches.bytes),
        (make.run, make.bytes),
        (switches.window, &switches.window_bytes),
    ])?;
    let [stereo, triple, quad] = layout::WINDOW_VIEWS;
    let places = match views {
        Views::Stereo => vec![stereo],
        Views::Triple => vec![triple],
        // the loop looks at the first one too
        Views::Quad => vec![stereo, quad],
    };
    let thunk = image.address(make.thunk).ok_or(PatchError::OutOfReach)?;
    // SAFETY: the call checked above hands the thunk three values, and one more in a register changes nothing.
    let own = unsafe { std::mem::transmute::<usize, Make>(thunk) };
    if INSTALLED.set((own, places)).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    let ours: Make = on_make;
    let code = code::jump(ours as usize);
    let cave = Cave::reserve(image, code.len())?;
    cave.fill(&code)?;
    let call = make.run + make.call_at;
    redirect_call(image, call, make.thunk, cave.address())?;
    Ok(())
}

unsafe extern "system-unwind" fn on_make(
    memory: usize,
    app: *const usize,
    c: usize,
    d: usize,
) -> usize {
    let Some((make, places)) = INSTALLED.get() else {
        return 0;
    };
    guard((), || {
        // SAFETY: the game's own function reads the window at the same place next.
        let window = unsafe { app.read() };
        for place in places {
            let switch = ptr::with_exposed_provenance_mut::<u8>(window + place);
            // SAFETY: the window has these bytes, as its own code checked above writes them, and nobody else runs with it yet.
            unsafe { switch.write(1) };
        }
    });
    // SAFETY: the game's own function with the arguments the game passed.
    unsafe { make(memory, app, c, d) }
}

#[cfg(test)]
mod tests {
    use super::*;

    unsafe extern "system-unwind" fn make(
        memory: usize,
        app: *const usize,
        c: usize,
        d: usize,
    ) -> usize {
        // SAFETY: the test hands over the pointer to its window.
        let window = unsafe { app.read() };
        let [first, second, third] = layout::WINDOW_VIEWS.map(|place| {
            // SAFETY: the test's window is longer than that.
            unsafe { ptr::with_exposed_provenance::<u8>(window + place).read() }
        });
        memory + c + d + usize::from(first) * 100 + usize::from(second) * 10 + usize::from(third)
    }

    #[test]
    fn the_window_has_the_switches_before_the_renderer_is_made() {
        assert!(INSTALLED.set((make, vec![0x288, 0x28A])).is_ok());
        let mut window = [0_u8; 0x300];
        let app = [window.as_mut_ptr().expose_provenance()];
        // SAFETY: the window above has all that is written and read.
        let made = unsafe { on_make(1_000, app.as_ptr(), 2_000, 4_000) };
        assert_eq!(made, 7_101);
    }
}
