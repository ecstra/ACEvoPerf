//! What one launch of a test build asks for on top. It stands in
//! `acevo_test.txt` in `%LOCALAPPDATA%\ACEvoPerf`, one a line. The recorders
//! that slow the game's threads rest unless they are named there. A line may
//! also ask for the views of a headset or of three screens on a normal one,
//! and for the start without the finished shaders the graphics driver keeps.
//! The fixes are switched in the mod's own settings file, as a player does.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::Path;

use crate::record::{LOG, load_looks_recorder};

/// The file's name, in the test build's home folder.
const FILE: &str = "acevo_test.txt";

/// The recorders that look at every draw of a pass, at every thing in it and
/// at every thread of a load or all the time, so a launch has them only where
/// it asks for them.
const RECORDERS: [&str; 4] = [
    "passes",
    "places",
    load_looks_recorder::NAME,
    load_looks_recorder::ALL_THE_TIME,
];

/// The ways to draw more views than one, by the names the game has for them.
const VIEWS: [&str; 3] = ["stereo", "triple", "quad"];

/// The start a player has whose graphics driver has lost its finished
/// shaders.
const SLOW_START: &str = "slow-start";

/// What a launch records on top and how it draws.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Asked {
    recorders: Vec<&'static str>,
    /// The last one named.
    views: Option<&'static str>,
    slow_start: bool,
    /// The lines that ask for nothing there is, as written.
    unknown: Vec<String>,
}

impl Asked {
    /// Reads the file's text. Blank lines and ones that start with `#` are
    /// skipped.
    pub fn parse(text: &str) -> Asked {
        let mut asked = Asked::default();
        for line in text.lines().map(str::trim) {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some(own) = RECORDERS.into_iter().find(|&own| own == line) {
                asked.recorders.push(own);
            } else if let Some(own) = VIEWS.into_iter().find(|&own| own == line) {
                asked.views = Some(own);
            } else if line == SLOW_START {
                asked.slow_start = true;
            } else {
                asked.unknown.push(line.to_owned());
            }
        }
        asked
    }

    /// Whether the launch asks for the recorder of this name.
    pub fn records(&self, recorder: &str) -> bool {
        self.recorders.contains(&recorder)
    }

    /// The game's name for the views the launch asks for, if it does.
    pub fn views(&self) -> Option<&'static str> {
        self.views
    }

    /// Whether the launch asks for the slow start.
    pub fn slow_start(&self) -> bool {
        self.slow_start
    }

    /// The log line for it, where the file says anything.
    pub fn describe(&self) -> Option<String> {
        let mut parts = Vec::new();
        if !self.recorders.is_empty() {
            parts.push(format!(
                "this launch also writes down {}, which slows it",
                self.recorders.join(" and ")
            ));
        }
        if let Some(views) = self.views {
            parts.push(format!("this launch asks for the {views} views"));
        }
        if self.slow_start {
            parts.push("this launch asks for the slow start".to_owned());
        }
        if !self.unknown.is_empty() {
            parts.push(format!(
                "a test build has nothing by the name of {}, which {FILE} asks for",
                self.unknown.join(", ")
            ));
        }
        (!parts.is_empty()).then(|| parts.join(", "))
    }
}

/// Reads the file in `home`, the test build's home. A missing one asks for
/// nothing.
pub fn read(home: Option<&Path>) -> Asked {
    let Some(home) = home else {
        return Asked::default();
    };
    let asked = text_in(home).map_or_else(
        |error| {
            LOG.warning(&format!(
                "{FILE} could not be read, {error}, so nothing is recorded on top"
            ));
            Asked::default()
        },
        |text| Asked::parse(&text),
    );
    if let Some(line) = asked.describe() {
        LOG.warning(&line);
    }
    asked
}

/// The file's text, empty where there is no file.
fn text_in(home: &Path) -> io::Result<String> {
    match fs::read_to_string(home.join(FILE)) {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(String::new()),
        read => read,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_file_asks_for_nothing_and_says_nothing() {
        for text in ["", "\n  \n", "# places\n"] {
            assert_eq!(Asked::parse(text), Asked::default());
            assert_eq!(Asked::parse(text).describe(), None);
        }
    }

    #[test]
    fn a_recorder_that_slows_the_game_rests_unless_it_is_named() {
        let none = Asked::parse("stereo");
        assert!(!none.records("passes") && !none.records("places"));
        let one = Asked::parse("  places \r\n");
        assert!(one.records("places") && !one.records("passes"));
        assert!(!one.records("load") && Asked::parse("load").records("load"));
        assert!(!one.records("threads") && Asked::parse("threads").records("threads"));
        assert_eq!(
            Asked::parse("passes\nplaces").describe().unwrap(),
            "this launch also writes down passes and places, which slows it"
        );
    }

    #[test]
    fn a_launch_may_ask_for_the_views_of_a_headset_or_three_screens() {
        assert_eq!(Asked::parse("places").views(), None);
        for views in ["stereo", "triple", "quad"] {
            assert_eq!(Asked::parse(views).views(), Some(views));
        }
        let own = Asked::parse("stereo\ntriple");
        assert_eq!(own.views(), Some("triple"));
        assert_eq!(
            own.describe().unwrap(),
            "this launch asks for the triple views"
        );
    }

    #[test]
    fn a_launch_may_ask_for_the_slow_start() {
        assert!(!Asked::parse("stereo").slow_start());
        let own = Asked::parse("stereo\nslow-start");
        assert!(own.slow_start());
        assert_eq!(
            own.describe().unwrap(),
            "this launch asks for the stereo views, this launch asks for the slow start"
        );
    }

    #[test]
    fn a_line_that_asks_for_nothing_there_is_is_shown() {
        // a fix is switched in the mod's settings and not here
        let asked = Asked::parse("Places\nculling\nload\n");
        assert!(!asked.records("places") && asked.records("load"));
        assert_eq!(
            asked.describe().unwrap(),
            "this launch also writes down load, which slows it, a test build has nothing by the name of Places, culling, which acevo_test.txt asks for"
        );
    }

    #[test]
    fn the_file_is_read_from_the_home_folder() {
        assert_eq!(read(None), Asked::default());
        let home = std::env::temp_dir().join("acevo-diag-asked");
        fs::create_dir_all(&home).unwrap();
        let file = home.join("acevo_test.txt");
        fs::write(&file, "places").unwrap();
        assert!(read(Some(&home)).records("places"));
        fs::remove_file(&file).unwrap();
        assert_eq!(read(Some(&home)), Asked::default());
        fs::remove_dir(&home).unwrap();
    }

    #[test]
    fn a_missing_file_is_empty_and_one_that_cannot_be_read_is_an_error() {
        let home = std::env::temp_dir().join("acevo-diag-asked-unread");
        // A folder in the file's place is there and cannot be read.
        let in_its_place = home.join("acevo_test.txt");
        fs::create_dir_all(&in_its_place).unwrap();
        assert!(text_in(&home).is_err());
        fs::remove_dir(&in_its_place).unwrap();
        assert_eq!(text_in(&home).unwrap(), "");
        fs::remove_dir(&home).unwrap();
    }
}
