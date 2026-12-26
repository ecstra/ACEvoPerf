//! What the log says of old ground as the game ends.

use acevo_core::aside::Totals;

/// The line for the end of the log.
pub fn summary(totals: &Totals) -> String {
    let Totals {
        aside,
        longest,
        at_once,
    } = totals;
    if *aside == 0 && *at_once == 0 {
        return "no ground was left behind".to_owned();
    }
    format!(
        "the memory of {aside} pieces of ground left behind was given back beside the frame, the longest in {:.1} ms, and of {at_once} within a frame",
        longest.as_secs_f64() * 1_000.0
    )
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn the_summary_says_how_many_pieces_went_where() {
        let with = |aside, longest, at_once| {
            summary(&Totals {
                aside,
                longest: Duration::from_micros(longest),
                at_once,
            })
        };
        assert_eq!(with(0, 0, 0), "no ground was left behind");
        assert_eq!(
            with(6, 23_940, 0),
            "the memory of 6 pieces of ground left behind was given back beside the frame, the longest in 23.9 ms, and of 0 within a frame"
        );
        assert_eq!(
            with(0, 0, 2),
            "the memory of 0 pieces of ground left behind was given back beside the frame, the longest in 0.0 ms, and of 2 within a frame"
        );
    }
}
