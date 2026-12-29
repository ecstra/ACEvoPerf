//! The check's shaders. Their sources are `check.hlsl` and `gather.hlsl`, and
//! the mod carries them compiled and signed, since a player's machine has no
//! shader compiler to rely on.

use acevo_hook::visible_triangles::Shaders;

/// The compiled shaders, ready for Direct3D.
pub static CHECK: Shaders = Shaders {
    gather: include_bytes!("gather.dxil"),
    gather_samples: include_bytes!("gather_samples.dxil"),
    start: include_bytes!("start.dxil"),
    prepare: include_bytes!("prepare.dxil"),
    guess: include_bytes!("guess.dxil"),
    levels: include_bytes!("levels.dxil"),
    look: include_bytes!("look.dxil"),
    look_ways: include_bytes!("look_ways.dxil"),
    guess_alone: include_bytes!("guess_alone.dxil"),
    look_alone: include_bytes!("look_alone.dxil"),
    look_alone_ways: include_bytes!("look_alone_ways.dxil"),
    settle: include_bytes!("settle.dxil"),
    carry: include_bytes!("carry.dxil"),
};

#[cfg(test)]
mod tests;
