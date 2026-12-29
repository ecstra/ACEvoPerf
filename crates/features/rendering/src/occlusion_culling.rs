//! Stops the game drawing cars, houses, trees and props that stand hidden
//! behind something else. The game tests each against the depth of the frame
//! before, with a tolerance that lets only things within 1.67 m of the camera
//! hide a car or a house. The mod hands it a culling shader of our own, which
//! compares in metres and follows the lines of sight as the camera moves.

pub mod places;
pub mod shader;

use std::sync::atomic::AtomicBool;

use base::log::Feature;
use game::running;

use self::places::Places;
use crate::shared::shader_handover::{HandoverError, replace};

/// The name this fix's lines carry in the mod's log.
const LOG: Feature = Feature::new("rendering/occlusion-culling");

static HANDED: AtomicBool = AtomicBool::new(false);

/// Puts our shader where the game hands its own over, which counts from the
/// next time the game builds its renderer.
pub fn install() {
    match replace_culling_shader(shader::CULLING) {
        Ok(()) => LOG.info(
            "the game picks what it draws with the mod's own shader, which leaves out what stands hidden behind something else",
        ),
        Err(error) => LOG.warning(&format!(
            "{error}, so the game keeps its own culling shader and draws hidden objects"
        )),
    }
}

/// Hands `shader` over in place of the game's culling shader, from the next
/// time the game builds its renderer.
pub fn replace_culling_shader(shader: &'static [u8]) -> Result<(), HandoverError> {
    let (image, version) = running()?;
    let places = Places::of(version).ok_or(HandoverError::NotOnThisBuild {
        build: version.name(),
        what: "its culling shader",
    })?;
    replace(image, [(&places.handover, shader)], &HANDED)
}
