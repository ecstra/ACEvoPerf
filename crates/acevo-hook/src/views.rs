//! Has the game draw the views of a headset or of three screens into its
//! normal window, at each known build's own spots, so a test needs neither
//! (BUILD-052). The switches are the game's own. Its window has them, and
//! every renderer reads them there as it is made.

use std::sync::OnceLock;

use acevo_sys::game::{self, layout};

use crate::guard::guard;
use crate::patch::{Cave, Image, PatchError, chain_call, code};
use crate::process::{read_counts, read_memory, read_pointer, write_memory};

/// Makes a renderer in this holder, out of the app, which starts with the
/// pointer to the window, and the settings.
type Build = unsafe extern "system-unwind" fn(holder: usize, app: usize, settings: usize) -> usize;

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

/// What became of the switches in a renderer. What could not be read is none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Made {
    /// What the window had before, for a headset, three screens and four
    /// views.
    pub before: Option<[u8; 3]>,
    /// Whether the app wants one view whatever the window says.
    pub alone: Option<bool>,
    /// The views the renderer was made for, 0 for one, 1 for a headset, 2 for
    /// three screens and 3 for four views.
    pub mode: Option<u32>,
}

/// What hears of each renderer, on the game's own thread.
pub type Listener = fn(&Made);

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

struct Installed {
    build: Build,
    /// The places of the switches to set.
    switches: Vec<usize>,
    listener: Listener,
}

/// Set before any call reaches the mod.
static INSTALLED: OnceLock<Installed> = OnceLock::new();

/// Checks the build and every byte, then sets the switches of these views in
/// the window as each renderer is made. Another part of the mod may have the
/// call already, and goes on behind this one.
pub fn ask_for(views: Views, listener: Listener) -> Result<(), InstallError> {
    let image = Image::main().ok_or(InstallError::NotOnThisBuild)?;
    let build = image.stamp().and_then(game::build);
    let build = build.ok_or(InstallError::NotOnThisBuild)?;
    let (Some(places), Some(remake)) = (&build.view_switches, &build.renderer_remake) else {
        return Err(InstallError::NotOnThisBuild);
    };
    image.check(&[
        (places.run, places.bytes),
        (places.window, &places.window_bytes),
        (places.holder, &places.holder_bytes),
        (places.alone, &places.alone_bytes),
        (places.mode, &places.mode_bytes),
    ])?;
    if INSTALLED.get().is_some() {
        return Err(InstallError::AlreadyInstalled);
    }
    let [stereo, triple, quad] = layout::WINDOW_VIEWS;
    let switches = match views {
        Views::Stereo => vec![stereo],
        Views::Triple => vec![triple],
        // the frame loop looks at the first one too
        Views::Quad => vec![stereo, quad],
    };
    let ours: Build = on_build;
    let code = code::jump(ours as usize);
    let cave = Cave::reserve(image, code.len())?;
    cave.fill(&code)?;
    let spot = &remake.build;
    chain_call(image, spot.run + spot.call_at, spot.thunk, |target| {
        let installed = Installed {
            // SAFETY: the call goes to the renderer's constructor or to a part of the mod that stands in front of it, and hands either the holder, the app and the settings.
            build: unsafe { std::mem::transmute::<usize, Build>(target) },
            switches,
            listener,
        };
        INSTALLED.set(installed).ok().map(|()| cave.address())
    })?;
    Ok(())
}

unsafe extern "system-unwind" fn on_build(holder: usize, app: usize, settings: usize) -> usize {
    let Some(installed) = INSTALLED.get() else {
        return 0;
    };
    let (before, alone) = guard((None, None), || set(app, &installed.switches));
    // SAFETY: the game's own function with the arguments the game passed.
    let answer = unsafe { (installed.build)(holder, app, settings) };
    guard((), || {
        (installed.listener)(&Made {
            before,
            alone,
            mode: mode(holder),
        });
    });
    answer
}

