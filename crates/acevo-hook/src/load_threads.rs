//! The threads the game borrows from the drawing and the physics while a
//! world loads, at each known build's own spots. The game gives them back
//! once the scene is there, whether the cars are or not, and again once the
//! load is complete, which does nothing where they are back. Here the first
//! of the two calls goes, so the cars load with all of them.

use acevo_sys::game;

use crate::patch::{Image, PatchError, code, overwrite};

/// Why the threads go back as early as the game has it.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error("the game's exe was not found in the process")]
    NoImage,
    #[error("the exe's build stamp could not be read")]
    NoStamp,
    #[error("the exe's build stamp is {0:#010X}, not a build whose patch spots the mod knows")]
    OtherBuild(u32),
    #[error("the mod does not know where {0} gives the threads of a load back")]
    NotOnThisBuild(&'static str),
    #[error(transparent)]
    Patch(#[from] PatchError),
}

/// Checks the build and every byte of both calls, then has the threads stay
/// until the load is complete.
pub fn keep_until_complete() -> Result<(), InstallError> {
    let image = Image::main().ok_or(InstallError::NoImage)?;
    let stamp = image.stamp().ok_or(InstallError::NoStamp)?;
    let build = game::build(stamp).ok_or(InstallError::OtherBuild(stamp))?;
    let places = build
        .load_threads
        .as_ref()
        .ok_or(InstallError::NotOnThisBuild(build.name))?;
    let first = &places.scene_ready;
    // the first call may only go where the second is known to come
    image.check(&[
        (first.run, first.bytes),
        (places.complete.run, places.complete.bytes),
        (places.give_back.at, &places.give_back.jump),
        (places.give_back.function, places.give_back.bytes),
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
        assert!(matches!(
            keep_until_complete(),
            Err(InstallError::OtherBuild(_) | InstallError::NoStamp)
        ));
    }
}
