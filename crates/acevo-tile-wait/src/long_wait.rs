//! When a texture load that waits on the full tile pool gives up although
//! the game goes on drawing. The net under everything that keeps the pool
//! from running over, so no wait lasts for good.

use std::time::{Duration, Instant};

/// Waiting loads are seen many thousand times a second, so after this long
/// with none the pool had room.
const GAP: Duration = Duration::from_millis(250);

/// A load for a finer level gives up after this long. Its texture keeps the
/// level it has and the game asks again.
const FINER_AFTER: Duration = Duration::from_secs(5);

/// A texture's first load gives up only after this long, since the game does
/// not ask again for each of those and the texture may stay missing.
const FIRST_AFTER: Duration = Duration::from_secs(20);

/// What to do with one wait, and what to log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Decision {
    pub gives_up: bool,
    pub note: Option<Note>,
}

impl Decision {
    const WAIT: Decision = Decision {
        gives_up: false,
        note: None,
    };
}

/// A line worth logging, once in each stretch of a full pool.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Note {
    /// Loads for finer levels give up from here on.
    Finer { after: Duration },
    /// First loads do too.
    First { after: Duration },
}

impl Note {
    pub fn line(&self) -> String {
        match self {
            Note::Finer { after } => format!(
                "texture loads waited {:.1} s on the full tile pool, so the ones for finer levels give up and the game asks again",
                after.as_secs_f64()
            ),
            Note::First { after } => format!(
                "texture loads waited {:.1} s on the full tile pool, so first loads give up too and a texture may stay missing",
                after.as_secs_f64()
            ),
        }
    }
}

/// The summary's line of the loads that gave up in the session.
pub fn summary(finer: u64, first: u64) -> String {
    let all = finer.saturating_add(first);
    if all == 0 {
        return "no texture load gave up on the full tile pool".to_owned();
    }
    let firsts = if first == 0 {
        "none".to_owned()
    } else {
        first.to_string()
    };
    format!("{all} texture loads gave up on the full tile pool, {firsts} of them a texture's first")
}

/// How long the pool has been full with loads waiting.
#[derive(Debug, Default)]
pub struct LongWait {
    /// When the stretch under way began and when a wait was last seen in it.
    stretch: Option<(Instant, Instant)>,
    finer_noted: bool,
    first_noted: bool,
}

impl LongWait {
    pub const fn new() -> LongWait {
        LongWait {
            stretch: None,
            finer_noted: false,
            first_noted: false,
        }
    }

    /// Decides one wait at `now`. `first` answers whether nothing of the
    /// texture is loaded yet, and is asked only once that matters.
    pub fn observe(&mut self, now: Instant, first: impl FnOnce() -> bool) -> Decision {
        let since = match self.stretch {
            Some((since, last)) if now.saturating_duration_since(last) <= GAP => since,
            _ => {
                *self = LongWait::new();
                now
            }
        };
        self.stretch = Some((since, now));
        let after = now.saturating_duration_since(since);
        let (noted, note) = if after >= FIRST_AFTER {
            (&mut self.first_noted, Note::First { after })
        } else if after >= FINER_AFTER && !first() {
            (&mut self.finer_noted, Note::Finer { after })
        } else {
            return Decision::WAIT;
        };
        let told = std::mem::replace(noted, true);
        Decision {
            gives_up: true,
            note: (!told).then_some(note),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    fn ms(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    /// Sees waits every 100 ms from `from` up to but not at `to`, none of
    /// which may give up.
    fn full(long: &mut LongWait, start: Instant, from: u64, to: u64) {
        for at in (from..to).step_by(100) {
            let decision = long.observe(start + ms(at), || true);
            assert!(!decision.gives_up, "at {at} ms");
        }
    }

    #[test]
    fn a_finer_level_gives_up_after_five_seconds_of_a_full_pool() {
        let start = Instant::now();
        let mut long = LongWait::new();
        full(&mut long, start, 0, 5_000);
        assert_eq!(long.observe(start + ms(4_999), || false), Decision::WAIT);
        assert_eq!(
            long.observe(start + ms(5_000), || false),
            Decision {
                gives_up: true,
                note: Some(Note::Finer { after: ms(5_000) }),
            }
        );
        // the others in the same stretch follow without a line of their own
        assert_eq!(
            long.observe(start + ms(5_001), || false),
            Decision {
                gives_up: true,
                note: None,
            }
        );
    }

    #[test]
    fn a_first_load_gives_up_only_after_twenty() {
        let start = Instant::now();
        let mut long = LongWait::new();
        full(&mut long, start, 0, 20_000);
        assert_eq!(
            long.observe(start + ms(20_000), || true),
            Decision {
                gives_up: true,
                note: Some(Note::First { after: ms(20_000) }),
            }
        );
        assert_eq!(
            long.observe(start + ms(20_050), || true),
            Decision {
                gives_up: true,
                note: None,
            }
        );
    }

    #[test]
    fn a_pool_that_had_room_starts_the_count_anew() {
        let start = Instant::now();
        let mut long = LongWait::new();
        full(&mut long, start, 0, 4_900);
        // the last wait was seen at 4,800 ms
        assert_eq!(long.observe(start + ms(5_051), || false), Decision::WAIT);
        full(&mut long, start, 5_151, 10_000);
        assert!(long.observe(start + ms(10_051), || false).gives_up);
    }

    #[test]
    fn a_gap_of_a_quarter_second_is_still_the_same_stretch() {
        let start = Instant::now();
        let mut long = LongWait::new();
        full(&mut long, start, 0, 4_900);
        assert!(long.observe(start + ms(5_050), || false).gives_up);
    }

    #[test]
    fn each_stretch_has_its_own_line() {
        let start = Instant::now();
        let mut long = LongWait::new();
        for from in [0, 60_000] {
            full(&mut long, start, from, from + 5_000);
            assert_eq!(
                long.observe(start + ms(from + 5_000), || false).note,
                Some(Note::Finer { after: ms(5_000) })
            );
        }
    }

    #[test]
    fn the_texture_is_looked_at_only_once_the_wait_is_long() {
        let start = Instant::now();
        let asked = Cell::new(0);
        let ask = || {
            asked.set(asked.get() + 1);
            true
        };
        let mut long = LongWait::new();
        for at in (0..5_000).step_by(200) {
            long.observe(start + ms(at), ask);
        }
        assert_eq!(asked.get(), 0);
        long.observe(start + ms(5_000), ask);
        assert_eq!(asked.get(), 1);
        for at in (5_200..20_200).step_by(200) {
            long.observe(start + ms(at), || true);
        }
        // past twenty seconds every load gives up, whichever it is
        long.observe(start + ms(20_200), ask);
        assert_eq!(asked.get(), 1);
    }

    #[test]
    fn the_lines_say_what_gave_up_and_what_follows() {
        assert_eq!(
            Note::Finer { after: ms(5_000) }.line(),
            "texture loads waited 5.0 s on the full tile pool, so the ones for finer levels give up and the game asks again"
        );
        assert_eq!(
            Note::First { after: ms(20_000) }.line(),
            "texture loads waited 20.0 s on the full tile pool, so first loads give up too and a texture may stay missing"
        );
    }

    #[test]
    fn the_summary_counts_both_kinds() {
        assert_eq!(
            summary(0, 0),
            "no texture load gave up on the full tile pool"
        );
        assert_eq!(
            summary(12, 0),
            "12 texture loads gave up on the full tile pool, none of them a texture's first"
        );
        assert_eq!(
            summary(12, 3),
            "15 texture loads gave up on the full tile pool, 3 of them a texture's first"
        );
    }
}
