//! How many threads draw and how finely a pass is cut.

/// Below this many logical processors the game's own number stays, since its
/// own thread, the physics and the loading need the room.
const LEAST_PROCESSORS: usize = 8;

/// The most threads that draw. A frame has no work for more.
const MOST_THREADS: usize = 12;

/// The most pieces of a pass, as the game has it, as the mod does, and where
/// a frame ran out of lists for them.
pub const GAME_CUT: u8 = 4;
const CUT: u8 = 8;
const SMALLER_CUT: u8 = 6;

/// The lists for pieces the game makes for a frame.
const LISTS: usize = 48;

/// How many threads are to draw on so many logical processors, or none where
/// the game's own number stays.
#[must_use]
pub fn threads(processors: usize) -> Option<usize> {
    (processors >= LEAST_PROCESSORS).then(|| (processors / 2 + 2).min(MOST_THREADS))
}

/// What is to happen as a frame starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Order {
    /// The number of threads to start, or none where it stays.
    pub threads: Option<usize>,
    /// The most pieces of a pass.
    pub cut: u8,
}

/// The group as it was seen from frame to frame.
#[derive(Clone, Copy, Debug)]
pub struct Share {
    ours: usize,
    /// The number the game gave last while it was not loading.
    games: Option<usize>,
    /// How often threads were started anew and the most pieces of a frame.
    pub changes: u64,
    pub most_pieces: usize,
}

impl Share {
    #[must_use]
    pub const fn new(ours: usize) -> Share {
        Share {
            ours,
            games: None,
            changes: 0,
            most_pieces: 0,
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

    /// Looks at the group as a frame starts. While the game loads it lends
    /// its drawing threads out and leaves one, which stays as it is. `rests`
    /// asks for the game's own way.
    pub fn frame(&mut self, now: usize, pieces: usize, rests: bool) -> Order {
        self.most_pieces = self.most_pieces.max(pieces);
        if now > 1 && now != self.ours() {
            self.games = Some(now);
        }
        let wanted = match self.games {
            Some(games) if rests => games,
            _ => self.ours(),
        };
        let threads = (now > 1 && wanted != now).then_some(wanted);
        self.changes += u64::from(threads.is_some());
        let cut = if rests {
            GAME_CUT
        } else if self.most_pieces > LISTS {
            SMALLER_CUT
        } else {
            CUT
        };
        Order { threads, cut }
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

    fn order(threads: Option<usize>, cut: u8) -> Order {
        Order { threads, cut }
    }

    #[test]
    fn the_group_grows_once_and_comes_back_after_each_loading() {
        let mut share = Share::new(10);
        assert_eq!(share.games(), None);
        assert_eq!(share.frame(5, 20, false), order(Some(10), 8));
        assert_eq!(share.games(), Some(5));
        assert_eq!(share.frame(10, 30, false), order(None, 8));
        // the game lends the threads to its loading and takes them back
        assert_eq!(share.frame(1, 30, false), order(None, 8));
        assert_eq!(share.frame(1, 0, false), order(None, 8));
        assert_eq!(share.frame(5, 0, false), order(Some(10), 8));
        assert_eq!(share.changes, 2);
        assert_eq!(share.most_pieces, 30);
    }

    #[test]
    fn the_one_thread_left_while_loading_is_not_the_game_s_number() {
        let mut share = Share::new(10);
        share.frame(1, 0, false);
        assert_eq!(share.games(), None);
        share.frame(5, 0, false);
        share.frame(1, 0, false);
        assert_eq!(share.games(), Some(5));
    }

    #[test]
    fn a_rest_gives_the_game_its_own_way_back() {
        let mut share = Share::new(10);
        // nothing to go back to before the game's own number was seen
        assert_eq!(share.frame(10, 0, true), order(None, 4));
        share.frame(5, 20, false);
        assert_eq!(share.frame(10, 20, true), order(Some(5), 4));
        assert_eq!(share.frame(5, 20, true), order(None, 4));
        assert_eq!(share.frame(1, 20, true), order(None, 4));
        assert_eq!(share.frame(5, 20, false), order(Some(10), 8));
    }

    #[test]
    fn a_game_with_more_threads_keeps_them() {
        let mut share = Share::new(6);
        assert_eq!(share.frame(8, 0, false), order(None, 8));
        assert_eq!(share.ours(), 8);
        assert_eq!(share.frame(8, 0, false), order(None, 8));
        assert_eq!(share.frame(8, 0, true), order(None, 4));
        assert_eq!(share.changes, 0);
    }

    #[test]
    fn a_frame_that_ran_out_of_lists_is_cut_less_from_then_on() {
        let mut share = Share::new(10);
        assert_eq!(share.frame(10, 48, false).cut, 8);
        assert_eq!(share.frame(10, 49, false).cut, 6);
        assert_eq!(share.frame(10, 20, false).cut, 6);
        assert_eq!(share.frame(10, 20, true).cut, 4);
    }
}
