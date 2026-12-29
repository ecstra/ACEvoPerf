//! How many threads draw.

/// Below this many logical processors the game's own number stays, since its
/// own thread, the physics and the loading need the room.
const LEAST_PROCESSORS: usize = 8;

/// The most threads that draw, which is the most the game itself gives, on
/// a processor with 32 threads.
const MOST_THREADS: usize = 12;

/// How many threads are to draw on so many logical processors, or none where
/// the game's own number stays.
#[must_use]
pub fn threads(processors: usize) -> Option<usize> {
    (processors >= LEAST_PROCESSORS).then(|| (processors / 2 + 2).min(MOST_THREADS))
}

/// The group as it was seen from frame to frame.
#[derive(Clone, Copy, Debug)]
pub struct Share {
    ours: usize,
    /// The number the game gave last while it was not loading.
    games: Option<usize>,
    /// How often threads were started anew.
    pub changes: u64,
}

impl Share {
    #[must_use]
    pub const fn new(ours: usize) -> Share {
        Share {
            ours,
            games: None,
            changes: 0,
        }
    }

    /// The number of threads the game gave, once it was seen.
    #[must_use]
    pub fn games(&self) -> Option<usize> {
        self.games
    }

    /// The number the group has while the mod's is in place.
    #[must_use]
    pub fn ours(&self) -> usize {
        self.ours.max(self.games.unwrap_or(0))
    }

    /// Looks at the group as a frame starts, and answers how many threads to
    /// start, or none where it stays as it is. While the game loads it lends
    /// its drawing threads out and leaves one, which stays. `rests` asks for
    /// the game's own number.
    pub fn frame(&mut self, now: usize, rests: bool) -> Option<usize> {
        if now > 1 && now != self.ours() {
            self.games = Some(now);
        }
        let wanted = match self.games {
            Some(games) if rests => games,
            _ => self.ours(),
        };
        let threads = (now > 1 && wanted != now).then_some(wanted);
        self.changes += u64::from(threads.is_some());
        threads
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_processor_gets_its_number() {
        for (processors, own) in [
            (2, None),
            (4, None),
            (6, None),
            (7, None),
            (8, Some(6)),
            (12, Some(8)),
            (16, Some(10)),
            (20, Some(12)),
            (24, Some(12)),
            (64, Some(12)),
        ] {
            assert_eq!(threads(processors), own, "{processors}");
        }
    }

    #[test]
    fn the_group_grows_once_and_comes_back_after_each_loading() {
        let mut share = Share::new(10);
        assert_eq!(share.games(), None);
        assert_eq!(share.frame(5, false), Some(10));
        assert_eq!(share.games(), Some(5));
        assert_eq!(share.frame(10, false), None);
        // the game lends the threads to its loading and takes them back
        assert_eq!(share.frame(1, false), None);
        assert_eq!(share.frame(1, false), None);
        assert_eq!(share.frame(5, false), Some(10));
        assert_eq!(share.changes, 2);
    }

    #[test]
    fn the_one_thread_left_while_loading_is_not_the_game_s_number() {
        let mut share = Share::new(10);
        share.frame(1, false);
        assert_eq!(share.games(), None);
        share.frame(5, false);
        share.frame(1, false);
        assert_eq!(share.games(), Some(5));
    }

    #[test]
    fn a_rest_gives_the_game_its_own_number_back() {
        let mut share = Share::new(10);
        // nothing to go back to before the game's own number was seen
        assert_eq!(share.frame(10, true), None);
        share.frame(5, false);
        assert_eq!(share.frame(10, true), Some(5));
        assert_eq!(share.frame(5, true), None);
        assert_eq!(share.frame(1, true), None);
        assert_eq!(share.frame(5, false), Some(10));
    }

    #[test]
    fn a_game_with_more_threads_keeps_them() {
        let mut share = Share::new(6);
        assert_eq!(share.frame(8, false), None);
        assert_eq!(share.ours(), 8);
        assert_eq!(share.frame(8, false), None);
        assert_eq!(share.frame(8, true), None);
        assert_eq!(share.changes, 0);
    }
}
