//! What a player switches off, read from `acevoperf.toml` in the mod's folder.
//! It has a section for each group of fixes and a line for each fix. Whatever
//! it does not say is on, so an empty file or none at all is fine.

use crate::fixes::{Fix, GROUPS, Group};

/// The file's name, in the mod's own folder.
pub(crate) const FILE: &str = "acevoperf.toml";

/// The line of a section that stands for its whole group.
const ALL: &str = "all";

/// What the file says.
#[derive(Debug, Default)]
pub(crate) struct Settings {
    /// The fixes and the groups it switches off.
    off: Vec<&'static str>,
    /// The lines it makes no sense of, each with its number.
    unread: Vec<(usize, String)>,
}

/// What one line of the file asks for.
enum Line {
    /// Nothing, as an empty one or a note.
    Nothing,
    Section(&'static Group),
    /// This fix or group is on or off.
    Switch(&'static str, bool),
    Unread,
}

impl Settings {
    pub(crate) fn read(text: &str) -> Settings {
        let mut settings = Settings::default();
        let mut section = None;
        let text = text.trim_start_matches('\u{feff}');
        for (number, line) in (1..).zip(text.lines()) {
            match understand(line, section) {
                Line::Nothing => {}
                Line::Section(group) => section = Some(group),
                Line::Switch(name, true) => settings.off.retain(|&off| off != name),
                Line::Switch(name, false) => settings.off.push(name),
                Line::Unread => {
                    // what follows an unknown section belongs to none
                    if line.trim_start().starts_with('[') {
                        section = None;
                    }
                    settings.unread.push((number, line.trim().to_owned()));
                }
            }
        }
        settings
    }

    /// Whether the fix of this name is to run.
    pub(crate) fn is_on(&self, name: &str) -> bool {
        fixes_in_groups().any(|(group, fix)| {
            fix.name == name
                && !self.is_switched_off(group, fix)
                && fix.needs.is_none_or(|need| self.is_on(need))
        })
    }

    /// Whether the file itself switches it off, by its own line or its group's.
    fn is_switched_off(&self, group: &Group, fix: &Fix) -> bool {
        self.off.contains(&fix.name) || self.off.contains(&group.name)
    }

    /// What there is to say of it in the log, nothing where all is on.
    pub(crate) fn lines(&self) -> Vec<String> {
        let mut lines = Vec::new();
        let mut off = Vec::new();
        let mut with_it = Vec::new();
        for (group, fix) in fixes_in_groups() {
            if self.is_switched_off(group, fix) {
                off.push(fix.name);
            } else if let Some(need) = fix.needs.filter(|need| !self.is_on(need)) {
                with_it.push(format!("{} needs {need} and is off with it", fix.name));
            }
        }
        if !off.is_empty() {
            lines.push(format!("switched off in {FILE}: {}", off.join(", ")));
        }
        lines.append(&mut with_it);
        lines.extend(self.unread.iter().map(|(number, line)| {
            format!("line {number} of {FILE} is not understood and changes nothing: {line}")
        }));
        lines
    }
}

fn understand(line: &str, section: Option<&'static Group>) -> Line {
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
            .map_or(Line::Unread, Line::Section);
    }
    let Some((name, value)) = said.split_once('=') else {
        return Line::Unread;
    };
    let name = match name.trim() {
        ALL => section.map(|group| group.name),
        name => all_fixes().map(|fix| fix.name).find(|&fix| fix == name),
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
        (Some(name), Some(is_on)) => Line::Switch(name, is_on),
        _ => Line::Unread,
    }
}

fn fixes_in_groups() -> impl Iterator<Item = (&'static Group, &'static Fix)> {
    GROUPS
        .iter()
        .flat_map(|group| group.fixes.iter().map(move |fix| (group, fix)))
}

fn all_fixes() -> impl Iterator<Item = &'static Fix> {
    fixes_in_groups().map(|(_, fix)| fix)
}

/// The file as players get it, with every fix on. The one in this crate's
/// folder is this text, which a test holds.
#[cfg(test)]
fn text() -> String {
    use std::fmt::Write;

    let mut text = "\
# The settings of ACEvoPerf. Put false behind a fix to switch it off, or behind
# all to switch off its whole group. It counts from the next start of the game.
# To be rid of the mod, delete the folder this file is in.
"
    .to_owned();
    for group in &GROUPS {
        write!(text, "\n[{}]\nall = true\n", group.name).unwrap();
        for fix in group.fixes {
            let switch = format!("{} = true", fix.name);
            writeln!(text, "{switch:<26}# {}", fix.does).unwrap();
        }
    }
    text
}

#[cfg(test)]
mod tests;
