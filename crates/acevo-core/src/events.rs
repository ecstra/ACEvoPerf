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

/// Passes of a texture load through its wait for a free tile, each one a
/// moment the texture tile pool was full.
pub static TILE_POOL_WAITS: Counter = Counter::new();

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
    fn a_take_starts_the_count_again() {
        let counter = Counter::new();
        counter.add(5);
        assert_eq!(counter.take(), 5);
        assert_eq!(counter.take(), 0);
        counter.add(1);
        assert_eq!(counter.take(), 1);
    }
}
