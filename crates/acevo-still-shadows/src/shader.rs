//! The shaders that put a kept picture into the game's. Their one source is
//! `together.hlsl`, and the mod carries them compiled and signed, since a
//! player's machine has no shader compiler to rely on.

use acevo_hook::still_shadows::Shaders;

/// The compiled shaders, ready for Direct3D.
pub static TOGETHER: Shaders = Shaders {
    corners: include_bytes!("corners.dxil"),
    depth: include_bytes!("depth.dxil"),
};

#[cfg(test)]
mod tests;
