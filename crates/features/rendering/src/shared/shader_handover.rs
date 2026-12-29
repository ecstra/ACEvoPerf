//! The places where the game hands its own shaders over to be made into
//! pipelines, the culling shader of its main view and the three that shade the
//! corners. Each call is pointed at a stub that names another shader in its
//! place, so the game makes its pipeline from that one and no Direct3D call is
//! touched.

mod stub;

use std::sync::atomic::{AtomicBool, Ordering};

use engine::patch::{CallSpot, Cave, Image, PatchError};
use game::Unknown;

/// Where the game hands one of its compiled shaders over to be made into a
/// pipeline, each time it builds its renderer.
pub struct ShaderHandover {
    /// Loading the shader's length into `r8` and its place into `rdx`, and
    /// the call that notes both in the pipeline's description at `rcx`.
    pub take: CallSpot,
    /// The shader's place in the exe.
    pub shader: usize,
    /// How the shader starts, its signature, digest, version and length, so
    /// a changed shader is seen.
    pub shader_start: [u8; 28],
}

/// Why the game keeps its own shader.
#[derive(Debug, thiserror::Error)]
pub enum HandoverError {
    #[error(transparent)]
    Game(#[from] Unknown),
    #[error("the mod does not know where {build} hands {what} over")]
    NotOnThisBuild {
        build: &'static str,
        what: &'static str,
    },
    #[error("another shader is already in its place")]
    AlreadyHanded,
    #[error("the shader is too long to hand over")]
    TooLong,
    #[error(transparent)]
    Patch(#[from] PatchError),
}

/// Checks every call and every shader of the game's, makes all stubs ready
/// and only then points the first call at its own. `handed` is the caller's
/// note that it was done.
pub fn replace<const N: usize>(
    image: Image,
    shaders: [(&ShaderHandover, &'static [u8]); N],
    handed: &AtomicBool,
) -> Result<(), HandoverError> {
    for (handover, _) in &shaders {
        image.check(&[
            handover.take.place(),
            (handover.shader, &handover.shader_start),
        ])?;
    }
    if handed.swap(true, Ordering::AcqRel) {
        return Err(HandoverError::AlreadyHanded);
    }
    let mut ready = Vec::with_capacity(N);
    for (handover, shader) in shaders {
        let take = &handover.take;
        let Ok(length) = u32::try_from(shader.len()) else {
            return Err(HandoverError::TooLong);
        };
        let original = image.at(take.thunk)?;
        let stub = stub::stub(shader.as_ptr().addr(), length, original);
        ready.push((take, Cave::with(image, &stub)?.address()));
    }
    for (take, stub) in ready {
        take.go_to(image, stub)?;
    }
    Ok(())
}
