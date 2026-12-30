//! What the mod needs of a running game and knows of none. Nothing here names
//! a fix, a version of the game or an address in it, and all raw calls into
//! Windows, DirectStorage and Direct3D are wrapped here.

#![expect(unsafe_code, reason = "the safe wrappers over the raw bindings in sys")]

/// The raw bindings.
pub mod sys;

// changing the game's code and hearing of what it does
pub mod guard;
pub mod import_calls;
pub mod imports;
pub mod listeners;
pub mod patch;

// the process and Windows around it
pub mod clock;
pub mod dialog;
pub mod dxgi;
pub mod exit_hook;
pub mod fine_timer;
pub mod process;
pub mod system;
pub mod window;

// the graphics card and the disk
pub mod com;
pub mod dstorage;
pub mod orders;
#[cfg(any(test, feature = "software-gpu"))]
pub mod software_gpu;
