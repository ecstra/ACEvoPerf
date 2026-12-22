//! The place where the game hands its main view's culling shader over to be
//! made into a pipeline, at each known build's own spot. The call is pointed
//! at a stub that names another shader in its place, so the game makes its
//! pipeline from that one and no Direct3D call is touched.

mod stub;

use std::sync::atomic::{AtomicBool, Ordering};

use acevo_sys::game;

use crate::patch::{Cave, Image, PatchError, redirect_call};

static HANDED: AtomicBool = AtomicBool::new(false);

/// Why the game keeps its own shader.
#[derive(Debug, thiserror::Error)]
pub enum HandoverError {
    #[error("the game's exe was not found in the process")]
    NoImage,
    #[error("the exe's build stamp could not be read")]
    NoStamp,
    #[error("the exe's build stamp is {0:#010X}, not a build whose patch spots the mod knows")]
    OtherBuild(u32),
    #[error("the mod does not know where {0} hands its culling shader over")]
    NotOnThisBuild(&'static str),
    #[error("another shader is already in its place")]
    AlreadyHanded,
    #[error("the shader is too long to hand over")]
    TooLong,
    #[error(transparent)]
    Patch(#[from] PatchError),
}

/// Checks the build, the call and the game's own shader, then hands `shader`
/// over in its place, from the next time the game builds its renderer.
pub fn replace_culling_shader(shader: &'static [u8]) -> Result<(), HandoverError> {
    let image = Image::main().ok_or(HandoverError::NoImage)?;
    let stamp = image.stamp().ok_or(HandoverError::NoStamp)?;
    let build = game::build(stamp).ok_or(HandoverError::OtherBuild(stamp))?;
    let handover = build
        .culling_shader
        .as_ref()
        .ok_or(HandoverError::NotOnThisBuild(build.name))?;
    let take = &handover.take;
    image.check(&[
        (take.run, take.bytes),
        (handover.shader, &handover.shader_start),
    ])?;
    let Ok(length) = u32::try_from(shader.len()) else {
        return Err(HandoverError::TooLong);
    };
    if HANDED.swap(true, Ordering::AcqRel) {
        return Err(HandoverError::AlreadyHanded);
    }
    let original = image.address(take.thunk).ok_or(PatchError::OutOfReach)?;
    let cave = Cave::reserve(image, stub::STUB_LEN)?;
    cave.fill(&stub::stub(shader.as_ptr().addr(), length, original))?;
    let call = take
        .run
        .checked_add(take.call_at)
        .ok_or(PatchError::OutOfReach)?;
    redirect_call(image, call, take.thunk, cave.address())?;
    Ok(())
}
