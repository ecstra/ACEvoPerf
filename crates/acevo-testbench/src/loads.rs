//! When the world around the camera is loaded, from how many loads the game
//! has open.

use std::time::{Duration, Instant};

/// The world is loaded once no more loads than this were open for a second.
/// A few come and go in it at any time.
const FEW_LOADS: u32 = 20;
const QUIET_FOR: Duration = Duration::from_secs(1);

/// Since when only a few loads are open.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Quiet(Option<Instant>);

impl Quiet {
    pub(crate) const NOT_YET: Quiet = Quiet(None);

    /// Looks at the loads open now, and answers whether the world is loaded.
    pub(crate) fn is_loaded(&mut self, now: Instant, open: u32) -> bool {
        if open > FEW_LOADS {
            self.0 = None;
            return false;
        }
        now.saturating_duration_since(*self.0.get_or_insert(now)) >= QUIET_FOR
    }
}

/// The least and the most the world gets to load at a replay's start, and
/// how long it gets where nobody can say how many loads are open.
const SHORTEST_WAIT: Duration = Duration::from_secs(2);
pub(crate) const LONGEST_WAIT: Duration = Duration::from_secs(60);
const BLIND_WAIT: Duration = Duration::from_secs(15);

/// The wait for the world while a replay stands at its start.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Wait {
    since: Instant,
    quiet: Quiet,
}

impl Wait {
    pub(crate) fn since(since: Instant) -> Wait {
        Wait {
            since,
            quiet: Quiet::NOT_YET,
        }
    }

    pub(crate) fn so_far(&self, now: Instant) -> Duration {
        now.saturating_duration_since(self.since)
    }

    /// Whether the world is there, or was waited for as long as it gets.
    pub(crate) fn is_over(&mut self, now: Instant, open: Option<u32>) -> bool {
        let waited = self.so_far(now);
        let is_loaded = match open {
            Some(open) => self.quiet.is_loaded(now, open) && waited >= SHORTEST_WAIT,
            None => waited >= BLIND_WAIT,
        };
        is_loaded || waited >= LONGEST_WAIT
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_world_is_loaded_after_a_second_with_few_loads() {
        let start = Instant::now();
        let mut quiet = Quiet::NOT_YET;
        for (millis, open, loaded) in [
            (0, 3_000, false),
            (500, 20, false),
            (1_499, 20, false),
            (1_500, 0, true),
            // a new wave starts the second again
            (1_600, 21, false),
            (1_700, 5, false),
            (2_699, 5, false),
            (2_700, 5, true),
        ] {
            let now = start + Duration::from_millis(millis);
            assert_eq!(quiet.is_loaded(now, open), loaded, "at {millis} ms");
        }
    }
}
