//! What records and drives the game in a test build. The mod's own crate
//! depends on this one behind its `diag` feature alone, so a player build
//! never carries it. It may use the fixes, and none of them uses it.

/// The keys that play a drive back and hold the mod against the game's own
/// way.
pub mod bench;
/// The hooks into the game that only these two need.
pub mod hook;
/// The recorders of a session, each a file in its folder.
pub mod record;
