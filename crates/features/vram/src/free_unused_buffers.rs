//! Gives back the video memory DirectStorage keeps ready for decompressing
//! on the GPU, about 260 MB on 1.2.3. The game stores its files plain and
//! never asks for it, so its own sizing shares the memory between textures
//! and meshes instead.

pub mod builds;

use base::log::Feature;
use engine::dstorage::{Core, DStorageConfiguration1};
use game::{Unknown, running};

/// The name this fix's lines carry in the mod's log.
const LOG: Feature = Feature::new("vram/free-unused-buffers");

/// Turns the decompression off, which counts only before the game asks
/// DirectStorage for its factory.
pub fn install(core: &Core) {
    let (stamp, plain) = match running() {
        Ok((_, version)) => (version.stamp(), builds::stores_plain(version)),
        Err(Unknown::OtherBuild(stamp)) => (stamp, false),
        Err(Unknown::NoImage | Unknown::NoStamp) => {
            LOG.warning(
                "the exe's build stamp could not be read, so DirectStorage keeps its memory for decompressing on the GPU",
            );
            return;
        }
    };
    if !plain {
        LOG.warning(&format!(
            "the exe's build stamp is {stamp:#010X}, whose files were not checked, so DirectStorage keeps its memory for decompressing on the GPU"
        ));
        return;
    }
    let answer = core.configure(&DStorageConfiguration1 {
        disable_gpu_decompression: 1,
        ..DStorageConfiguration1::default()
    });
    if answer >= 0 {
        LOG.info("DirectStorage gives back its memory for decompressing on the GPU, which the game never uses");
    } else {
        LOG.warning(&format!(
            "DirectStorage answered {answer:#010X}, so it keeps its memory for decompressing on the GPU"
        ));
    }
}
