//! What the emptying did this session, for the summary at the end of the
//! log. The game gives the numbers of one frame back in one go, so the
//! frame's counter tells where the next frame starts.

use std::time::Duration;

/// The entries emptied so far, and the frame that had the most work.
#[derive(Debug, Default)]
pub struct Tally {
    emptied: u64,
    frame: Option<u32>,
    in_frame: u32,
    took: Duration,
    most: u32,
    longest: Duration,
}

impl Tally {
    pub const fn new() -> Tally {
        Tally {
            emptied: 0,
            frame: None,
            in_frame: 0,
            took: Duration::ZERO,
            most: 0,
            longest: Duration::ZERO,
        }
    }

    /// Counts one entry emptied in `frame`, and answers whether it is the
    /// session's first.
    pub fn count(&mut self, frame: u32, took: Duration) -> bool {
        if self.frame != Some(frame) {
            self.frame = Some(frame);
            self.in_frame = 0;
            self.took = Duration::ZERO;
        }
        self.in_frame = self.in_frame.saturating_add(1);
        self.took = self.took.saturating_add(took);
        self.most = self.most.max(self.in_frame);
        self.longest = self.longest.max(self.took);
        self.emptied = self.emptied.saturating_add(1);
        self.emptied == 1
    }

    /// The time the newest frame has spent on it so far.
    pub fn frame_took(&self) -> Duration {
        self.took
    }

    /// The line for the summary.
    pub fn summary(&self) -> String {
        if self.emptied == 0 {
            return "no texture was deleted, so no entry had to be emptied".to_owned();
        }
        format!(
            "{} entries of deleted textures and buffers emptied, {} at most in one frame, and {:.2} ms at most spent on it in one frame",
            self.emptied,
            self.most,
            self.longest.as_secs_f64() * 1000.0
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn us(us: u64) -> Duration {
        Duration::from_micros(us)
    }

    #[test]
    fn a_session_with_no_deleted_texture_says_so() {
        assert_eq!(
            Tally::new().summary(),
            "no texture was deleted, so no entry had to be emptied"
        );
    }

    #[test]
    fn only_the_first_entry_of_a_session_is_the_first() {
        let mut tally = Tally::new();
        assert!(tally.count(7, us(1)));
        assert!(!tally.count(7, us(1)));
        assert!(!tally.count(8, us(1)));
    }

    #[test]
    fn one_frame_s_entries_and_time_add_up() {
        let mut tally = Tally::new();
        for _ in 0..3 {
            tally.count(7, us(40));
        }
        assert_eq!(
            tally.summary(),
            "3 entries of deleted textures and buffers emptied, 3 at most in one frame, and 0.12 ms at most spent on it in one frame"
        );
    }

    #[test]
    fn a_frame_s_time_grows_with_each_entry_and_starts_over_with_the_next() {
        let mut tally = Tally::new();
        assert_eq!(tally.frame_took(), Duration::ZERO);
        tally.count(7, us(40));
        tally.count(7, us(30));
        assert_eq!(tally.frame_took(), us(70));
        tally.count(8, us(5));
        assert_eq!(tally.frame_took(), us(5));
    }

    #[test]
    fn the_worst_frame_stands_and_the_total_goes_on() {
        let mut tally = Tally::new();
        for (frame, entries, each) in [(1, 2, 10), (2, 5, 20), (3, 1, 300), (4, 1, 10)] {
            for _ in 0..entries {
                tally.count(frame, us(each));
            }
        }
        // the frame with the most entries and the one that took longest are two
        assert_eq!(
            tally.summary(),
            "9 entries of deleted textures and buffers emptied, 5 at most in one frame, and 0.30 ms at most spent on it in one frame"
        );
    }

    #[test]
    fn a_frame_counter_that_starts_over_is_a_new_frame() {
        let mut tally = Tally::new();
        tally.count(900, us(10));
        tally.count(0, us(10));
        assert_eq!(
            tally.summary(),
            "2 entries of deleted textures and buffers emptied, 1 at most in one frame, and 0.01 ms at most spent on it in one frame"
        );
    }
}
