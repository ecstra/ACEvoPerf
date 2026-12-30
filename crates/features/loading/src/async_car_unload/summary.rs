//! What the log says of the cars that went as the game ends.

use std::time::Duration;

use base::aside::Totals;

/// The line for the end of the log.
pub fn summary(totals: &Totals) -> String {
    let Totals {
        aside,
        longest,
        at_once,
    } = totals;
    if *aside == 0 && *at_once == 0 {
        return "no car went".to_owned();
    }
    format!(
        "{aside} parts of cars that went were given back beside the game, the longest in {:.1} ms, and {at_once} by the game itself",
        longest.as_secs_f64() * 1_000.0
    )
}

/// The line behind it, on the sets of materials that went over the frames,
/// where there were any.
pub fn over_frames(sets: u64, longest: Duration) -> Option<String> {
    (sets > 0).then(|| {
        format!(
            "{sets} sets of their materials were given back over the frames, {:.1} ms in one at most",
            longest.as_secs_f64() * 1_000.0
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sets_have_a_line_of_their_own() {
        assert_eq!(over_frames(0, Duration::ZERO), None);
        assert_eq!(
            over_frames(5_120, Duration::from_micros(740)).unwrap(),
            "5120 sets of their materials were given back over the frames, 0.7 ms in one at most"
        );
    }

    #[test]
    fn the_summary_says_how_many_went_where() {
        let with = |aside, longest, at_once| {
            summary(&Totals {
                aside,
                longest: Duration::from_micros(longest),
                at_once,
            })
        };
        assert_eq!(with(0, 0, 0), "no car went");
        assert_eq!(
            with(3, 14_250, 1),
            "3 parts of cars that went were given back beside the game, the longest in 14.2 ms, and 1 by the game itself"
        );
        assert_eq!(
            with(0, 0, 2),
            "0 parts of cars that went were given back beside the game, the longest in 0.0 ms, and 2 by the game itself"
        );
        assert_eq!(
            with(1, 900, 0),
            "1 parts of cars that went were given back beside the game, the longest in 0.9 ms, and 0 by the game itself"
        );
    }
}
