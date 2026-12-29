//! What a player switches off, read from `acevoperf.toml` in the mod's folder.
//! It has a section for each group of fixes and a line for each fix in it.
//! Whatever it does not say is on.
//!
//! Who changes the file wants something off, so one with a mistake in it keeps
//! the whole mod off for that start and the player is told, in place of
//! running on with the very fix they meant. A file that is gone comes back
//! with everything on, so deleting it is the way back to the start.

use std::fmt::{self, Display};
use std::fs;
use std::io;
use std::path::Path;

use acevo_core::log::Level;

use crate::fixes::{Fix, GROUPS, Group};

/// The file's name, in the mod's own folder.
const FILE: &str = "acevoperf.toml";

/// The file as players get it.
const FRESH: &str = include_str!("../acevoperf.toml");

/// The line of a section that stands for its whole group.
const ENABLED: &str = "enabled";

/// How many mistakes the box names, and how many letters of each line.
const NAMED: usize = 3;
const LETTERS: usize = 60;

/// A line of the file, by the group whose section it stands in and the fix's
/// name or `ENABLED`.
type Switch = (&'static str, &'static str);

/// What the file says.
#[derive(Debug, Default)]
pub(crate) struct Settings {
    off: Vec<Switch>,
}

/// A line the file has wrong, by its number.
#[derive(Debug, PartialEq, Eq)]
struct Mistake {
    number: usize,
    line: String,
}

impl Display for Mistake {
    fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
        let start: String = self.line.chars().take(LETTERS).collect();
        let rest = if start.len() < self.line.len() {
            "..."
        } else {
            ""
        };
        write!(out, "Line {}: {start}{rest}", self.number)
    }
}

/// The settings of a start and what there is to say of them.
pub(crate) struct Loaded {
    pub(crate) settings: Settings,
    pub(crate) log: Vec<(Level, String)>,
    /// What the player has to know now.
    pub(crate) tell: Option<String>,
}

/// Reads the file in the mod's own `folder`, and writes a new one where there
/// is none.
pub(crate) fn load(folder: &Path) -> Loaded {
    let file = folder.join(FILE);
    let text = match fs::read_to_string(&file) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            let line = write_fresh(&file);
            return Loaded {
                settings: Settings::default(),
                log: vec![line],
                tell: None,
            };
        }
        Err(error) => {
            let line =
                format!("{FILE} could not be read, {error}, so the mod is off for this start");
            return Loaded {
                settings: Settings::everything_off(),
                log: vec![(Level::Warning, line)],
                tell: Some(told(
                    "could not be read",
                    None,
                    "Save it as plain text (UTF-8)",
                )),
            };
        }
    };
    match Settings::read(&text) {
        Ok(settings) => {
            let line = settings.off_line().map(|line| (Level::Warning, line));
            Loaded {
                settings,
                log: line.into_iter().collect(),
                tell: None,
            }
        }
        Err(mistakes) => {
            let mut log: Vec<_> = mistakes
                .iter()
                .map(|Mistake { number, line }| {
                    let line = format!("line {number} of {FILE} is not understood: {line}");
                    (Level::Warning, line)
                })
                .collect();
            log.push((
                Level::Warning,
                "so the mod is off for this start".to_owned(),
            ));
            Loaded {
                settings: Settings::everything_off(),
                log,
                tell: Some(mistakes_told(&mistakes)),
            }
        }
    }
}

/// Writes the file as players get it, and answers what the log says of it.
fn write_fresh(file: &Path) -> (Level, String) {
    // git may have taken the line ends either way, and a plain editor wants these
    let text = FRESH.replace("\r\n", "\n").replace('\n', "\r\n");
    match fs::write(file, text) {
        Ok(()) => (
            Level::Info,
            format!("there was no {FILE}, so a new one with everything on lies there now"),
        ),
        Err(error) => (
            Level::Warning,
            format!("there is no {FILE} and none could be written, {error}, so everything is on"),
        ),
    }
}

/// What the box says of a file with these mistakes.
fn mistakes_told(mistakes: &[Mistake]) -> String {
    let mut lines: Vec<_> = mistakes
        .iter()
        .take(NAMED)
        .map(ToString::to_string)
        .collect();
    let more = mistakes.len().saturating_sub(NAMED);
    if more > 0 {
        lines.push(format!("and {more} more"));
    }
    let (wrong, repair) = if mistakes.len() == 1 {
        ("has a mistake".to_owned(), "Fix it")
    } else {
        (format!("has {} mistakes", mistakes.len()), "Fix them")
    };
    told(&wrong, Some(lines.join("\n")), repair)
}

/// The text of a box about the file, what is `wrong` with it, where, and how
/// the player puts it right.
fn told(wrong: &str, lines: Option<String>, repair: &str) -> String {
    let lines = lines.map(|lines| lines + "\n\n").unwrap_or_default();
    format!(
        "ACEvoPerf is off, because {FILE} {wrong}.\n\n{lines}\
         {repair} and restart the game. To go back to the default settings, delete the file.\n\n\
         You find it in the folder acevoperf inside the game's folder."
    )
}

