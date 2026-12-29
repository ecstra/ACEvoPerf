//! Shades the corners of the picture without a dark veil around things. The
//! game's own shading looks at four points a pixel and makes black dots of
//! them, forgets them the sooner the faster one drives, and lets the shade of
//! a pole run over the house behind it. The mod hands it three shaders of our
//! own, which take the same inputs and write to the same places.

pub mod places;
pub mod shader;

use std::sync::atomic::AtomicBool;

use base::log::Feature;
use game::running;

use self::places::Places;
use crate::shared::shader_handover::{HandoverError, replace};

/// The name this fix's lines carry in the mod's log.
const LOG: Feature = Feature::new("rendering/better-ao");

static HANDED: AtomicBool = AtomicBool::new(false);

/// Puts our shaders where the game hands its own over, which counts from the
/// next time the game builds its renderer.
pub fn install() {
    match replace_corner_shaders(shader::SHADERS) {
        Ok(()) => LOG.info(
            "the game shades corners with the mod's own shaders, which leave no dark veil around things",
        ),
        Err(error) => LOG.warning(&format!(
            "{error}, so the game keeps its own shading of corners with the dark veil around things"
        )),
    }
}

/// Hands these three over in place of the game's own that shade the corners,
/// in the order they run, all of them or none.
pub fn replace_corner_shaders(shaders: [&'static [u8]; 3]) -> Result<(), HandoverError> {
    let (image, version) = running()?;
    let places = Places::of(version).ok_or(HandoverError::NotOnThisBuild {
        build: version.name(),
        what: "the shaders that shade the corners",
    })?;
    let [shade, keep, enlarge] = &places.shaders;
    let [first, second, third] = shaders;
    replace(
        image,
        [
            (&shade.handover, first),
            (&keep.handover, second),
            (&enlarge.handover, third),
        ],
        &HANDED,
    )
}
