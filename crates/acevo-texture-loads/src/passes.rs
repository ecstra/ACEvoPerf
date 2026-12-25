//! Which passes of the game's texture streamer may load, and what came of
//! the rule this session, for the summary at the end of the log.

/// The most loads that may be open for a pass to load its textures. Half of
/// the 128 a pass starts itself, so a disk that has not done half of the last
/// pass's is handed no more. A loading screen has thousands open.
const MOST_OPEN: u32 = 64;

/// Whether a pass may load its textures with so many loads open.
pub const fn may_load(open: u32) -> bool {
    open <= MOST_OPEN
}

/// The passes that came due.
#[derive(Debug, Default)]
pub struct Passes {
    all: u64,
    /// The ones that came with any load open, which the game would have had
    /// load nothing.
    with_open: u64,
    /// The ones of those that loaded all the same.
    let_through: u64,
}

impl Passes {
    pub const fn new() -> Passes {
        Passes {
            all: 0,
            with_open: 0,
            let_through: 0,
        }
    }

    /// Counts a pass that came with so many loads open.
    pub fn count(&mut self, open: u32) {
        self.all = self.all.saturating_add(1);
        if open > 0 {
            self.with_open = self.with_open.saturating_add(1);
            if may_load(open) {
                self.let_through = self.let_through.saturating_add(1);
            }
        }
    }

    /// The line for the summary.
    pub fn summary(&self) -> String {
        let Passes {
            all,
            with_open,
            let_through,
        } = self;
        if *all == 0 {
            return "the game never came to load textures as they are needed".to_owned();
        }
        format!(
            "{all} passes, {with_open} of them came with other loads open, and {let_through} of those loaded their textures all the same"
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pass_loads_with_up_to_64_loads_open() {
        for (open, loads) in [
            (0, true),
            (1, true),
            (64, true),
            (65, false),
            (5_395, false),
            (u32::MAX, false),
        ] {
            assert_eq!(may_load(open), loads, "with {open} open");
        }
    }

    #[test]
    fn the_summary_tells_the_passes_the_rule_let_through() {
        let mut passes = Passes::new();
        assert_eq!(
            passes.summary(),
            "the game never came to load textures as they are needed"
        );
        for open in [0, 0, 3, 64, 65, 2_048] {
            passes.count(open);
        }
        assert_eq!(
            passes.summary(),
            "6 passes, 4 of them came with other loads open, and 2 of those loaded their textures all the same"
        );
    }
}
