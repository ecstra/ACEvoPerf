//! What more than one fix knows of the game. What a single one knows lies in
//! that fix's own folder.
//!
//! Every part that changes the game has its addresses in a `places` file
//! beside it, one table for each version of the game, and checks the bytes
//! there before it writes.

#![expect(
    unsafe_code,
    reason = "the hooks more than one fix shares, and the functions of the game behind them"
)]

pub mod frame_end;
pub mod layout;
pub mod menu_pages;
pub mod pool_remake;
pub mod pools;

use base::game_build::Version;
use engine::patch::Image;

/// Why no fix knows its way about the game that runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Unknown {
    #[error("the game's exe was not found in the process")]
    NoImage,
    #[error("the exe's build stamp could not be read")]
    NoStamp,
    #[error("the exe's build stamp is {0:#010X}, not a build whose patch spots the mod knows")]
    OtherBuild(u32),
}

/// The game's exe as loaded, and which version it is.
pub fn running() -> Result<(Image, Version), Unknown> {
    let image = Image::main().ok_or(Unknown::NoImage)?;
    let stamp = image.stamp().ok_or(Unknown::NoStamp)?;
    let version = Version::of(stamp).ok_or(Unknown::OtherBuild(stamp))?;
    Ok((image, version))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_that_is_not_the_game_is_told_by_its_stamp() {
        // the test's own program
        let stamp = Image::main().and_then(Image::stamp).unwrap();
        assert_eq!(running().unwrap_err(), Unknown::OtherBuild(stamp));
    }
}
