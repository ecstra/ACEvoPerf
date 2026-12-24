//! Whether the game has used more video memory than Windows gives it for so
//! long that a player should be able to read why it is slow.

/// How many seconds in a row count, since a graphics change goes past the
/// budget for less than one.
const SECONDS: u32 = 10;

/// The seconds in a row the game has been over its budget.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Over(u32);

impl Over {
    /// One more second with so much in use. Answers whether it has been over
    /// the budget for long enough.
    pub(crate) fn second(&mut self, used: u64, budget: u64) -> bool {
        self.0 = if used > budget {
            self.0.saturating_add(1)
        } else {
            0
        };
        self.0 >= SECONDS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ten_seconds_in_a_row_over_the_budget_count() {
        let mut over = Over::default();
        for _ in 0..9 {
            assert!(!over.second(5_101, 5_100));
        }
        assert!(over.second(5_101, 5_100));
    }

    #[test]
    fn a_second_within_the_budget_starts_the_count_again() {
        let mut over = Over::default();
        for _ in 0..9 {
            assert!(!over.second(6_000, 5_100));
        }
        // exactly the budget is within it
        assert!(!over.second(5_100, 5_100));
        for _ in 0..9 {
            assert!(!over.second(6_000, 5_100));
        }
        assert!(over.second(6_000, 5_100));
    }
}
