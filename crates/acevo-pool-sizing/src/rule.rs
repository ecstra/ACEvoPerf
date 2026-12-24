//! What the game's remainder should have been. The game sizes its texture
//! pool and mesh budget from a remainder, the video memory budget less what
//! is in use beyond those two and less a reserve for the world. At a graphics
//! change the old renderer still counts as in use, and so does the loaded
//! world, which the reserve takes off a second time. The sizing at startup
//! had neither, so its remainder is the yardstick for every later one.

/// The game's own remainders over one session, in MB.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Count {
    /// The remainder before the renderer being built, until its sizing.
    before: Option<i64>,
    /// Whether the first renderer was sized, read or not.
    started: bool,
    /// What that first sizing showed, where it could be read.
    yardstick: Option<Yardstick>,
    /// What the newest renderer took.
    newest: Option<i64>,
    /// The answer to the sizing under way, for each time the game asks.
    answer: Option<i64>,
}

/// What every later sizing is held against, in MB.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Yardstick {
    /// The remainder the pools were sized from at startup.
    startup: i64,
    /// What the smallest renderer so far took.
    smallest: i64,
}

/// The answer to one of the game's asks for the remainder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sizing {
    pub remainder: i64,
    /// What to tell of a graphics change, at its first ask.
    pub change: Option<Change>,
}

/// What a graphics change showed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// The remainder was corrected.
    Corrected(Holds),
    /// Something could not be read, so the game's own remainder stands.
    LeftAlone,
}

/// What is in use at a graphics change beyond the pools, in MB.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Holds {
    /// The new renderer.
    pub renderer: i64,
    /// The loaded world.
    pub world: i64,
    /// What the game sets aside for the world.
    pub reserve: i64,
}

impl Count {
    pub const fn new() -> Count {
        Count {
            before: None,
            started: false,
            yardstick: None,
            newest: None,
            answer: None,
        }
    }

    /// The game is about to build a renderer, with this remainder.
    pub fn renderer_comes(&mut self, remainder: i64) {
        self.before = Some(remainder);
    }

    /// The remainder to size from in place of the game's own. The game asks
    /// for the meshes and then for the textures, and both get one answer.
    pub fn sized(&mut self, own: i64, reserve: Option<i64>) -> Sizing {
        let Some(before) = self.before.take() else {
            return Sizing {
                remainder: self.answer.unwrap_or(own),
                change: None,
            };
        };
        let took = taken(before, own);
        let old = std::mem::replace(&mut self.newest, took);
        self.answer = None;
        if !self.started {
            self.started = true;
            self.yardstick = took.map(|smallest| Yardstick {
                startup: own,
                smallest,
            });
            return Sizing {
                remainder: own,
                change: None,
            };
        }
        let corrected = self.corrected(before, old, reserve);
        self.answer = corrected.map(|(remainder, _)| remainder);
        Sizing {
            remainder: self.answer.unwrap_or(own),
            change: Some(
                corrected.map_or(Change::LeftAlone, |(_, holds)| Change::Corrected(holds)),
            ),
        }
    }

    /// The remainder beside a renderer of this size, by what the startup
    /// showed alone.
    pub(crate) fn left_beside(&self, renderer: i64) -> Option<i64> {
        self.yardstick.map(|yardstick| yardstick.less(renderer))
    }

    /// The same beside the newest renderer, where its size could be read.
    pub(crate) fn left_beside_the_newest(&self) -> Option<i64> {
        self.newest.and_then(|newest| self.left_beside(newest))
    }

    /// The remainder for the newest renderer, and what is in use beside the
    /// pools, from the remainder `before` it was built, when the `old` one
    /// still counted.
    fn corrected(
        &mut self,
        before: i64,
        old: Option<i64>,
        reserve: Option<i64>,
    ) -> Option<(i64, Holds)> {
        let renderer = self.newest?;
        let yardstick = self.yardstick.as_mut()?;
        let world = old.map(|old| yardstick.less(old).saturating_sub(before).max(0));
        yardstick.smallest = yardstick.smallest.min(renderer);
        let (world, reserve) = world.zip(reserve)?;
        let past_reserve = world.saturating_sub(reserve).max(0);
        Some((
            yardstick.less(renderer).saturating_sub(past_reserve),
            Holds {
                renderer,
                world,
                reserve,
            },
        ))
    }
}

