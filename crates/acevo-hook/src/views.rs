//! Has the game draw the views of a headset or of three screens into its
//! normal window, at each known build's own spots, so a test needs neither
//! (BUILD-052). The switches are the game's own.

use acevo_sys::game;

use crate::patch::{Image, PatchError};
use crate::process;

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
    #[error(transparent)]
    Patch(#[from] PatchError),
}

/// Sets the switch, which the game reads as it makes its window.
pub fn ask_for(views: Views) -> Result<(), InstallError> {
    let image = Image::main().ok_or(InstallError::NotOnThisBuild)?;
    let switches = image
        .stamp()
        .and_then(game::build)
        .and_then(|build| build.view_switches.as_ref())
        .ok_or(InstallError::NotOnThisBuild)?;
    image.check(&[(switches.run, switches.bytes)])?;
    let switch = match views {
        Views::Stereo => switches.stereo,
        Views::Triple => switches.triple,
        Views::Quad => switches.quad,
    };
    let address = image.address(switch).ok_or(PatchError::OutOfReach)?;
    if process::write_memory(address, &[1]) {
        Ok(())
    } else {
        Err(PatchError::Write.into())
    }
}