/// Sets the switches in the app's window. Answers what stood there, and
/// whether the app wants one view anyway.
fn set(app: usize, switches: &[usize]) -> (Option<[u8; 3]>, Option<bool>) {
    let byte = |object: usize, at: usize| {
        let mut own = [0];
        read_memory(object.wrapping_add(at), &mut own).then_some(own[0])
    };
    let alone = byte(app, layout::APP_ONE_VIEW).map(|byte| byte != 0);
    let Some(window) = read_pointer(app).filter(|&window| window != 0) else {
        return (None, alone);
    };
    let [stereo, triple, quad] = layout::WINDOW_VIEWS.map(|at| byte(window, at));
    let before = stereo.zip(triple).zip(quad);
    if before.is_some() {
        for switch in switches {
            write_memory(window.wrapping_add(*switch), &[1]);
        }
    }
    let before = before.map(|((stereo, triple), quad)| [stereo, triple, quad]);
    (before, alone)
}

/// The views the renderer in this holder was made for.
fn mode(holder: usize) -> Option<u32> {
    let renderer = read_pointer(holder.checked_add(layout::HOLDER_RENDERER)?)?;
    let [mode] = read_counts(renderer.checked_add(layout::RENDERER_VIEW_MODE)?)?;
    Some(mode)
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    /// A window, an app with it and a holder whose renderer notes its mode as
    /// the game does.
    struct Game {
        window: Vec<u8>,
        app: Vec<u64>,
        holder: Vec<u64>,
        renderer: Vec<u32>,
    }

    fn address<T>(object: &mut [T]) -> usize {
        object.as_mut_ptr().expose_provenance()
    }

    impl Game {
        fn new() -> Game {
            let mut game = Game {
                window: vec![0; 0x300],
                app: vec![0; 0x758 / 8],
                holder: vec![0; 0x70 / 8],
                renderer: vec![0; 0x1D_6108 / 4],
            };
            game.app[0] = address(&mut game.window) as u64;
            game.holder[0x68 / 8] = address(&mut game.renderer) as u64;
            game
        }
    }

    unsafe extern "system-unwind" fn build(holder: usize, app: usize, settings: usize) -> usize {
        let window = read_pointer(app).unwrap();
        let mut switches = [0; 3];
        assert!(read_memory(window + 0x288, &mut switches));
        let mode = switches[0] + switches[1] * 2 + switches[2] * 4;
        let renderer = read_pointer(holder + 0x68).unwrap();
        assert!(write_memory(renderer + 0x1D_6100, &[mode, 0, 0, 0]));
        settings + 1
    }

    static HEARD: Mutex<Vec<Made>> = Mutex::new(Vec::new());

    #[test]
    fn each_renderer_is_made_from_a_window_with_the_switches_set() {
        let installed = Installed {
            build,
            switches: vec![0x288, 0x28A],
            listener: |made| HEARD.lock().unwrap().push(*made),
        };
        assert!(INSTALLED.set(installed).is_ok());
        let mut game = Game::new();
        let (holder, app) = (address(&mut game.holder), address(&mut game.app));
        for alone in [false, true] {
            game.app[0x750 / 8] = u64::from(alone);
            // SAFETY: the stand in reads what the test's own game holds.
            assert_eq!(unsafe { on_build(holder, app, 40) }, 41);
        }
        let made = |before, alone| Made {
            before: Some(before),
            alone: Some(alone),
            mode: Some(5),
        };
        // the second one finds what the first one was given
        let expected = [made([0, 0, 0], false), made([1, 0, 1], true)];
        assert_eq!(*HEARD.lock().unwrap(), expected);
    }

    #[test]
    fn an_app_that_cannot_be_read_is_left_alone() {
        assert_eq!(set(0, &[0x288]), (None, None));
        let mut app = vec![0_u64; 0x758 / 8];
        assert_eq!(set(address(&mut app), &[0x288]), (None, Some(false)));
        assert_eq!(mode(0), None);
    }
}
