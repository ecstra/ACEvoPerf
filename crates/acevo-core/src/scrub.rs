//! Takes what would name the player out of a log line before it is written:
//! the profile folder, the user name and the computer name, and under Proton
//! the Linux home folder and user name, each replaced by a placeholder.

/// The values to take out of each line and the placeholder each becomes.
#[derive(Debug, Default)]
pub struct Scrub {
    paths: Vec<(String, &'static str)>,
    words: Vec<(String, &'static str)>,
}

impl Scrub {
    pub fn new() -> Self {
        Self::default()
    }

    /// A folder, matched anywhere in a line whatever its letter case and
    /// whichever way its slashes lean, since Windows paths read either way.
    #[must_use]
    pub fn path(mut self, value: Option<&str>, placeholder: &'static str) -> Self {
        if let Some(folded) = folded_value(value) {
            self.paths.push((folded, placeholder));
            // The longer folder goes first, so one inside another leaves no tail.
            self.paths
                .sort_by_key(|(folded, _)| std::cmp::Reverse(folded.len()));
        }
        self
    }

    /// A name, matched whatever its letter case where it stands as a whole
    /// word, so a short name never eats part of another word.
    #[must_use]
    pub fn word(mut self, value: Option<&str>, placeholder: &'static str) -> Self {
        if let Some(folded) = folded_value(value) {
            self.words.push((folded, placeholder));
        }
        self
    }

    /// The scrub for this process, from the variables Windows sets and the
    /// ones Wine passes through from Linux.
    pub fn from_environment() -> Self {
        Self::from_variables(|name| std::env::var(name).ok())
    }

    /// The scrub from whatever `variable` answers for each name.
    pub fn from_variables(variable: impl Fn(&str) -> Option<String>) -> Self {
        Self::new()
            .path(variable("USERPROFILE").as_deref(), "%USERPROFILE%")
            .path(variable("HOME").as_deref(), "$HOME")
            .word(variable("USERNAME").as_deref(), "%USERNAME%")
            .word(variable("USER").as_deref(), "$USER")
            .word(variable("COMPUTERNAME").as_deref(), "%COMPUTERNAME%")
    }

    /// `text` with every folder taken out first, then every name.
    pub fn apply(&self, text: &str) -> String {
        let mut text = text.to_owned();
        for (folder, placeholder) in &self.paths {
            text = replace(&text, folder, placeholder, false);
        }
        for (name, placeholder) in &self.words {
            text = replace(&text, name, placeholder, true);
        }
        text
    }
}

/// A value folded for matching, or none for a value that is missing or
/// only spaces.
fn folded_value(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(fold)
}

/// `text` lowercased and with every `/` turned into `\`, one character for
/// one of the same size, so a match in the folded text sits at the same
/// byte offsets in the original.
fn fold(text: &str) -> String {
    text.chars()
        .map(|char| {
            if char == '/' {
                return '\\';
            }
            let mut lower = char.to_lowercase();
            match (lower.next(), lower.next()) {
                (Some(single), None) if single.len_utf8() == char.len_utf8() => single,
                (Some(_) | None, _) => char,
            }
        })
        .collect()
}

/// `text` with each match of the folded `needle` replaced, where a match
/// for a word stands with no letter or digit on either side.
fn replace(text: &str, needle: &str, placeholder: &str, whole_word: bool) -> String {
    let folded = fold(text);
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    for (start, found) in folded.match_indices(needle) {
        let end = start + found.len();
        let before = text.get(..start).and_then(|head| head.chars().next_back());
        let after = text.get(end..).and_then(|tail| tail.chars().next());
        let alone =
            !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric);
        if whole_word && !alone {
            continue;
        }
        out.push_str(text.get(copied..start).unwrap_or_default());
        out.push_str(placeholder);
        copied = end;
    }
    out.push_str(text.get(copied..).unwrap_or_default());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_profile_folder_goes_whatever_its_case_or_slashes() {
        let scrub = Scrub::new().path(Some(r"C:\Users\Jo Doe"), "%USERPROFILE%");
        assert_eq!(
            scrub.apply(r"saved to c:/users/jo doe/AppData/x and C:\USERS\JO DOE\y"),
            r"saved to %USERPROFILE%/AppData/x and %USERPROFILE%\y"
        );
    }

    #[test]
    fn a_name_goes_only_where_it_is_a_whole_word() {
        let scrub = Scrub::new().word(Some("dev"), "%USERNAME%");
        assert_eq!(
            scrub.apply("dev's GPU, device ok, DEV, devdev, [dev]"),
            "%USERNAME%'s GPU, device ok, %USERNAME%, devdev, [%USERNAME%]"
        );
    }

    #[test]
    fn a_name_at_either_end_of_the_line_goes_too() {
        let scrub = Scrub::new().word(Some("jo"), "%USERNAME%");
        assert_eq!(scrub.apply("jo"), "%USERNAME%");
        assert_eq!(scrub.apply("jo and jo"), "%USERNAME% and %USERNAME%");
    }

    #[test]
    fn the_linux_home_goes_in_its_own_spelling_and_through_wine_s_drive() {
        let scrub = Scrub::new().path(Some("/home/jo"), "$HOME");
        assert_eq!(
            scrub.apply(r"Z:\home\jo\.steam and /home/jo/x and z:/HOME/JO/y"),
            r"Z:$HOME\.steam and $HOME/x and z:$HOME/y"
        );
    }

    #[test]
    fn folders_go_before_names_so_a_name_inside_a_folder_leaves_no_part() {
        let scrub = Scrub::new()
            .word(Some("jo"), "%USERNAME%")
            .path(Some(r"C:\Users\jo"), "%USERPROFILE%");
        assert_eq!(
            scrub.apply(r"C:\Users\jo\x by jo"),
            r"%USERPROFILE%\x by %USERNAME%"
        );
    }

    #[test]
    fn the_longer_of_two_folders_goes_first() {
        let scrub = Scrub::new()
            .path(Some("/home/jo"), "$HOME")
            .path(Some(r"C:\Users\jo\AppData"), "%APPDATA%")
            .path(Some(r"C:\Users\jo"), "%USERPROFILE%");
        assert_eq!(
            scrub.apply(r"C:\Users\jo\AppData\x and C:\Users\jo\y"),
            r"%APPDATA%\x and %USERPROFILE%\y"
        );
    }

    #[test]
    fn each_variable_becomes_its_own_placeholder() {
        let scrub = Scrub::from_variables(|name| {
            match name {
                "USERPROFILE" => Some(r"C:\Users\jo"),
                "HOME" => Some("/home/sam"),
                "USERNAME" => Some("jo"),
                "USER" => Some("sam"),
                "COMPUTERNAME" => Some("RIG"),
                _ => None,
            }
            .map(str::to_owned)
        });
        assert_eq!(
            scrub.apply(r"C:\Users\jo\x /home/sam/y jo sam rig"),
            r"%USERPROFILE%\x $HOME/y %USERNAME% $USER %COMPUTERNAME%"
        );
    }

    #[test]
    fn the_real_profile_folder_is_read_from_the_environment() {
        if let Ok(profile) = std::env::var("USERPROFILE") {
            assert_eq!(Scrub::from_environment().apply(&profile), "%USERPROFILE%");
        }
    }

    #[test]
    fn a_letter_whose_lowercase_takes_fewer_bytes_keeps_the_text_whole() {
        let scrub = Scrub::new().word(Some("jo"), "%USERNAME%");
        assert_eq!(scrub.apply("\u{212a} jo"), "\u{212a} %USERNAME%");
    }

    #[test]
    fn a_missing_or_empty_value_scrubs_nothing() {
        let scrub = Scrub::new()
            .path(None, "%USERPROFILE%")
            .path(Some(""), "%USERPROFILE%")
            .word(Some("  "), "%USERNAME%")
            .word(None, "%USERNAME%");
        assert_eq!(scrub.apply("C:\\Users\\jo and jo"), "C:\\Users\\jo and jo");
    }

    #[test]
    fn a_name_with_letters_outside_ascii_goes_in_any_case() {
        let scrub = Scrub::new().word(Some("jörg"), "%USERNAME%");
        assert_eq!(
            scrub.apply("Jörg, JÖRG, jörg and ö"),
            "%USERNAME%, %USERNAME%, %USERNAME% and ö"
        );
    }
}
