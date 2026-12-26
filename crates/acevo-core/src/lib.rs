//! What every part of the mod shares: settings, logging, game build checks,
//! the events the diagnostics listen to and a thread that drops things.

pub mod aside;
pub mod bmp;
pub mod events;
pub mod game_build;
pub mod header;
pub mod log;
pub mod package;
pub mod scrub;
pub mod unsupported;
