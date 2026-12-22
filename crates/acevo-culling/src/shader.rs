//! The culling shader. Its source is `culling.hlsl`, and the mod carries it
//! compiled and signed as `culling.dxil`, since a player's machine has no
//! shader compiler to rely on.

/// The compiled shader, ready for Direct3D.
pub static CULLING: &[u8] = include_bytes!("culling.dxil");

#[cfg(test)]
mod tests;
