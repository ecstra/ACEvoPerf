//! The plain parts everything shares, with no call into Windows and none into
//! the game: the log, the versions of the game the mod knows, its package,
//! the counts the recorders of a test build read, and a thread that drops
//! things.

pub mod aside;
pub mod bmp;
pub mod events;
pub mod game_build;
pub mod header;
pub mod log;
pub mod package;
pub mod scrub;
pub mod unsupported;
