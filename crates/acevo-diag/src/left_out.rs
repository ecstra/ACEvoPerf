//! The fixes one launch goes without, to find the one behind a fault. They
//! stand in `acevo_leave_out.txt` in `%LOCALAPPDATA%\ACEvoPerf`, one a line,
//! by the name each has in the mod's log. The recorders that slow the
//! game's threads rest unless they are named there. A line may also ask for
//! the views of a headset or of three screens on a normal one, and for the
//! start without the finished shaders the graphics driver keeps.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::Path;

use crate::{LOG, load_looks_recorder};

/// The file's name, in the development build's home folder.
const FILE: &str = "acevo_leave_out.txt";

/// The fixes that can be left out.
const FIXES: [&str; 30] = [
    "corner-shade",
    "ready-ground",
    "game-memory",
    "load-threads",
    "maker-logos",
    "smooth-resume",
    "kept-shaders",
    "shared-corners",
    "far-mirrors",
    "draw-threads",
    "physics-rest",
    "visible-triangles",
    "tile-parts",
    "old-ground",
    "old-memory",
    "old-shapes",
    "traffic-ground",
    "own-moment",
    "texture-loads",
    "skeletons",
    "car-pictures",
    "pool-sizing",
    "culling",
    "ground",
    "ground-detail",
    "ground-room",
    "texture-entries",
    "texture-order",
    "model-pieces",
    "decompression",
];

/// The recorders that look at every draw of a pass, at every thing in it and
/// at every thread of a load, so a launch has them only where it asks for
/// them.
const RECORDERS: [&str; 3] = ["passes", "places", load_looks_recorder::NAME];

/// The ways to draw more views than one, by the names the game has for them.
const VIEWS: [&str; 3] = ["stereo", "triple", "quad"];

/// The start a player has whose graphics driver has lost its finished
/// shaders.
const SLOW_START: &str = "slow-start";

/// What a launch goes without, what it records on top and how it draws.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LeftOut {
    fixes: Vec<&'static str>,
    recorders: Vec<&'static str>,
    /// The last one named.
    views: Option<&'static str>,
    slow_start: bool,
    /// The lines that name no fix, as written.
    unknown: Vec<String>,
}

impl LeftOut {
    /// Reads the file's text. Blank lines and ones that start with `#` are
    /// skipped.
    pub fn parse(text: &str) -> LeftOut {
        let mut left_out = LeftOut::default();
        for line in text.lines().map(str::trim) {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some(fix) = FIXES.into_iter().find(|&fix| fix == line) {
                left_out.fixes.push(fix);
            } else if let Some(own) = RECORDERS.into_iter().find(|&own| own == line) {
                left_out.recorders.push(own);
            } else if let Some(own) = VIEWS.into_iter().find(|&own| own == line) {
                left_out.views = Some(own);
            } else if line == SLOW_START {
                left_out.slow_start = true;
            } else {
                left_out.unknown.push(line.to_owned());
            }
        }
        left_out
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

    /// Whether the launch goes without the fix of this name.
    pub fn has(&self, fix: &str) -> bool {
        self.fixes.contains(&fix)
    }

    /// The log line for it, where the file says anything.
    pub fn describe(&self) -> Option<String> {
        let mut parts = Vec::new();
        if !self.fixes.is_empty() {
            parts.push(format!(
                "this launch goes without {}",
                self.fixes.join(", ")
            ));
        }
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
                "{FILE} names no fix in {}",
                self.unknown.join(", ")
            ));
        }
        (!parts.is_empty()).then(|| parts.join(", "))
    }
}

