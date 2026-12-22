//! When a square of the ground may load a finer level, and how many tiles
//! the game's texture streamer keeps free for the squares that wait.

use std::time::{Duration, Instant};

/// The tiles the streamer keeps free by itself, 64 MB.
pub const MARGIN: u32 = 1024;

/// The tiles that stay free beside a square's level, for the small loads
/// that come in all the time while driving.
pub const SPARE: u32 = 256;

/// A square asks on every frame it is held back, so one that has not asked
/// for this many frames has loaded or is gone.
const RECENT: u32 = 3;

/// How long tiles are kept free for a square. The streamer makes room within
/// about three seconds where it can, so past this it cannot, and a line in
/// the log says so.
const LONG: Duration = Duration::from_secs(10);

/// A square of the ground that wants a finer level.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ask {
    /// What tells one square's texture from another's.
    pub square: usize,
    /// Whether nothing of the texture is loaded yet.
    pub first: bool,
    /// The tiles the finer level takes, and the ones the pool has free.
    pub needs: u32,
    pub free: u32,
    pub frame: u32,
}

/// What the game does with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Answer {
    pub may_load: bool,
    /// How long it has waited, once, where that is long.
    pub waits_long: Option<Duration>,
}

#[derive(Debug)]
struct Held {
    square: usize,
    /// The tiles kept free for it.
    keeps: u32,
    since: Instant,
    frame: u32,
}

impl Held {
    fn is_recent(&self, frame: u32) -> bool {
        frame.wrapping_sub(self.frame) <= RECENT
    }
}

/// The squares held back, and the session's totals.
#[derive(Debug, Default)]
pub struct Room {
    held: Vec<Held>,
    holds: u32,
    longest: Duration,
    long_wait_told: bool,
}

impl Room {
    pub const fn new() -> Room {
        Room {
            held: Vec::new(),
            holds: 0,
            longest: Duration::ZERO,
            long_wait_told: false,
        }
    }

    /// Decides one ask at `now`.
    pub fn ask(&mut self, now: Instant, ask: &Ask) -> Answer {
        self.held.retain(|held| held.is_recent(ask.frame));
        let held = self.held.iter_mut().find(|held| held.square == ask.square);
        let waited = held.as_ref().map_or(Duration::ZERO, |held| {
            now.saturating_duration_since(held.since)
        });
        self.longest = self.longest.max(waited);
        if ask.first || ask.free >= ask.needs.saturating_add(SPARE) {
            self.held.retain(|held| held.square != ask.square);
            return Answer {
                may_load: true,
                waits_long: None,
            };
        }
        // where the room never comes the other textures get their share back
        let keeps = if waited < LONG { ask.needs } else { 0 };
        if let Some(held) = held {
            held.keeps = keeps;
            held.frame = ask.frame;
        } else {
            self.holds = self.holds.saturating_add(1);
            self.held.push(Held {
                square: ask.square,
                keeps,
                since: now,
                frame: ask.frame,
            });
        }
        let tell = waited >= LONG && !self.long_wait_told;
        self.long_wait_told |= tell;
        Answer {
            may_load: false,
            waits_long: tell.then_some(waited),
        }
    }

    /// The tiles the streamer keeps free in a pass during this frame.
    pub fn margin(&self, frame: u32) -> u32 {
        self.held
            .iter()
            .filter(|held| held.is_recent(frame))
            .fold(MARGIN, |margin, held| margin.saturating_add(held.keeps))
    }