/// Where in the file a line stands.
#[derive(Clone, Copy)]
enum Place {
    /// Before the first section.
    Start,
    Section(&'static Group),
    /// In a section that is a mistake itself, so its lines are not looked at.
    Unknown,
}

/// What one line of the file asks for.
enum Line {
    /// Nothing, as an empty one or a note.
    Nothing,
    Section(&'static Group),
    /// This fix or group is on or off.
    Switch(Switch, bool),
    Mistake,
}

impl Settings {
    fn read(text: &str) -> Result<Settings, Vec<Mistake>> {
        let mut off: Vec<Switch> = Vec::new();
        let mut mistakes = Vec::new();
        let mut place = Place::Start;
        let text = text.trim_start_matches('\u{feff}');
        for (number, line) in (1..).zip(text.lines()) {
            let line = line.trim();
            match understand(line, place) {
                Line::Nothing => {}
                Line::Section(group) => place = Place::Section(group),
                Line::Switch(switch, is_on) => {
                    off.retain(|&other| other != switch);
                    if !is_on {
                        off.push(switch);
                    }
                }
                Line::Mistake => {
                    if line.starts_with('[') {
                        place = Place::Unknown;
                    }
                    mistakes.push(Mistake {
                        number,
                        line: line.to_owned(),
                    });
                }
            }
        }
        if mistakes.is_empty() {
            Ok(Settings { off })
        } else {
            Err(mistakes)
        }
    }

    fn everything_off() -> Settings {
        let off = GROUPS.iter().map(|group| (group.name, ENABLED)).collect();
        Settings { off }
    }

    /// Whether this group's fix of this name is to run.
    pub(crate) fn is_on(&self, group: &'static str, fix: &'static str) -> bool {
        !self.off.contains(&(group, ENABLED)) && !self.off.contains(&(group, fix))
    }

    /// What the log says of the fixes that are off, nothing where none is.
    fn off_line(&self) -> Option<String> {
        let off: Vec<_> = fixes_in_groups()
            .filter(|(group, fix)| !self.is_on(group.name, fix.name))
            .map(|(group, fix)| format!("{}/{}", group.name, fix.name))
            .collect();
        (!off.is_empty()).then(|| format!("switched off in {FILE}: {}", off.join(", ")))
    }
}

fn understand(line: &str, place: Place) -> Line {
    // no name and no value has the sign in it that a note begins with
    let said = line.split('#').next().unwrap_or_default().trim();
    if said.is_empty() {
        return Line::Nothing;
    }
    if let Some(name) = said.strip_prefix('[') {
        let name = name.strip_suffix(']').unwrap_or_default().trim();
        return GROUPS
            .iter()
            .find(|group| group.name == name)
            .map_or(Line::Mistake, Line::Section);
    }
    let group = match place {
        Place::Start => return Line::Mistake,
        Place::Section(group) => group,
        Place::Unknown => return Line::Nothing,
    };
    let Some((name, value)) = said.split_once('=') else {
        return Line::Mistake;
    };
    let name = match name.trim() {
        ENABLED => Some(ENABLED),
        name => {
            let mut names = group.fixes.iter().map(|fix| fix.name);
            names.find(|&fix| fix == name)
        }
    };
    let value = value.trim().trim_matches('"');
    let is_on = if value.eq_ignore_ascii_case("true") {
        Some(true)
    } else if value.eq_ignore_ascii_case("false") {
        Some(false)
    } else {
        None
    };
    match (name, is_on) {
        (Some(name), Some(is_on)) => Line::Switch((group.name, name), is_on),
        _ => Line::Mistake,
    }
}

fn fixes_in_groups() -> impl Iterator<Item = (&'static Group, &'static Fix)> {
    GROUPS
        .iter()
        .flat_map(|group| group.fixes.iter().map(move |fix| (group, fix)))
}

/// The file as players get it, with every fix on. The one in this crate's
/// folder is this text, which a test holds.
#[cfg(test)]
fn text() -> String {
    use std::fmt::Write;

    let mut text =
        r#"# ============================================================================
#
#            _     ____  _____               ____               __
#           / \   / ___|| ____|__   __ ___  |  _ \  ___  _ __  / _|
#          / _ \ | |    |  _|  \ \ / // _ \ | |_) |/ _ \| '__|| |_
#         / ___ \| |___ | |___  \ V /| (_) ||  __/|  __/| |   |  _|
#        /_/   \_\\____||_____|  \_/  \___/ |_|    \___||_|   |_|
#
#    Performance mod for Assetto Corsa EVO      github.com/ecstra/ACEvoPerf
#
# ----------------------------------------------------------------------------
#
#    Turn a fix off      change true to false, then restart the game
#    Turn a group off    set its "enabled" to false
#    Reset               delete this file
#    Uninstall           delete this folder
#
# ============================================================================
"#
        .to_owned();
    for group in &GROUPS {
        write!(text, "\n[{}]\n{ENABLED} = true\n", group.name).unwrap();
        for fix in group.fixes {
            let switch = format!("{} = true", fix.name);
            writeln!(text, "{switch:<28}# {}", fix.does).unwrap();
        }
    }
    text
}

#[cfg(test)]
mod tests;
