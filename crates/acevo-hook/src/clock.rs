//! The local wall clock, which the mod's log shares with the game's.

use acevo_core::log::WallClock;
use acevo_sys::win32::{GetLocalTime, SYSTEMTIME};

/// The local time now, to the millisecond.
pub fn local_time() -> WallClock {
    let mut now = SYSTEMTIME::default();
    // SAFETY: GetLocalTime fills the struct it is given and keeps no pointer to it.
    unsafe { GetLocalTime(&raw mut now) };
    WallClock {
        hour: now.wHour,
        minute: now.wMinute,
        second: now.wSecond,
        millis: now.wMilliseconds,
    }
}
