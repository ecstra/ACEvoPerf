//! Probes, traces and samplers for development builds. Only the entry crate
//! depends on this one, behind its `diag` feature, so a player build never
//! carries it.

pub mod memory;
pub mod sampler;
