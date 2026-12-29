//! Windows' fine timer, which wakes a thread within a fraction of a
//! millisecond of the time it asked for, where a plain sleep may take one or
//! two more.

use std::ptr;

use crate::sys::win32::{
    CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, CloseHandle, CreateWaitableTimerExW, HANDLE,
    SetWaitableTimer, TIMER_ALL_ACCESS, WAIT_OBJECT_0, WaitForSingleObject,
};

/// A timer one thread sleeps on.
#[derive(Debug)]
pub struct FineTimer(HANDLE);

// SAFETY: the handle is the process's, and Windows takes it from any thread.
unsafe impl Send for FineTimer {}
// SAFETY: as above, and each call goes through Windows, which orders them.
unsafe impl Sync for FineTimer {}

impl FineTimer {
    /// A new timer, or none where Windows has no fine one, as before
    /// Windows 10 1803.
    pub fn new() -> Option<FineTimer> {
        // SAFETY: the call takes no attributes and no name, and answers a handle or null.
        let timer = unsafe {
            CreateWaitableTimerExW(
                ptr::null(),
                ptr::null(),
                CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
                TIMER_ALL_ACCESS,
            )
        };
        (!timer.is_null()).then_some(FineTimer(timer))
    }

    /// Sleeps for so many milliseconds, up to a second, and answers whether
    /// it did. Where the timer fails it comes back at once, and it never
    /// sleeps past two seconds.
    pub fn sleep(&self, millis: f64) -> bool {
        /// How long the timer may take before it counts as lost.
        const LOST: u32 = 2_000;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "the time is held to a second, ten million steps of 100 ns"
        )]
        let steps = (millis.clamp(0.0, 1_000.0) * 1e4) as i64;
        // a time below zero counts from now on
        let due = -steps;
        // SAFETY: the handle is this timer's own, the time lives for the call, and no routine is named.
        let set = unsafe { SetWaitableTimer(self.0, &raw const due, 0, None, ptr::null(), 0) };
        if set == 0 {
            return false;
        }
        // SAFETY: the handle is this timer's own and open.
        unsafe { WaitForSingleObject(self.0, LOST) == WAIT_OBJECT_0 }
    }
}

impl Drop for FineTimer {
    fn drop(&mut self) {
        // SAFETY: the handle is this timer's own and is closed once, here.
        unsafe { CloseHandle(self.0) };
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;

    #[test]
    fn a_sleep_takes_as_long_as_it_was_asked_to_and_not_much_more() {
        let timer = FineTimer::new().unwrap();
        let slept = |millis| {
            let start = Instant::now();
            assert!(timer.sleep(millis));
            start.elapsed().as_secs_f64() * 1e3
        };
        assert!((19.0..500.0).contains(&slept(20.0)));
        // a plain sleep takes a whole tick of Windows' clock, up to 16 ms, for each of these
        let start = Instant::now();
        for _ in 0..40 {
            slept(1.0);
        }
        let all = start.elapsed().as_secs_f64() * 1e3;
        assert!((38.0..400.0).contains(&all), "{all}");
        assert!(slept(0.0) < 100.0);
        assert!(slept(-5.0) < 100.0);
    }
}
