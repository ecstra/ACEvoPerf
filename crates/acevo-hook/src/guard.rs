//! Keeps a panic in the mod's own work from unwinding into the game.

use std::panic::{AssertUnwindSafe, catch_unwind};

/// Runs `work` and answers with its result, or with `fallback` where it
/// panics. Whatever the work left half done stays that way, which is the
/// price of the game never seeing the panic.
pub fn guard<T>(fallback: T, work: impl FnOnce() -> T) -> T {
    catch_unwind(AssertUnwindSafe(work)).unwrap_or(fallback)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_with_the_work_when_it_finishes() {
        assert_eq!(guard(7, || 3), 3);
    }

    #[test]
    fn answers_with_the_fallback_when_the_work_panics() {
        assert_eq!(guard(7, || panic!("the mod's own work failed")), 7);
    }
}