    /// The line for the log's summary at the end of a session.
    pub fn summary(&self) -> String {
        if self.holds == 0 {
            return "the ground never had to wait for room".to_owned();
        }
        format!(
            "the ground waited for room {} times, {:.1} s at the longest",
            self.holds,
            self.longest.as_secs_f64()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOADS: Answer = Answer {
        may_load: true,
        waits_long: None,
    };
    const WAITS: Answer = Answer {
        may_load: false,
        waits_long: None,
    };

    /// A square's finest level of heights.
    const FINEST: u32 = 1156;

    fn ask(square: usize, free: u32, frame: u32) -> Ask {
        Ask {
            square,
            first: false,
            needs: FINEST,
            free,
            frame,
        }
    }

    #[test]
    fn a_level_loads_at_once_where_it_fits_with_some_to_spare() {
        let mut room = Room::new();
        for (free, expected) in [
            (20_000, LOADS),
            (FINEST + SPARE, LOADS),
            (FINEST + SPARE - 1, WAITS),
            (1_024, WAITS),
            (0, WAITS),
        ] {
            assert_eq!(room.ask(Instant::now(), &ask(1, free, 7)), expected);
        }
    }

    #[test]
    fn a_texture_s_first_load_never_waits() {
        let mut room = Room::new();
        let first = Ask {
            first: true,
            needs: 14,
            ..ask(1, 0, 7)
        };
        assert_eq!(room.ask(Instant::now(), &first), LOADS);
        assert_eq!(room.margin(7), MARGIN);
    }

    #[test]
    fn the_streamer_keeps_the_tiles_of_every_square_that_waits() {
        let mut room = Room::new();
        assert_eq!(room.margin(7), MARGIN);
        room.ask(Instant::now(), &ask(1, 1_000, 7));
        assert_eq!(room.margin(7), MARGIN + FINEST);
        room.ask(Instant::now(), &ask(2, 1_000, 7));
        assert_eq!(room.margin(7), MARGIN + 2 * FINEST);
        // the next frame asks for the same again, not for more
        room.ask(Instant::now(), &ask(1, 1_100, 8));
        room.ask(Instant::now(), &ask(2, 1_100, 8));
        assert_eq!(room.margin(8), MARGIN + 2 * FINEST);
    }

    #[test]
    fn a_square_that_asks_for_a_finer_level_still_counts_with_its_new_need() {
        let mut room = Room::new();
        let coarser = Ask {
            needs: 900,
            ..ask(1, 1_000, 7)
        };
        room.ask(Instant::now(), &coarser);
        room.ask(Instant::now(), &ask(1, 1_000, 8));
        assert_eq!(room.margin(8), MARGIN + FINEST);
    }

    #[test]
    fn one_square_starts_as_soon_as_its_own_level_fits() {
        let mut room = Room::new();
        room.ask(Instant::now(), &ask(1, 1_000, 7));
        room.ask(Instant::now(), &ask(2, 1_000, 7));
        assert_eq!(room.ask(Instant::now(), &ask(1, 1_500, 8)), LOADS);
        assert_eq!(room.ask(Instant::now(), &ask(2, 344, 8)), WAITS);
        assert_eq!(room.margin(8), MARGIN + FINEST);
    }

    #[test]
    fn the_margin_is_the_game_s_own_again_once_a_square_stops_asking() {
        let mut room = Room::new();
        room.ask(Instant::now(), &ask(1, 1_000, 7));
        assert_eq!(room.margin(7 + RECENT), MARGIN + FINEST);
        assert_eq!(room.margin(7 + RECENT + 1), MARGIN);
        // another square that asks later does not bring the first one back
        room.ask(Instant::now(), &ask(2, 1_000, 60));
        assert_eq!(room.margin(60), MARGIN + FINEST);
    }

    #[test]
    fn the_frame_counter_may_wrap_around() {
        let mut room = Room::new();
        room.ask(Instant::now(), &ask(1, 1_000, u32::MAX));
        assert_eq!(room.margin(1), MARGIN + FINEST);
    }

    #[test]
    fn a_need_past_every_number_stays_a_number() {
        let mut room = Room::new();
        let huge = Ask {
            needs: u32::MAX,
            ..ask(1, u32::MAX, 7)
        };
        assert_eq!(room.ask(Instant::now(), &huge), LOADS);
        room.ask(Instant::now(), &Ask { free: 5, ..huge });
        assert_eq!(room.margin(7), u32::MAX);
    }

    #[test]
    fn room_that_never_comes_is_told_once_and_the_square_keeps_waiting() {
        let start = Instant::now();
        let mut room = Room::new();
        for (seconds, frame, long) in [
            (0, 1, None),
            (9, 2, None),
            (10, 3, Some(Duration::from_secs(10))),
            (11, 4, None),
            (60, 5, None),
        ] {
            let answer = room.ask(start + Duration::from_secs(seconds), &ask(1, 500, frame));
            assert_eq!(
                answer,
                Answer {
                    may_load: false,
                    waits_long: long,
                },
                "after {seconds} s"
            );
        }
    }

    #[test]
    fn textures_get_their_share_back_where_room_never_comes() {
        let start = Instant::now();
        let mut room = Room::new();
        room.ask(start, &ask(1, 500, 1));
        room.ask(start + Duration::from_millis(9_999), &ask(1, 500, 2));
        assert_eq!(room.margin(2), MARGIN + FINEST);
        room.ask(start + LONG, &ask(1, 500, 3));
        assert_eq!(room.margin(3), MARGIN);
        // another square still gets its own time
        room.ask(start + LONG, &ask(2, 500, 3));
        assert_eq!(room.margin(3), MARGIN + FINEST);
        // and the first loads all the same once its level fits
        let fits = ask(1, 2_000, 4);
        assert_eq!(room.ask(start + LONG, &fits), LOADS);
    }

    #[test]
    fn the_summary_counts_the_waits_and_gives_the_longest() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut room = Room::new();
        assert_eq!(room.summary(), "the ground never had to wait for room");
        room.ask(at(0), &ask(1, 1_000, 1));
        room.ask(at(2_400), &ask(1, 1_100, 2));
        room.ask(at(2_410), &ask(1, 1_500, 3));
        assert_eq!(
            room.summary(),
            "the ground waited for room 1 times, 2.4 s at the longest"
        );
        // the same square again later is a wait of its own
        room.ask(at(60_000), &ask(1, 1_000, 900));
        room.ask(at(60_500), &ask(1, 1_000, 901));
        assert_eq!(
            room.summary(),
            "the ground waited for room 2 times, 2.4 s at the longest"
        );
    }
}
