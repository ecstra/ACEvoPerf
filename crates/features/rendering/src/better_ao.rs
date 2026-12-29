//! Shades the corners of the picture without a dark veil around things. The
//! game's own shading looks at four points a pixel and makes black dots of
//! them, forgets them the sooner the faster one drives, and lets the shade of
//! a pole run over the house behind it. The mod hands it three shaders of our
//! own, which take the same inputs and write to the same places.

pub mod shader;

use acevo_core::log::Feature;
use acevo_hook::shader_handover;

/// The name this fix's lines carry in the mod's log.
const LOG: Feature = Feature::new("rendering/better-ao");

/// Puts our shaders where the game hands its own over, which counts from the
/// next time the game builds its renderer.
pub fn install() {
    match shader_handover::replace_corner_shaders(shader::SHADERS) {
        Ok(()) => LOG.info(
            "the game shades corners with the mod's own shaders, which leave no dark veil around things",
        ),
        Err(error) => LOG.warning(&format!(
            "{error}, so the game keeps its own shading of corners with the dark veil around things"
        )),
    }
}
