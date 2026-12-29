//! Stops the game drawing cars, houses, trees and props that stand hidden
//! behind something else. The game tests each against the depth of the frame
//! before, with a tolerance that lets only things within 1.67 m of the camera
//! hide a car or a house. The mod hands it a culling shader of our own, which
//! compares in metres and follows the lines of sight as the camera moves.

pub mod shader;

use acevo_core::log::Feature;
use acevo_hook::shader_handover;

/// The name this fix's lines carry in the mod's log.
const LOG: Feature = Feature::new("rendering/occlusion-culling");

/// Puts our shader where the game hands its own over, which counts from the
/// next time the game builds its renderer.
pub fn install() {
    match shader_handover::replace_culling_shader(shader::CULLING) {
        Ok(()) => LOG.info(
            "the game picks what it draws with the mod's own shader, which leaves out what stands hidden behind something else",
        ),
        Err(error) => LOG.warning(&format!(
            "{error}, so the game keeps its own culling shader and draws hidden objects"
        )),
    }
}
