//! When a texture load waiting on the full tile pool is cancelled: only once
//! the game's frames have stopped for good, which the frame counter standing
//! still and the game thread's window reading as hung tell apart from a long
//! load or a window in the background.

use std::time::{Duration, Instant};

use acevo_core::log::Level;

/// How long frames must stand still, and whether the window must read as
/// hung, before a wait is cancelled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rule {
    pub stopped_after: Duration,
    pub needs_hung_window: bool,
}

impl Rule {
    /// Loads stop frames for up to 7.2 s on the reference machine, so ten
    /// seconds and a hung window leave every load alone.
    pub const PLAYER: Rule = Rule {
        stopped_after: Duration::from_secs(10),
        needs_hung_window: true,
    };

    /// The development build's rule for the safety launch, which cancels some
    /// first tiers during normal loads on purpose.
    pub const SAFETY_TEST: Rule = Rule {
        stopped_after: Duration::from_millis(500),
        needs_hung_window: false,
    };
}

/// What to do with one wait, and what to log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    pub cancel: bool,
    pub note: Option<Note>,
}

impl Step {
    /// Leave the wait to the game, with nothing to log.
    pub const WAIT: Step = Step {
        cancel: false,
        note: None,
    };
}

/// A line worth logging.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Note {
    /// The first wait of a stop was cancelled, after frames stood still this long.
    Stopped { after: Duration },
    /// Frames moved again after standing still this long.
    Moved {
        stopped_for: Duration,
        cancelled: u32,
    },
    /// Frames stood still long enough, and no window of the game thread
    /// could say whether it was hung.
    NoWindow,
}

impl Note {
    /// A stop the guard could not act on is worth a warning, and the rest
    /// are the guard doing its work.
    pub fn level(&self) -> Level {
        match self {
            Note::Stopped { .. } | Note::Moved { .. } => Level::Info,
            Note::NoWindow => Level::Warning,
        }
    }

    pub fn line(&self) -> String {
        match self {
            Note::Stopped { after } => format!(
                "the game's frames stopped for {:.1} s with a texture load waiting on the full tile pool, so the load is cancelled",
                after.as_secs_f64()
            ),
            Note::Moved {
                stopped_for,
                cancelled,
            } => format!(
                "the game moved on after {:.1} s, with {cancelled} texture loads cancelled",
                stopped_for.as_secs_f64()
            ),
            Note::NoWindow => "the game's frames stopped with a texture load waiting, and the game thread has no window to ask, so nothing is cancelled".to_owned(),
        }
    }
}

/// The guard's line for the log's summary at the end of a session.
pub fn summary(stops: u64, cancelled: u64, longest_still: Duration) -> String {
    let still = format!(
        "frames stood still at most {:.1} s while a load waited",
        longest_still.as_secs_f64()
    );
    if stops == 0 {
        format!("no stop on the full tile pool needed a cancel, {still}")
    } else {
        format!("{stops} stops on the full tile pool, {cancelled} stuck loads cancelled, {still}")
    }
}

/// What the waits have seen of the frame counter so far.
#[derive(Debug, Default)]
pub struct Watch {
    /// The counter last seen and when it was first seen at that value.
    seen: Option<(u32, Instant)>,
    /// The loads cancelled in the stop under way, where one is.
    cancelled: Option<u32>,
    /// Whether the missing window was logged in this stop.
    no_window_noted: bool,
}

impl Watch {
    pub const fn new() -> Self {
        Watch {
            seen: None,
            cancelled: None,
            no_window_noted: false,
        }
    }

    /// How long the frame counter has stood still by `now`, as the waits saw
    /// it, where any wait has seen it.
    pub fn stopped_for(&self, now: Instant) -> Option<Duration> {
        self.seen
            .map(|(_, since)| now.saturating_duration_since(since))
    }

    /// Decides one wait at `now`, with the frame counter at `counter`.
    /// `hung` answers whether the game thread's window reads as hung, `None`
    /// where it has none, and is asked only once frames stood still long
    /// enough.
    pub fn observe(
        &mut self,
        rule: &Rule,
        now: Instant,
        counter: u32,
        hung: impl FnOnce() -> Option<bool>,
    ) -> Step {
        let since = match self.seen {
            Some((seen, since)) if seen == counter => since,
            previous => {
                self.seen = Some((counter, now));
                self.no_window_noted = false;
                let note = self
                    .cancelled
                    .take()
                    .zip(previous)
                    .map(|(cancelled, (_, since))| Note::Moved {
                        stopped_for: now.saturating_duration_since(since),
                        cancelled,
                    });
                return Step {
                    cancel: false,
                    note,
                };
            }
        };
        if let Some(cancelled) = &mut self.cancelled {
            *cancelled = cancelled.saturating_add(1);
            return Step {
                cancel: true,
                note: None,
            };
        }
        let stopped = now.saturating_duration_since(since);
        if stopped < rule.stopped_after {
            return Step::WAIT;
        }
        if rule.needs_hung_window {
            match hung() {
                Some(true) => {}
                Some(false) => return Step::WAIT,
                None if self.no_window_noted => return Step::WAIT,
                None => {
                    self.no_window_noted = true;
                    return Step {
                        cancel: false,
                        note: Some(Note::NoWindow),
                    };
                }
            }
        }
        self.cancelled = Some(1);
        Step {
            cancel: true,
            note: Some(Note::Stopped { after: stopped }),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::time::{Duration, Instant};

    use super::*;

    const TEN_SECONDS: Duration = Duration::from_secs(10);

    #[expect(
        clippy::unnecessary_wraps,
        reason = "it stands in for the window check, which answers an Option"
    )]
    fn hung() -> Option<bool> {
        Some(true)
    }

