//! The local wall clock, which the mod's log shares with the game's, and
//! the performance counter, which PresentMon stamps frames with.

use acevo_core::log::{LocalDateTime, WallClock};
use acevo_sys::win32::{GetLocalTime, QueryPerformanceCounter, SYSTEMTIME};

/// The performance counter now, or `None` where Windows does not answer.
pub fn performance_counter() -> Option<i64> {
    let mut counter = 0;
    // SAFETY: QueryPerformanceCounter fills the value it is given and keeps no pointer to it.
    let answered = unsafe { QueryPerformanceCounter(&raw mut counter) };
    (answered != 0).then_some(counter)
}

/// The local time now, to the millisecond.
pub fn local_time() -> WallClock {
    local_date_time().time
}

/// The local date and time now, read at one moment so the two agree.
pub fn local_date_time() -> LocalDateTime {
    let mut now = SYSTEMTIME::default();
    // SAFETY: GetLocalTime fills the struct it is given and keeps no pointer to it.
    unsafe { GetLocalTime(&raw mut now) };
    LocalDateTime {
        year: now.wYear,
        month: now.wMonth,
        day: now.wDay,
        time: WallClock {
            hour: now.wHour,
            minute: now.wMinute,
            second: now.wSecond,
            millis: now.wMilliseconds,
        },
    }
}