/// Reads the file in `home`, the development build's home. A missing one
/// leaves nothing out.
pub fn read(home: Option<&Path>) -> LeftOut {
    let Some(home) = home else {
        return LeftOut::default();
    };
    let left_out = text_in(home).map_or_else(
        |error| {
            LOG.warning(&format!(
                "{FILE} could not be read, {error}, so nothing is left out"
            ));
            LeftOut::default()
        },
        |text| LeftOut::parse(&text),
    );
    if let Some(line) = left_out.describe() {
        LOG.warning(&line);
    }
    left_out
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
    fn an_empty_file_leaves_nothing_out_and_says_nothing() {
        for text in ["", "\n  \n", "# culling\n"] {
            let left_out = LeftOut::parse(text);
            assert!(FIXES.iter().all(|fix| !left_out.has(fix)));
            assert_eq!(left_out.describe(), None);
        }
    }

    #[test]
    fn the_fixes_named_are_left_out_and_no_other() {
        let left_out = LeftOut::parse("ground\r\n  pool-sizing \n");
        assert!(left_out.has("ground") && left_out.has("pool-sizing"));
        assert!(!left_out.has("culling") && !left_out.has("decompression"));
        assert_eq!(
            left_out.describe().unwrap(),
            "this launch goes without ground, pool-sizing"
        );
    }

    #[test]
    fn every_fix_can_be_left_out_by_the_name_in_its_log_lines() {
        for fix in [
            "corner-shade",
            "shared-corners",
            "far-mirrors",
            "draw-threads",
            "physics-rest",
            "tile-parts",
            "old-ground",
            "old-memory",
            "old-shapes",
            "traffic-ground",
            "own-moment",
            "texture-loads",
            "skeletons",
            "car-pictures",
            "pool-sizing",
            "culling",
            "ground",
            "ground-detail",
            "ground-room",
            "texture-entries",
            "texture-order",
            "decompression",
        ] {
            assert!(LeftOut::parse(fix).has(fix), "{fix}");
        }
    }

    #[test]
    fn a_recorder_that_slows_the_game_rests_unless_it_is_named() {
        let none = LeftOut::parse("culling");
        assert!(!none.records("passes") && !none.records("places"));
        let one = LeftOut::parse("places");
        assert!(one.records("places") && !one.records("passes"));
        assert!(!one.records("load") && LeftOut::parse("load").records("load"));
        assert!(!one.has("places"));
        assert_eq!(
            LeftOut::parse("passes\nculling\nplaces")
                .describe()
                .unwrap(),
            "this launch goes without culling, this launch also writes down passes and places, which slows it"
        );
    }

    #[test]
    fn a_launch_may_ask_for_the_views_of_a_headset_or_three_screens() {
        assert_eq!(LeftOut::parse("culling\nplaces").views(), None);
        for views in ["stereo", "triple", "quad"] {
            assert_eq!(LeftOut::parse(views).views(), Some(views));
        }
        let own = LeftOut::parse("culling\nstereo\ntriple");
        assert_eq!(own.views(), Some("triple"));
        assert_eq!(
            own.describe().unwrap(),
            "this launch goes without culling, this launch asks for the triple views"
        );
    }

    #[test]
    fn a_launch_may_ask_for_the_slow_start() {
        assert!(!LeftOut::parse("kept-shaders\nstereo").slow_start());
        let own = LeftOut::parse("stereo\nslow-start");
        assert!(own.slow_start() && !own.has("slow-start"));
        assert_eq!(
            own.describe().unwrap(),
            "this launch asks for the stereo views, this launch asks for the slow start"
        );
    }

    #[test]
    fn a_line_that_names_no_fix_is_shown() {
        let left_out = LeftOut::parse("Ground\nculling\n");
        assert!(!left_out.has("ground") && !left_out.has("Ground"));
        assert_eq!(
            left_out.describe().unwrap(),
            "this launch goes without culling, acevo_leave_out.txt names no fix in Ground"
        );
        assert_eq!(
            LeftOut::parse("all").describe().unwrap(),
            "acevo_leave_out.txt names no fix in all"
        );
    }

    #[test]
    fn the_file_is_read_from_the_home_folder() {
        assert_eq!(read(None), LeftOut::default());
        let home = std::env::temp_dir().join("acevo-diag-left-out");
        fs::create_dir_all(&home).unwrap();
        let file = home.join("acevo_leave_out.txt");
        fs::write(&file, "culling").unwrap();
        assert!(read(Some(&home)).has("culling"));
        fs::remove_file(&file).unwrap();
        assert_eq!(read(Some(&home)), LeftOut::default());
        fs::remove_dir(&home).unwrap();
    }

    #[test]
    fn a_missing_file_is_empty_and_one_that_cannot_be_read_is_an_error() {
        let home = std::env::temp_dir().join("acevo-diag-left-out-unread");
        // A folder in the file's place is there and cannot be read.
        let in_its_place = home.join("acevo_leave_out.txt");
        fs::create_dir_all(&in_its_place).unwrap();
        assert!(text_in(&home).is_err());
        fs::remove_dir(&in_its_place).unwrap();
        assert_eq!(text_in(&home).unwrap(), "");
        fs::remove_dir(&home).unwrap();
    }
}
