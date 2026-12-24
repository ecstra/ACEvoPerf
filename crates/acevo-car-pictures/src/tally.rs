//! What the emptying of the store did this session, for the summary at the
//! end of the log.

use acevo_hook::car_pictures::Emptied;

/// The pictures that went and the worlds they went before.
#[derive(Debug, Default)]
pub struct Tally {
    worlds: u64,
    pictures: u64,
}

impl Tally {
    pub const fn new() -> Tally {
        Tally {
            worlds: 0,
            pictures: 0,
        }
    }

    /// Counts one emptying, and answers with a line for the log where it is
    /// the session's first or left some behind.
    pub fn count(&mut self, emptied: Emptied) -> Option<String> {
        let Emptied { before, left } = emptied;
        let gone = before.saturating_sub(left);
        self.worlds = self.worlds.saturating_add(1);
        self.pictures = self.pictures.saturating_add(gone);
        if left > 0 {
            return Some(format!(
                "the game let go of {gone} car pictures and kept {left}, before a world loads"
            ));
        }
        (self.worlds == 1).then(|| {
            format!(
                "the game let go of {gone} car pictures it had kept since the car selection, before a world loads"
            )
        })
    }

    /// The line for the summary.
    pub fn summary(&self) -> String {
        let Tally { worlds, pictures } = self;
        match worlds {
            0 => "the game kept no car pictures when a world loaded, so there was nothing to let go of"
                .to_owned(),
            1 => format!("{pictures} car pictures let go of before a world loaded"),
            _ => format!("{pictures} car pictures let go of before {worlds} loads of a world"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn emptied(before: u64, left: u64) -> Emptied {
        Emptied { before, left }
    }

    #[test]
    fn the_first_emptying_gets_a_line_and_the_next_ones_none() {
        let mut tally = Tally::new();
        assert_eq!(
            tally.count(emptied(278, 0)).unwrap(),
            "the game let go of 278 car pictures it had kept since the car selection, before a world loads"
        );
        assert_eq!(tally.count(emptied(278, 0)), None);
    }

    #[test]
    fn pictures_left_behind_get_a_line_every_time() {
        let mut tally = Tally::new();
        for _ in 0..2 {
            assert_eq!(
                tally.count(emptied(278, 3)).unwrap(),
                "the game let go of 275 car pictures and kept 3, before a world loads"
            );
        }
    }

    #[test]
    fn the_summary_adds_up_what_went() {
        let mut tally = Tally::new();
        assert_eq!(
            tally.summary(),
            "the game kept no car pictures when a world loaded, so there was nothing to let go of"
        );
        tally.count(emptied(278, 0));
        assert_eq!(
            tally.summary(),
            "278 car pictures let go of before a world loaded"
        );
        tally.count(emptied(280, 3));
        assert_eq!(
            tally.summary(),
            "555 car pictures let go of before 2 loads of a world"
        );
    }
}
