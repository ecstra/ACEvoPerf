//! Counts the working crates keep of what they see in the game. A working
//! crate only adds to them, and a development build's diagnostics read and
//! reset them, so no working crate ever imports the diagnostics.

use std::sync::atomic::{AtomicU64, Ordering};

/// A count any thread adds to and one reader takes.
#[derive(Debug, Default)]
pub struct Counter(AtomicU64);

impl Counter {
    pub const fn new() -> Self {
        Counter(AtomicU64::new(0))
    }

    pub fn add(&self, count: u64) {
        self.0.fetch_add(count, Ordering::Relaxed);
    }

    /// The count since the last take, which starts it again from zero.
    pub fn take(&self) -> u64 {
        self.0.swap(0, Ordering::Relaxed)
    }
}

/// The highest value any thread reported since the last take.
#[derive(Debug, Default)]
pub struct Peak(AtomicU64);

impl Peak {
    pub const fn new() -> Self {
        Peak(AtomicU64::new(0))
    }

    pub fn report(&self, value: u64) {
        self.0.fetch_max(value, Ordering::Relaxed);
    }

    /// The highest value since the last take, which starts it again from zero.
    pub fn take(&self) -> u64 {
        self.0.swap(0, Ordering::Relaxed)
    }
}

/// Passes of a texture load through its wait for a free tile, each one a
/// moment the texture tile pool was full.
pub static TILE_POOL_WAITS: Counter = Counter::new();

/// Passes through that wait where the game's frame counter could not be read,
/// which would keep the hang fix from ever acting.
pub static TILE_WAIT_COUNTER_UNREAD: Counter = Counter::new();

/// The longest the frame counter stood still while a load waited, in
/// milliseconds.
pub static TILE_WAIT_LONGEST_STOP_MS: Peak = Peak::new();

/// Entries of deleted textures and buffers emptied.
pub static TEXTURE_ENTRIES_EMPTIED: Counter = Counter::new();

/// The longest one frame spent on emptying them, in microseconds.
pub static TEXTURE_ENTRIES_LONGEST_US: Peak = Peak::new();

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_take_answers_everything_added_since_the_last() {
        let counter = Counter::new();
        counter.add(3);
        counter.add(4);
        assert_eq!(counter.take(), 7);
    }

    #[test]
    fn a_peak_keeps_the_highest_report() {
        let peak = Peak::new();
        peak.report(3_700);
        peak.report(250);
        peak.report(1_200);
        assert_eq!(peak.take(), 3_700);
    }

    #[test]
    fn a_peak_starts_again_after_a_take() {
        let peak = Peak::new();
        peak.report(9);
        assert_eq!(peak.take(), 9);
        assert_eq!(peak.take(), 0);
        peak.report(2);
        assert_eq!(peak.take(), 2);
    }

    #[test]
    fn a_take_starts_the_count_again() {
        let counter = Counter::new();
        counter.add(5);
        assert_eq!(counter.take(), 5);
        assert_eq!(counter.take(), 0);
        counter.add(1);
        assert_eq!(counter.take(), 1);
    }
}
