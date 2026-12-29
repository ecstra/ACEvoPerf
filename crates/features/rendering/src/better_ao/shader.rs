//! The three shaders. Their sources are `shade.hlsl`, `keep.hlsl` and
//! `enlarge.hlsl`, and the mod carries them compiled and signed, since a
//! player's machine has no shader compiler to rely on.

/// The compiled shaders in the order they run, ready for Direct3D.
pub static SHADERS: [&[u8]; 3] = [
    include_bytes!("shade.dxil"),
    include_bytes!("keep.dxil"),
    include_bytes!("enlarge.dxil"),
];

#[cfg(test)]
mod tests;
