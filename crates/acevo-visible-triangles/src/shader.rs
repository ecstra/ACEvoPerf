//! The check's shaders. Their one source is `check.hlsl`, and the mod carries
//! them compiled and signed, since a player's machine has no shader compiler
//! to rely on.

use acevo_hook::visible_triangles::Shaders;

/// The compiled shaders, ready for Direct3D.
pub static CHECK: Shaders = Shaders {
    start: include_bytes!("start.dxil"),
    prepare: include_bytes!("prepare.dxil"),
    guess: include_bytes!("guess.dxil"),
    levels: include_bytes!("levels.dxil"),
    look: include_bytes!("look.dxil"),
    settle: include_bytes!("settle.dxil"),
    carry: include_bytes!("carry.dxil"),
};

#[cfg(test)]
mod tests;
