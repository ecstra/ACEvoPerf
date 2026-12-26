//! What the emptying of the store did this session, for the summary at the
//! end of the log.

use acevo_hook::car_pictures::{Emptied, Occasion};

/// The pictures that went, and how many times they went before a world and
/// as a drive began.
#[derive(Debug, Default)]
pub struct Tally {
    worlds: u64,
    drives: u64,
    pictures: u64,
}

impl Tally {
    pub const fn new() -> Tally {
        Tally {
            worlds: 0,
            drives: 0,
            pictures: 0,
        }
    }

    /// Counts one emptying, and answers with a line for the log where it is
    /// the session's first on that occasion or left some behind.
    pub fn count(&mut self, emptied: Emptied) -> Option<String> {
        let Emptied {
            occasion,
            before,
            left,
        } = emptied;
        let gone = before.saturating_sub(left);
        self.pictures = self.pictures.saturating_add(gone);
        let (times, when) = match occasion {
            Occasion::World => (&mut self.worlds, "before a world loads"),
            Occasion::Drive => (&mut self.drives, "as the drive begins"),
        };
        *times = times.saturating_add(1);
        if left > 0 {
            return Some(format!(
                "the game let go of {gone} car pictures and kept {left}, {when}"
            ));
        }
        (*times == 1).then(|| {
            format!(
                "the game let go of {gone} car pictures it had kept since the car selection, {when}"
            )
        })
    }

    /// The line for the summary.
    pub fn summary(&self) -> String {
        let Tally {
            worlds,
            drives,
            pictures,
        } = self;
        if *worlds == 0 && *drives == 0 {
            return "the game kept no car pictures when a world loaded or a drive began, so there was nothing to let go of"
                .to_owned();
        }
        format!(
            "{pictures} car pictures let go of, before a world loaded {worlds} times and as a drive began {drives} times"
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn emptied(occasion: Occasion, before: u64, left: u64) -> Emptied {
        Emptied {
            occasion,
            before,
            left,
        }
    }

    #[test]
    fn the_first_emptying_on_each_occasion_gets_a_line_and_the_next_ones_none() {
        let mut tally = Tally::new();
        for (occasion, wanted) in [
            (
                Occasion::World,
                "the game let go of 278 car pictures it had kept since the car selection, before a world loads",
            ),
            (
                Occasion::Drive,
                "the game let go of 278 car pictures it had kept since the car selection, as the drive begins",
            ),
        ] {
            assert_eq!(tally.count(emptied(occasion, 278, 0)).unwrap(), wanted);
            assert_eq!(tally.count(emptied(occasion, 278, 0)), None);
        }
    }

    #[test]
    fn pictures_left_behind_get_a_line_every_time() {
        let mut tally = Tally::new();
        for (occasion, when) in [
            (Occasion::World, "before a world loads"),
            (Occasion::Drive, "as the drive begins"),
            (Occasion::World, "before a world loads"),
            (Occasion::Drive, "as the drive begins"),
        ] {
            assert_eq!(
                tally.count(emptied(occasion, 278, 3)).unwrap(),
                format!("the game let go of 275 car pictures and kept 3, {when}")
            );
        }
    }

    #[test]
    fn the_summary_adds_up_what_went() {
        let mut tally = Tally::new();
        assert_eq!(
            tally.summary(),
            "the game kept no car pictures when a world loaded or a drive began, so there was nothing to let go of"
        );
        tally.count(emptied(Occasion::Drive, 278, 0));
        assert_eq!(
            tally.summary(),
            "278 car pictures let go of, before a world loaded 0 times and as a drive began 1 times"
        );
        let mut tally = Tally::new();
        tally.count(emptied(Occasion::World, 278, 0));
        assert_eq!(
            tally.summary(),
            "278 car pictures let go of, before a world loaded 1 times and as a drive began 0 times"
        );
        tally.count(emptied(Occasion::World, 280, 3));
        tally.count(emptied(Occasion::Drive, 100, 0));
        assert_eq!(
            tally.summary(),
            "655 car pictures let go of, before a world loaded 2 times and as a drive began 1 times"
        );
    }
}
