//! What lies in video memory, how much room each part of the game gets there,
//! and how memory is given out and taken back without a frame waiting for it.

pub mod batched_uploads;
pub mod exit_freeze_fix;
pub mod free_unused_buffers;
pub mod gpu_crash_fix;
pub mod gradual_cleanup;
pub mod mesh_packing;
pub mod settings_change_fix;
pub mod shared;
