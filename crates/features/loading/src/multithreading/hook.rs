//! The threads the game borrows from the drawing and the physics while a
//! world loads, at each known build's own spots. The game gives them back
//! once the scene is there, whether the cars are or not, and again once the
//! load is complete, which does nothing where they are back. Here the first
//! of the two calls goes, so the cars load with all of them.

use engine::patch::{PatchError, code, overwrite};
use game::{Unknown, running};

use super::places::Places;

/// Why the threads go back as early as the game has it.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error(transparent)]
    Game(#[from] Unknown),
    #[error("the mod does not know where {0} gives the threads of a load back")]
    NotOnThisBuild(&'static str),
    #[error(transparent)]
    Patch(#[from] PatchError),
}

/// Checks the build and every byte of both calls, then has the threads stay
/// until the load is complete.
pub fn keep_until_complete() -> Result<(), InstallError> {
    let (image, version) = running()?;
    let places = Places::of(version).ok_or(InstallError::NotOnThisBuild(version.name()))?;
    let first = &places.scene_ready;
    let [jump, function] = places.give_back.places();
    // the first call may only go where the second is known to come
    image.check(&[
        first.place(),
        places.complete.place(),
        jump,
        function,
        places.out,
    ])?;
    let call = first
        .run
        .checked_add(first.call_at)
        .ok_or(PatchError::OutOfReach)?;
    let bytes = first
        .bytes
        .get(first.call_at..)
        .ok_or(PatchError::OutOfReach)?;
    overwrite(image, call, bytes, &vec![code::NOP; bytes.len()])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_exe_nobody_knows_keeps_its_own_way() {
        assert!(matches!(keep_until_complete(), Err(InstallError::Game(_))));
    }
}
