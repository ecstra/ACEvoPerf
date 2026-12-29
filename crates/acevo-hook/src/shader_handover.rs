//! The places where the game hands its own shaders over to be made into
//! pipelines, at each known build's own spots, the culling shader of its main
//! view and the three that shade the corners. Each call is pointed at a stub
//! that names another shader in its place, so the game makes its pipeline from
//! that one and no Direct3D call is touched.

mod stub;
pub mod turns;

use std::sync::atomic::{AtomicBool, Ordering};

use acevo_sys::game::{self, Build, ShaderHandover};

use crate::patch::{Cave, Image, PatchError, redirect_call};

static CULLING_HANDED: AtomicBool = AtomicBool::new(false);
static CORNERS_HANDED: AtomicBool = AtomicBool::new(false);

/// Why the game keeps its own shader.
#[derive(Debug, thiserror::Error)]
pub enum HandoverError {
    #[error("the game's exe was not found in the process")]
    NoImage,
    #[error("the exe's build stamp could not be read")]
    NoStamp,
    #[error("the exe's build stamp is {0:#010X}, not a build whose patch spots the mod knows")]
    OtherBuild(u32),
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

/// Hands `shader` over in place of the game's culling shader, from the next
/// time the game builds its renderer.
pub fn replace_culling_shader(shader: &'static [u8]) -> Result<(), HandoverError> {
    let (image, build) = known_build()?;
    let handover = build
        .culling_shader
        .as_ref()
        .ok_or(HandoverError::NotOnThisBuild {
            build: build.name,
            what: "its culling shader",
        })?;
    replace(image, [(handover, shader)], &CULLING_HANDED)
}

/// Hands these three over in place of the game's own that shade the corners,
/// in the order they run, all of them or none.
pub fn replace_corner_shaders(shaders: [&'static [u8]; 3]) -> Result<(), HandoverError> {
    let (image, build) = known_build()?;
    let [shade, keep, enlarge] =
        build
            .corner_shaders
            .as_ref()
            .ok_or(HandoverError::NotOnThisBuild {
                build: build.name,
                what: "the shaders that shade the corners",
            })?;
    let [first, second, third] = shaders;
    replace(
        image,
        [
            (&shade.handover, first),
            (&keep.handover, second),
            (&enlarge.handover, third),
        ],
        &CORNERS_HANDED,
    )
}

fn known_build() -> Result<(Image, &'static Build), HandoverError> {
    let image = Image::main().ok_or(HandoverError::NoImage)?;
    let stamp = image.stamp().ok_or(HandoverError::NoStamp)?;
    let build = game::build(stamp).ok_or(HandoverError::OtherBuild(stamp))?;
    Ok((image, build))
}

/// Checks every call and every shader of the game's, makes all stubs ready
/// and only then points the first call at its own.
fn replace<const N: usize>(
    image: Image,
    shaders: [(&ShaderHandover, &'static [u8]); N],
    handed: &AtomicBool,
) -> Result<(), HandoverError> {
    for (handover, _) in &shaders {
        image.check(&[
            (handover.take.run, handover.take.bytes),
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
        let original = image.address(take.thunk).ok_or(PatchError::OutOfReach)?;
        let cave = Cave::reserve(image, stub::STUB_LEN)?;
        cave.fill(&stub::stub(shader.as_ptr().addr(), length, original))?;
        let call = take
            .run
            .checked_add(take.call_at)
            .ok_or(PatchError::OutOfReach)?;
        ready.push((call, take.thunk, cave.address()));
    }
    for (call, thunk, stub) in ready {
        redirect_call(image, call, thunk, stub)?;
    }
    Ok(())
}
