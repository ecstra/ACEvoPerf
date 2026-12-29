//! How many shaders came from where and how long each took.

use std::time::Duration;

/// The times of one way to come by a shader.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Times(Vec<Duration>);

impl Times {
    const fn new() -> Times {
        Times(Vec::new())
    }

    /// `in 1.62 s, one took 0.9 ms in the middle and 57.0 ms at most`
    fn told(&self) -> String {
        let mut own = self.0.clone();
        own.sort_unstable();
        let millis = |took: Option<&Duration>| took.map_or(0.0, Duration::as_secs_f64) * 1_000.0;
        format!(
            "in {:.2} s, one took {:.1} ms in the middle and {:.1} ms at most",
            own.iter().sum::<Duration>().as_secs_f64(),
            millis(own.get(own.len() / 2)),
            millis(own.last())
        )
    }
}

/// What the session's shaders came from.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    file: Times,
    game: Times,
    /// Those of the game's that go into the file, and those that never can.
    kept: usize,
    unnamed: usize,
}

impl Tally {
    pub const fn new() -> Tally {
        Tally {
            file: Times::new(),
            game: Times::new(),
            kept: 0,
            unnamed: 0,
        }
    }

    /// One came from the file.
    pub fn found(&mut self, took: Duration) {
        self.file.0.push(took);
    }

    /// The game had one made.
    pub fn made(&mut self, took: Duration) {
        self.game.0.push(took);
    }

    /// One of those went into the file.
    pub fn kept(&mut self) {
        self.kept += 1;
    }

    /// One of the game's is described in a way the mod does not know.
    pub fn unnamed(&mut self) {
        self.unnamed += 1;
    }

    /// The line for the log.
    pub fn line(&self) -> String {
        let mut parts = Vec::new();
        if !self.file.0.is_empty() {
            parts.push(format!(
                "{} finished shaders came from the file {}",
                self.file.0.len(),
                self.file.told()
            ));
        }
        if !self.game.0.is_empty() {
            parts.push(format!(
                "the graphics driver made {} {}, of which {} went into the file",
                self.game.0.len(),
                self.game.told(),
                self.kept
            ));
        }
        if parts.is_empty() {
            return "the game asked for no shaders".to_owned();
        }
        let line = parts.join(", and ");
        if self.unnamed == 0 {
            return line;
        }
        format!(
            "{line} and {} have parts the mod does not know",
            self.unnamed
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_says_where_they_came_from_and_how_long_it_took() {
        let mut tally = Tally::new();
        assert_eq!(tally.line(), "the game asked for no shaders");
        for micros in [900, 57_000, 100] {
            tally.found(Duration::from_micros(micros));
        }
        assert_eq!(
            tally.line(),
            "3 finished shaders came from the file in 0.06 s, one took 0.9 ms in the middle and 57.0 ms at most"
        );
        for millis in [1_500, 20, 300, 250] {
            tally.made(Duration::from_millis(millis));
        }
        tally.kept();
        assert_eq!(
            tally.line(),
            "3 finished shaders came from the file in 0.06 s, one took 0.9 ms in the middle and 57.0 ms at most, \
             and the graphics driver made 4 in 2.07 s, one took 300.0 ms in the middle and 1500.0 ms at most, of which 1 went into the file"
        );
    }

    /// Else nobody would see that the file goes without most of them.
    #[test]
    fn those_the_mod_cannot_name_are_told() {
        let mut tally = Tally::new();
        for _ in 0..3 {
            tally.made(Duration::from_millis(20));
        }
        tally.kept();
        tally.unnamed();
        tally.unnamed();
        assert_eq!(
            tally.line(),
            "the graphics driver made 3 in 0.06 s, one took 20.0 ms in the middle and 20.0 ms at most, of which 1 went into the file and 2 have parts the mod does not know"
        );
    }

    #[test]
    fn a_first_start_names_the_driver_alone() {
        let mut tally = Tally::new();
        tally.made(Duration::from_millis(20));
        tally.kept();
        assert_eq!(
            tally.line(),
            "the graphics driver made 1 in 0.02 s, one took 20.0 ms in the middle and 20.0 ms at most, of which 1 went into the file"
        );
    }
}
