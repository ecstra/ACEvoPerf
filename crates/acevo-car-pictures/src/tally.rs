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
    /// The ones the map asked for and never got.
    left_out: u64,
    /// How many times the store began to fill.
    filled: u64,
}

impl Tally {
    pub const fn new() -> Tally {
        Tally {
            worlds: 0,
            drives: 0,
            pictures: 0,
            left_out: 0,
            filled: 0,
        }
    }

    /// Counts a filling of the store, and answers with a line for the log
    /// where it is the session's first.
    pub fn make_room(&mut self) -> Option<&'static str> {
        self.filled = self.filled.saturating_add(1);
        (self.filled == 1).then_some(
            "the game loads the pictures of all cars, so the world's textures give up their room for them at once",
        )
    }

    /// Counts a picture left out for the map, and answers with a line for the
    /// log where it is the session's first.
    pub fn leave_out(&mut self) -> Option<&'static str> {
        self.left_out = self.left_out.saturating_add(1);
        (self.left_out == 1).then_some(
            "the map asked for the pictures of all cars, which it shows none of, so they are left out and its own pieces come first",
        )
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
            left_out,
            filled,
        } = self;
        let room = if *filled > 0 {
            format!(", and {filled} times the world's textures gave up their room for them at once")
        } else {
            String::new()
        };
        if *worlds == 0 && *drives == 0 {
            return format!(
                "the game kept no car pictures when a world loaded or a drive began, so there was nothing to let go of, and {left_out} were left out for the map{room}"
            );
        }
        format!(
            "{pictures} car pictures let go of, before a world loaded {worlds} times and as a drive began {drives} times, and {left_out} left out for the map{room}"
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
    fn the_first_filling_of_the_store_gets_a_line_and_the_summary_says_how_many() {
        let mut tally = Tally::new();
        assert_eq!(
            tally.make_room().unwrap(),
            "the game loads the pictures of all cars, so the world's textures give up their room for them at once"
        );
        assert_eq!(
            tally.summary(),
            "the game kept no car pictures when a world loaded or a drive began, so there was nothing to let go of, and 0 were left out for the map, and 1 times the world's textures gave up their room for them at once"
        );
        assert_eq!(tally.make_room(), None);
        tally.count(emptied(Occasion::Drive, 278, 0));
        assert_eq!(
            tally.summary(),
            "278 car pictures let go of, before a world loaded 0 times and as a drive began 1 times, and 0 left out for the map, and 2 times the world's textures gave up their room for them at once"
        );
    }

    #[test]
    fn the_summary_adds_up_what_went() {
        let mut tally = Tally::new();
        assert_eq!(
            tally.summary(),
            "the game kept no car pictures when a world loaded or a drive began, so there was nothing to let go of, and 0 were left out for the map"
        );
        // the map says so once
        assert_eq!(
            tally.leave_out().unwrap(),
            "the map asked for the pictures of all cars, which it shows none of, so they are left out and its own pieces come first"
        );
        assert_eq!(tally.leave_out(), None);
        assert_eq!(
            tally.summary(),
            "the game kept no car pictures when a world loaded or a drive began, so there was nothing to let go of, and 2 were left out for the map"
        );
        tally.count(emptied(Occasion::Drive, 278, 0));
        assert_eq!(
            tally.summary(),
            "278 car pictures let go of, before a world loaded 0 times and as a drive began 1 times, and 2 left out for the map"
        );
        let mut tally = Tally::new();
        tally.count(emptied(Occasion::World, 278, 0));
        assert_eq!(
            tally.summary(),
            "278 car pictures let go of, before a world loaded 1 times and as a drive began 0 times, and 0 left out for the map"
        );
        tally.count(emptied(Occasion::World, 280, 3));
        tally.count(emptied(Occasion::Drive, 100, 0));
        assert_eq!(
            tally.summary(),
            "655 car pictures let go of, before a world loaded 2 times and as a drive began 1 times, and 0 left out for the map"
        );
    }
}
