//! When the file is written. The library is closed to the game's threads
//! meanwhile, so it waits for a moment in which the game wants no shader.

use std::time::Duration;

/// How long no shader was asked for before the file is written. The game asks
/// for hundreds in a row as it starts.
const QUIET: Duration = Duration::from_secs(10);

/// How long at least from one writing to the next, so a drive that meets a new
/// shader every few seconds does not write all of them each time.
const APART: Duration = Duration::from_secs(60);

/// Whether to write now, with so many new ones, the last shader asked for so
/// long ago and the file last written so long ago, if it was.
pub fn is_due(new: usize, asked: Duration, written: Option<Duration>) -> bool {
    new > 0 && asked >= QUIET && written.is_none_or(|written| written >= APART)
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn secs(secs: u64) -> Duration {
        Duration::from_secs(secs)
    }

    #[test]
    fn it_is_written_once_the_game_has_asked_for_none_for_ten_seconds() {
        assert!(!is_due(677, secs(9), None));
        assert!(is_due(677, secs(10), None));
        assert!(is_due(1, secs(10), None));
        assert!(!is_due(0, secs(1_000), None));
    }

    #[test]
    fn it_is_written_once_a_minute_at_most() {
        assert!(!is_due(1, secs(20), Some(secs(59))));
        assert!(is_due(1, secs(20), Some(secs(60))));
        assert!(!is_due(1, secs(5), Some(secs(600))));
        assert!(!is_due(0, secs(20), Some(secs(600))));
    }
}