    #[expect(
        clippy::unnecessary_wraps,
        reason = "it stands in for the window check, which answers an Option"
    )]
    fn answering() -> Option<bool> {
        Some(false)
    }

    fn no_window() -> Option<bool> {
        None
    }

    #[test]
    fn the_player_rule_waits_ten_seconds_for_a_hung_window() {
        assert_eq!(
            Rule::PLAYER,
            Rule {
                stopped_after: TEN_SECONDS,
                needs_hung_window: true,
            }
        );
    }

    #[test]
    fn the_safety_rule_cancels_after_half_a_second_without_the_window() {
        assert_eq!(
            Rule::SAFETY_TEST,
            Rule {
                stopped_after: Duration::from_millis(500),
                needs_hung_window: false,
            }
        );
    }

    #[test]
    fn the_first_wait_seen_is_left_to_the_game() {
        let mut watch = Watch::new();
        let step = watch.observe(&Rule::PLAYER, Instant::now(), 7, hung);
        assert_eq!(step, Step::WAIT);
    }

    #[test]
    fn waits_while_frames_move_are_left_to_the_game() {
        let start = Instant::now();
        let mut watch = Watch::new();
        for second in 0..30 {
            let now = start + Duration::from_secs(second);
            let counter = u32::try_from(second).unwrap();
            assert_eq!(watch.observe(&Rule::PLAYER, now, counter, hung), Step::WAIT);
        }
    }

    #[test]
    fn a_stop_shorter_than_ten_seconds_is_left_to_the_game_without_asking_the_window() {
        let start = Instant::now();
        let asked = Cell::new(0);
        let mut watch = Watch::new();
        watch.observe(&Rule::PLAYER, start, 7, hung);
        let step = watch.observe(
            &Rule::PLAYER,
            start + Duration::from_millis(9_999),
            7,
            || {
                asked.set(asked.get() + 1);
                Some(true)
            },
        );
        assert_eq!(step, Step::WAIT);
        assert_eq!(asked.get(), 0);
    }

    #[test]
    fn ten_seconds_stopped_with_a_hung_window_cancels_and_notes_the_stop() {
        let start = Instant::now();
        let mut watch = Watch::new();
        watch.observe(&Rule::PLAYER, start, 7, hung);
        let step = watch.observe(&Rule::PLAYER, start + TEN_SECONDS, 7, hung);
        assert_eq!(
            step,
            Step {
                cancel: true,
                note: Some(Note::Stopped { after: TEN_SECONDS }),
            }
        );
    }

    #[test]
    fn a_window_that_still_answers_keeps_the_wait() {
        let start = Instant::now();
        let mut watch = Watch::new();
        watch.observe(&Rule::PLAYER, start, 7, answering);
        let step = watch.observe(&Rule::PLAYER, start + Duration::from_secs(60), 7, answering);
        assert_eq!(step, Step::WAIT);
    }

    #[test]
    fn no_window_found_keeps_the_wait_and_says_so_once() {
        let start = Instant::now();
        let mut watch = Watch::new();
        watch.observe(&Rule::PLAYER, start, 7, no_window);
        let first = watch.observe(&Rule::PLAYER, start + TEN_SECONDS, 7, no_window);
        let second = watch.observe(&Rule::PLAYER, start + TEN_SECONDS * 2, 7, no_window);
        assert_eq!(
            first,
            Step {
                cancel: false,
                note: Some(Note::NoWindow),
            }
        );
        assert_eq!(second, Step::WAIT);
    }

    #[test]
    fn every_later_wait_in_the_same_stop_cancels_at_once() {
        let start = Instant::now();
        let asked = Cell::new(0);
        let mut watch = Watch::new();
        watch.observe(&Rule::PLAYER, start, 7, hung);
        watch.observe(&Rule::PLAYER, start + TEN_SECONDS, 7, hung);
        let step = watch.observe(&Rule::PLAYER, start + TEN_SECONDS, 7, || {
            asked.set(asked.get() + 1);
            Some(false)
        });
        assert_eq!(
            step,
            Step {
                cancel: true,
                note: None,
            }
        );
        assert_eq!(asked.get(), 0);
    }

    #[test]
    fn moving_frames_end_the_stop_with_its_length_and_count() {
        let start = Instant::now();
        let mut watch = Watch::new();
        watch.observe(&Rule::PLAYER, start, 7, hung);
        watch.observe(&Rule::PLAYER, start + TEN_SECONDS, 7, hung);
        watch.observe(&Rule::PLAYER, start + TEN_SECONDS, 7, hung);
        watch.observe(&Rule::PLAYER, start + TEN_SECONDS, 7, hung);
        let step = watch.observe(&Rule::PLAYER, start + Duration::from_secs(12), 8, hung);
        assert_eq!(
            step,
            Step {
                cancel: false,
                note: Some(Note::Moved {
                    stopped_for: Duration::from_secs(12),
                    cancelled: 3,
                }),
            }
        );
    }

    #[test]
    fn after_a_stop_ends_the_next_wait_is_left_to_the_game() {
        let start = Instant::now();
        let mut watch = Watch::new();
        watch.observe(&Rule::PLAYER, start, 7, hung);
        watch.observe(&Rule::PLAYER, start + TEN_SECONDS, 7, hung);
        watch.observe(&Rule::PLAYER, start + Duration::from_secs(11), 8, hung);
        let step = watch.observe(&Rule::PLAYER, start + Duration::from_secs(12), 8, hung);
        assert_eq!(step, Step::WAIT);
    }

    #[test]
    fn the_stop_is_timed_from_the_counter_s_first_sighting() {
        let start = Instant::now();
        let mut watch = Watch::new();
        watch.observe(&Rule::PLAYER, start, 7, hung);
        watch.observe(&Rule::PLAYER, start + Duration::from_secs(4), 7, hung);
        let step = watch.observe(&Rule::PLAYER, start + Duration::from_secs(10), 7, hung);
        assert!(step.cancel);
    }

    #[test]
    fn the_safety_rule_cancels_after_half_a_second_and_never_asks_the_window() {
        let start = Instant::now();
        let asked = Cell::new(0);
        let mut watch = Watch::new();
        watch.observe(&Rule::SAFETY_TEST, start, 7, hung);
        let step = watch.observe(
            &Rule::SAFETY_TEST,
            start + Duration::from_millis(500),
            7,
            || {
                asked.set(asked.get() + 1);
                None
            },
        );
        assert!(step.cancel);
        assert_eq!(asked.get(), 0);
    }

    #[test]
    fn nothing_has_stood_still_before_the_first_wait() {
        assert_eq!(Watch::new().stopped_for(Instant::now()), None);
    }

    #[test]
    fn the_stop_so_far_runs_from_the_counter_s_first_sighting() {
        let start = Instant::now();
        let mut watch = Watch::new();
        watch.observe(&Rule::PLAYER, start, 7, hung);
        watch.observe(&Rule::PLAYER, start + Duration::from_secs(2), 7, hung);
        assert_eq!(
            watch.stopped_for(start + Duration::from_millis(3_700)),
            Some(Duration::from_millis(3_700))
        );
        watch.observe(&Rule::PLAYER, start + Duration::from_secs(4), 8, hung);
        assert_eq!(
            watch.stopped_for(start + Duration::from_secs(5)),
            Some(Duration::from_secs(1))
        );
    }

    #[test]
    fn a_stop_reads_as_the_time_frames_stood_still() {
        let note = Note::Stopped {
            after: Duration::from_millis(10_240),
        };
        assert_eq!(
            note.line(),
            "the game's frames stopped for 10.2 s with a texture load waiting on the full tile pool, so the load is cancelled"
        );
    }

    #[test]
    fn a_moved_stop_reads_as_its_length_and_count() {
        let note = Note::Moved {
            stopped_for: Duration::from_millis(12_500),
            cancelled: 3,
        };
        assert_eq!(
            note.line(),
            "the game moved on after 12.5 s, with 3 texture loads cancelled"
        );
    }

    #[test]
    fn the_summary_counts_the_stops_and_the_loads_cancelled() {
        assert_eq!(
            summary(2, 5, Duration::from_millis(10_840)),
            "2 stops on the full tile pool, 5 stuck loads cancelled, frames stood still at most 10.8 s while a load waited"
        );
    }

    #[test]
    fn a_session_with_no_stop_says_nothing_was_cancelled() {
        assert_eq!(
            summary(0, 0, Duration::from_millis(1_250)),
            "no stop on the full tile pool needed a cancel, frames stood still at most 1.2 s while a load waited"
        );
    }

    #[test]
    fn a_stop_with_no_window_to_ask_is_a_warning_and_the_rest_are_info() {
        let stopped = Note::Stopped {
            after: Duration::from_secs(10),
        };
        let moved = Note::Moved {
            stopped_for: Duration::from_secs(12),
            cancelled: 1,
        };
        assert_eq!(stopped.level(), Level::Info);
        assert_eq!(moved.level(), Level::Info);
        assert_eq!(Note::NoWindow.level(), Level::Warning);
    }

    #[test]
    fn a_missing_window_reads_as_why_nothing_was_cancelled() {
        assert_eq!(
            Note::NoWindow.line(),
            "the game's frames stopped with a texture load waiting, and the game thread has no window to ask, so nothing is cancelled"
        );
    }
}
