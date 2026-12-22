//! What the game's remainder should have been. The game sizes its texture
//! pool and mesh budget from a remainder, the video memory budget less what
//! is in use beyond those two and less a reserve for the world. After a
//! graphics change the world is already loaded and in use, so the reserve
//! takes it off a second time.

/// The remainders the game worked out at the two moments that show what the
/// loaded world holds, in MB. Both leave the renderer out, so the difference
/// between them is the world and nothing else.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct World {
    /// Whether the first renderer has come, read or not.
    started: bool,
    before_first_renderer: Option<i64>,
    after_old_renderer: Option<i64>,
}

impl World {
    pub const fn new() -> World {
        World {
            started: false,
            before_first_renderer: None,
            after_old_renderer: None,
        }
    }

    /// The remainder at startup, before the first renderer is built. Only
    /// the first reading is of an empty game, so a later one is not taken.
    pub fn first_renderer_comes(&mut self, remainder: i64) {
        if !self.started {
            self.started = true;
            self.before_first_renderer = readable(remainder);
        }
    }

    /// The remainder once the old renderer's memory is free and before the
    /// new one is built.
    pub fn old_renderer_gone(&mut self, remainder: i64) {
        self.after_old_renderer = readable(remainder);
    }

    /// What the world holds, once both moments were read.
    pub fn held(&self) -> Option<i64> {
        let empty = self.before_first_renderer?;
        let loaded = self.after_old_renderer?;
        Some(empty.saturating_sub(loaded).max(0))
    }

    /// The remainder with the reserve lowered by what the world holds.
    pub fn corrected(&self, remainder: i64, reserve: i64) -> i64 {
        match (readable(remainder), self.held()) {
            (Some(remainder), Some(held)) => remainder.saturating_add(held.min(reserve.max(0))),
            _ => remainder,
        }
    }
}

/// A remainder that says something. The game answers -1 where it could not
/// ask for the budget, and stops at 0 where more is in use than fits, which
/// hides how much more.
fn readable(remainder: i64) -> Option<i64> {
    (remainder > 0).then_some(remainder)
}

/// What emptying the queue gave back, from the remainders around it.
pub fn freed(before: i64, after: i64) -> Option<i64> {
    Some(readable(after)?.saturating_sub(readable(before)?).max(0))
}

/// The log's line for the sizing after a graphics change, where the mod
/// changed what the game sizes from.
pub fn sizing_line(own: i64, corrected: i64) -> Option<String> {
    (own != corrected).then(|| {
        format!("the game sizes its pools from a remainder of {corrected} MB in place of {own} MB")
    })
}

