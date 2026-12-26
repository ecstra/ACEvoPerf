//! What the log says of old shapes as the game ends.

use acevo_core::aside::Totals;

/// The line for the end of the log.
pub fn summary(totals: &Totals) -> String {
    let Totals {
        aside,
        longest,
        at_once,
    } = totals;
    if *aside == 0 && *at_once == 0 {
        return "the physics was done with no solid shapes".to_owned();
    }
    format!(
        "{aside} groups of solid shapes were deleted beside the physics, the longest in {:.1} ms, and {at_once} by the physics itself",
        longest.as_secs_f64() * 1_000.0
    )
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn the_summary_says_how_many_went_where() {
        let with = |aside, longest, at_once| {
            summary(&Totals {
                aside,
                longest: Duration::from_micros(longest),
                at_once,
            })
        };
        assert_eq!(with(0, 0, 0), "the physics was done with no solid shapes");
        assert_eq!(
            with(3, 14_250, 1),
            "3 groups of solid shapes were deleted beside the physics, the longest in 14.2 ms, and 1 by the physics itself"
        );
        assert_eq!(
            with(0, 0, 2),
            "0 groups of solid shapes were deleted beside the physics, the longest in 0.0 ms, and 2 by the physics itself"
        );
        assert_eq!(
            with(1, 900, 0),
            "1 groups of solid shapes were deleted beside the physics, the longest in 0.9 ms, and 0 by the physics itself"
        );
    }
}