impl Yardstick {
    /// The startup remainder less what a renderer takes beyond the smallest.
    fn less(&self, renderer: i64) -> i64 {
        self.startup
            .saturating_sub(renderer.saturating_sub(self.smallest))
    }
}

/// What a renderer took, from the remainders around its building. The game
/// answers -1 where it could not ask for the budget, and stops at 0 where
/// more is in use than fits, which hides how much more.
fn taken(before: i64, own: i64) -> Option<i64> {
    (own > 0 && before > own).then(|| before.saturating_sub(own))
}

/// The log's line for one graphics change.
pub fn change_line(own: i64, given: i64, change: Change) -> String {
    match change {
        Change::Corrected(holds) => format!(
            "graphics change, the game sizes its pools from a remainder of {given} MB in place of {own} MB, with {} MB for the new renderer and {} MB for the loaded world, for which the game sets {} MB aside",
            holds.renderer, holds.world, holds.reserve
        ),
        Change::LeftAlone => format!(
            "graphics change, the game sizes its pools from its own remainder of {own} MB, since not all of its count could be read"
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The game's reserve on 0.10.2.
    const RESERVE: Option<i64> = Some(800);

    /// Session `crash-test-1-20261222` on the 6 GB card, the remainder before
    /// the first renderer and the one the pools were sized from at startup,
    /// then those two at the change to 1280x720 as the game itself counts,
    /// with its old renderer still in use.
    const STARTUP: (i64, i64) = (4012, 3056);
    const CHANGE: (i64, i64) = (2459, 1782);

    /// Builds a renderer and sizes the pools, as the game does each time.
    fn remake(count: &mut Count, (before, own): (i64, i64)) -> Sizing {
        count.renderer_comes(before);
        count.sized(own, RESERVE)
    }

    fn started() -> Count {
        let mut count = Count::new();
        remake(&mut count, STARTUP);
        count
    }

    /// The texture pool the game makes of a remainder, before its cap.
    fn texture_pool(remainder: i64) -> i64 {
        (remainder * 4 / 10).max(512)
    }

    fn corrected(remainder: i64, renderer: i64, world: i64) -> Sizing {
        Sizing {
            remainder,
            change: Some(Change::Corrected(Holds {
                renderer,
                world,
                reserve: 800,
            })),
        }
    }

    const fn left_alone(own: i64) -> Sizing {
        Sizing {
            remainder: own,
            change: Some(Change::LeftAlone),
        }
    }

    #[test]
    fn the_first_sizing_is_the_game_s_own() {
        let first = remake(&mut Count::new(), STARTUP);
        assert_eq!(
            first,
            Sizing {
                remainder: 3056,
                change: None
            }
        );
    }

    #[test]
    fn a_change_answers_the_startup_remainder() {
        assert_eq!(remake(&mut started(), CHANGE), corrected(3056, 677, 597));
        assert_eq!(texture_pool(3056), 1222);
        assert_eq!(texture_pool(CHANGE.1), 712);
    }

    #[test]
    fn the_three_changes_of_the_first_crash_keep_the_pools() {
        let mut count = Count::new();
        remake(&mut count, (4112, 3156));
        for (change, renderer, world) in [
            ((2517, 1573), 944, 639),
            ((2635, 1835), 800, 521),
            ((2528, 1747), 781, 628),
        ] {
            assert_eq!(
                remake(&mut count, change),
                corrected(3156, renderer, world),
                "{change:?}"
            );
        }
    }

    #[test]
    fn both_asks_of_a_sizing_get_one_answer_and_one_line() {
        let mut count = started();
        count.renderer_comes(CHANGE.0);
        let meshes = count.sized(CHANGE.1, RESERVE);
        let textures = count.sized(CHANGE.1 - 40, RESERVE);
        assert_eq!(meshes, corrected(3056, 677, 597));
        assert_eq!(
            textures,
            Sizing {
                remainder: 3056,
                change: None
            }
        );
        // The second ask is not taken for the renderer's size.
        assert_eq!(remake(&mut count, CHANGE), corrected(3056, 677, 597));
    }

    #[test]
    fn at_startup_both_asks_get_the_game_s_own() {
        let mut count = Count::new();
        count.renderer_comes(STARTUP.0);
        count.sized(STARTUP.1, RESERVE);
        assert_eq!(count.sized(3050, RESERVE).remainder, 3050);
        assert_eq!(remake(&mut count, CHANGE), corrected(3056, 677, 597));
    }

    #[test]
    fn at_the_menu_the_reserve_stays_whole() {
        assert_eq!(
            remake(&mut started(), (3056, 2380)),
            corrected(3056, 676, 0)
        );
    }

    #[test]
    fn a_world_past_the_reserve_takes_off_what_is_past_it() {
        assert_eq!(
            remake(&mut started(), (2056, 1380)),
            corrected(2856, 676, 1000)
        );
        assert_eq!(
            remake(&mut started(), (2256, 1580)),
            corrected(3056, 676, 800)
        );
    }

    #[test]
    fn less_in_use_than_at_startup_is_no_world() {
        assert_eq!(
            remake(&mut started(), (3300, 2624)),
            corrected(3056, 676, 0)
        );
    }

    #[test]
    fn a_bigger_picture_shrinks_the_pools_and_a_smaller_one_gives_it_back() {
        let mut count = started();
        // Its first bigger renderer is held against the one at startup.
        assert_eq!(remake(&mut count, (2459, 659)), corrected(2212, 1800, 597));
        // The bigger one still counts here, and is not taken for the world.
        assert_eq!(remake(&mut count, (1615, 938)), corrected(3056, 677, 597));
        // By now the smaller size is known, so all of the difference counts.
        assert_eq!(remake(&mut count, (2459, 659)), corrected(1933, 1800, 597));
        assert_eq!(remake(&mut count, (1336, 659)), corrected(3056, 677, 597));
    }

    #[test]
    fn a_reserve_of_nothing_takes_the_whole_world_off() {
        let mut count = started();
        count.renderer_comes(CHANGE.0);
        assert_eq!(count.sized(CHANGE.1, Some(0)).remainder, 3056 - 597);
    }

    #[test]
    fn a_startup_that_was_not_read_leaves_the_session_to_the_game() {
        for startup in [(-1, 3056), (0, 3056), (4012, -1), (4012, 0), (3056, 3056)] {
            let mut count = Count::new();
            assert_eq!(remake(&mut count, startup).remainder, startup.1);
            for _ in 0..3 {
                assert_eq!(remake(&mut count, CHANGE), left_alone(1782), "{startup:?}");
            }
        }
    }

    #[test]
    fn a_change_that_was_not_read_leaves_itself_and_the_next_to_the_game() {
        for unread in [
            (-1, 1782),
            (0, 1782),
            (2459, -1),
            (2459, 0),
            (2459, 2459),
            (2459, 2500),
        ] {
            let mut count = started();
            assert_eq!(remake(&mut count, unread), left_alone(unread.1));
            assert_eq!(remake(&mut count, CHANGE), left_alone(1782), "{unread:?}");
            assert_eq!(
                remake(&mut count, CHANGE),
                corrected(3056, 677, 597),
                "{unread:?}"
            );
        }
    }

    #[test]
    fn a_reserve_that_was_not_read_leaves_the_game_s_answer() {
        let mut count = started();
        count.renderer_comes(CHANGE.0);
        assert_eq!(count.sized(CHANGE.1, None), left_alone(1782));
        assert_eq!(count.sized(CHANGE.1, None).remainder, 1782);
        assert_eq!(remake(&mut count, CHANGE), corrected(3056, 677, 597));
    }

    #[test]
    fn the_line_says_what_was_given_and_what_is_in_use() {
        let holds = Holds {
            renderer: 677,
            world: 597,
            reserve: 800,
        };
        assert_eq!(
            change_line(1782, 3056, Change::Corrected(holds)),
            "graphics change, the game sizes its pools from a remainder of 3056 MB in place of 1782 MB, with 677 MB for the new renderer and 597 MB for the loaded world, for which the game sets 800 MB aside"
        );
    }

    #[test]
    fn the_line_says_where_the_game_s_own_stands() {
        assert_eq!(
            change_line(1782, 1782, Change::LeftAlone),
            "graphics change, the game sizes its pools from its own remainder of 1782 MB, since not all of its count could be read"
        );
    }
}