/// The log's line for one graphics change.
pub fn change_line(freed: Option<i64>, held: Option<i64>, reserve: Option<i64>) -> String {
    let freed = match freed {
        Some(freed) => format!("freed {freed} MB of the old renderer"),
        None => "freed the old renderer's memory".to_owned(),
    };
    let world = match (held, reserve) {
        (Some(held), Some(reserve)) => format!(
            "the world already holds {held} MB of the {reserve} MB the game sets aside for it"
        ),
        _ => "what the world holds could not be read, so the game's own reserve stands".to_owned(),
    };
    format!("graphics change, {freed} before the game sizes its pools, and {world}")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The game's reserve on 0.10.2.
    const RESERVE: i64 = 800;

    /// The drive of 2026-12-17 on the 6 GB card with a budget of 5,226 MB.
    /// Beyond the pools 707 MB were in use before the first renderer, 1,473
    /// in free roam without one, and 2,395 with one.
    const BEFORE_FIRST: i64 = 5226 - 800 - 707;
    const AFTER_OLD: i64 = 5226 - 800 - 1473;
    const SETTLED: i64 = 5226 - 800 - 2395;

    fn free_roam() -> World {
        let mut world = World::new();
        world.first_renderer_comes(BEFORE_FIRST);
        world.old_renderer_gone(AFTER_OLD);
        world
    }

    /// The texture pool the game makes of a remainder, before its cap.
    fn texture_pool(remainder: i64) -> i64 {
        (remainder * 4 / 10).max(512)
    }

    #[test]
    fn the_drive_s_pool_stays_within_the_100_mb_the_game_leaves_alone() {
        let remainder = free_roam().corrected(SETTLED, RESERVE);
        assert_eq!(free_roam().held(), Some(766));
        assert_eq!(remainder, 2797);
        assert!((1136 - texture_pool(remainder)).abs() < 100);
        assert_eq!(texture_pool(SETTLED), 812);
    }

    #[test]
    fn a_bigger_picture_takes_its_own_memory_off_and_gives_it_back() {
        let world = free_roam();
        assert_eq!(world.corrected(SETTLED - 900, RESERVE), 2797 - 900);
        assert_eq!(world.corrected(SETTLED, RESERVE), 2797);
    }

    #[test]
    fn at_the_menu_the_reserve_stays_whole() {
        let mut world = World::new();
        world.first_renderer_comes(BEFORE_FIRST);
        world.old_renderer_gone(BEFORE_FIRST);
        assert_eq!(world.corrected(2840, RESERVE), 2840);
    }

    #[test]
    fn a_world_past_the_reserve_gives_back_the_reserve_and_no_more() {
        let mut world = World::new();
        world.first_renderer_comes(3000);
        world.old_renderer_gone(1500);
        assert_eq!(world.held(), Some(1500));
        assert_eq!(world.corrected(1000, RESERVE), 1800);
    }

    #[test]
    fn less_in_use_than_at_startup_is_no_world() {
        let mut world = World::new();
        world.first_renderer_comes(3000);
        world.old_renderer_gone(3100);
        assert_eq!(world.held(), Some(0));
        assert_eq!(world.corrected(2840, RESERVE), 2840);
    }

    #[test]
    fn the_first_sizing_is_the_game_s_own() {
        let mut world = World::new();
        assert_eq!(world.corrected(2840, RESERVE), 2840);
        world.first_renderer_comes(BEFORE_FIRST);
        assert_eq!(world.held(), None);
        assert_eq!(world.corrected(2840, RESERVE), 2840);
    }

    #[test]
    fn a_startup_that_was_not_read_leaves_the_game_s_answer() {
        let mut world = World::new();
        world.old_renderer_gone(AFTER_OLD);
        assert_eq!(world.held(), None);
        assert_eq!(world.corrected(SETTLED, RESERVE), SETTLED);
    }

    #[test]
    fn a_reading_the_game_failed_or_cut_off_at_zero_counts_as_none() {
        for unread in [-1, 0] {
            let mut world = free_roam();
            world.old_renderer_gone(unread);
            assert_eq!(world.held(), None, "{unread} after the old renderer");
            let mut world = World::new();
            world.first_renderer_comes(unread);
            world.old_renderer_gone(AFTER_OLD);
            assert_eq!(world.held(), None, "{unread} before the first");
        }
    }

    #[test]
    fn a_remainder_the_game_failed_or_cut_off_at_zero_is_left_alone() {
        assert_eq!(free_roam().corrected(-1, RESERVE), -1);
        assert_eq!(free_roam().corrected(0, RESERVE), 0);
        assert_eq!(free_roam().corrected(1, RESERVE), 767);
    }

    #[test]
    fn a_reserve_of_nothing_gives_nothing_back() {
        assert_eq!(free_roam().corrected(SETTLED, 0), SETTLED);
        assert_eq!(free_roam().corrected(SETTLED, -5), SETTLED);
    }

    #[test]
    fn each_change_reads_the_world_again() {
        let mut world = free_roam();
        world.old_renderer_gone(BEFORE_FIRST - 100);
        assert_eq!(world.held(), Some(100));
        assert_eq!(world.corrected(2000, RESERVE), 2100);
    }

    #[test]
    fn only_the_first_renderer_shows_an_empty_game() {
        let mut world = free_roam();
        world.first_renderer_comes(AFTER_OLD);
        assert_eq!(world.held(), Some(766));
        let mut world = World::new();
        world.first_renderer_comes(-1);
        world.first_renderer_comes(BEFORE_FIRST);
        world.old_renderer_gone(AFTER_OLD);
        assert_eq!(world.held(), None);
    }

    #[test]
    fn the_queue_gave_back_what_the_remainder_grew_by() {
        assert_eq!(freed(2031, 2953), Some(922));
        assert_eq!(freed(2953, 2953), Some(0));
        assert_eq!(freed(2953, 2031), Some(0));
        for (before, after) in [(-1, 2953), (2031, -1), (0, 2953), (2031, 0)] {
            assert_eq!(freed(before, after), None, "{before} to {after}");
        }
    }

    #[test]
    fn the_sizing_is_told_only_where_the_mod_changed_it() {
        assert_eq!(
            sizing_line(2031, 2797).as_deref(),
            Some("the game sizes its pools from a remainder of 2797 MB in place of 2031 MB")
        );
        assert_eq!(sizing_line(2840, 2840), None);
    }

    #[test]
    fn the_line_says_what_was_freed_and_what_the_world_holds() {
        assert_eq!(
            change_line(Some(612), Some(766), Some(800)),
            "graphics change, freed 612 MB of the old renderer before the game sizes its pools, and the world already holds 766 MB of the 800 MB the game sets aside for it"
        );
    }

    #[test]
    fn the_line_names_what_could_not_be_read() {
        assert_eq!(
            change_line(None, Some(766), Some(800)),
            "graphics change, freed the old renderer's memory before the game sizes its pools, and the world already holds 766 MB of the 800 MB the game sets aside for it"
        );
        for (held, reserve) in [(None, Some(800)), (Some(766), None), (None, None)] {
            assert_eq!(
                change_line(Some(612), held, reserve),
                "graphics change, freed 612 MB of the old renderer before the game sizes its pools, and what the world holds could not be read, so the game's own reserve stands"
            );
        }
    }
}
