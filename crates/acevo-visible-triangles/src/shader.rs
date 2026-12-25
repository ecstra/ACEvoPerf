//! The check's four shaders. Their one source is `check.hlsl`, and the mod
//! carries them compiled and signed, since a player's machine has no shader
//! compiler to rely on.

use acevo_hook::visible_triangles::Shaders;

/// The compiled shaders, ready for Direct3D.
pub static CHECK: Shaders = Shaders {
    levels: include_bytes!("levels.dxil"),
    prepare: include_bytes!("prepare.dxil"),
    check: include_bytes!("check.dxil"),
    settle: include_bytes!("settle.dxil"),
};

#[cfg(test)]
mod tests;
