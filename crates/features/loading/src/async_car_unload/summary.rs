//! What the log says of the cars that went as the game ends.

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
