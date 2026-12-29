//! The game's own structures and the places in its code, with the raw
//! bindings to Windows passed through from `engine`.

pub use engine::sys::{d3d12, dstorage, dxgi, ntdll, win32};

pub mod game;
