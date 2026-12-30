//! Probes, traces and samplers for development builds. Only the mod's own
//! crate depends on this crate, behind its `diag` feature, so a player build
//! never carries them.

pub mod asked;
pub mod car_steps;
pub mod car_steps_recorder;
pub mod exception_log;
pub mod exceptions;
pub mod experiment;
pub mod experiment_apply;
pub mod frame_jobs;
pub mod gpu_steps;
pub mod gpu_timing;
pub mod ground_record;
pub mod ground_textures;
pub mod ground_watch;
pub mod load_looks;
pub mod load_looks_recorder;
pub mod memory;
pub mod menu_pictures;
pub mod passes;
pub mod places;
pub mod places_recorder;
pub mod placings;
pub mod placings_recorder;
pub mod pools;
pub mod sampler;
pub mod session;
pub mod session_start;
pub mod stalls;
pub mod stalls_recorder;
pub mod steps;
pub mod steps_recorder;
pub mod streamer;
pub mod system_memory;
pub mod system_memory_recorder;
pub mod texture_record;

use base::log::Feature;

/// The name the diagnostics' lines carry in the mod's log.
const LOG: Feature = Feature::new("diag");
