//! Matching package paths against a glob the way Python's `fnmatch` does on
//! Windows.

/// Whether `text` matches `pattern`, ignoring letter case and with `/` taken
/// as `\` on both sides, as `fnmatch` does on Windows. A `*` matches any run
/// of characters, backslashes included, a `?` matches one character, and a
/// class such as `[0-9]` or `[!a]` matches one character it holds or, after
/// the `!`, one it leaves out. A `[` with no `]` after it, and every other
/// character, matches only itself.
pub fn matches(pattern: &str, text: &str) -> bool {
    matches_folded(&tokens(&fold(pattern)), &fold(text))
}

/// One piece of a pattern.
enum Token {
    /// A `*`, any run of characters.
    Star,
    One(Single),
}

/// A piece that matches exactly one character.
enum Single {
    Any,
    Char(char),
    Class {
        negated: bool,
        ranges: Vec<(char, char)>,
    },
}

impl Single {
    fn matches(&self, found: char) -> bool {
        match self {
            Self::Any => true,
            Self::Char(wanted) => *wanted == found,
            Self::Class { negated, ranges } => {
                ranges
                    .iter()
                    .any(|(low, high)| (*low..=*high).contains(&found))
                    != *negated
            }
        }
    }
}

/// The pattern's pieces, read as `fnmatch` reads them.
fn tokens(pattern: &[char]) -> Vec<Token> {
    let mut tokens = Vec::new();
    // Each pass takes at least one character off the front, so the walk always ends.
    let mut left = pattern;
    while let Some((&char, after)) = left.split_first() {
        left = after;
        tokens.push(match char {
            '*' => Token::Star,
            '?' => Token::One(Single::Any),
            '[' => match class(after) {
                Some((class, used)) => {
                    left = after.get(used..).unwrap_or_default();
                    Token::One(class)
                }
                None => Token::One(Single::Char('[')),
            },
            _ => Token::One(Single::Char(char)),
        });
    }
    tokens
}

/// The class that follows a `[`, with how many characters it took up to and
/// including its `]`, or none where no `]` closes it. A `]` first in the
/// class, after any `!`, is one of its members, and so is a `-` at either
/// end.
fn class(rest: &[char]) -> Option<(Single, usize)> {
    let negated = rest.first() == Some(&'!');
    let start = usize::from(negated);
    let search = start + usize::from(rest.get(start) == Some(&']'));
    let close = search + rest.get(search..)?.iter().position(|&char| char == ']')?;
    let body = rest.get(start..close)?;
    let mut ranges = Vec::new();
    // Each pass takes one member off the front, so the walk always ends.
    let mut left = body;
    while let Some((&low, after)) = left.split_first() {
        if let ['-', high, rest @ ..] = after {
            ranges.push((low, *high));
            left = rest;
        } else {
            ranges.push((low, low));
            left = after;
        }
    }
    Some((Single::Class { negated, ranges }, close + 1))
}

/// The characters of `text` lowercased, with `/` turned into `\`.
fn fold(text: &str) -> Vec<char> {
    text.to_lowercase()
        .chars()
        .map(|char| if char == '/' { '\\' } else { char })
        .collect()
}

/// Matches with one step back at a time to the last `*`, which lets that
/// star take one more character whenever what follows it fails.
fn matches_folded(mut pattern: &[Token], mut text: &[char]) -> bool {
    // the pattern after the last star and the text that star stopped at
    let mut retry: Option<(&[Token], &[char])> = None;
    loop {
        match (pattern.split_first(), text.split_first()) {
            (Some((Token::Star, after_star)), _) => {
                retry = Some((after_star, text));
                pattern = after_star;
            }
            (Some((Token::One(wanted), pattern_rest)), Some((&found, text_rest)))
                if wanted.matches(found) =>
            {
                pattern = pattern_rest;
                text = text_rest;
            }
            (None, None) => return true,
            (Some(_) | None, Some(_) | None) => {
                let Some((after_star, at)) = retry else {
                    return false;
                };
                let Some((_, rest)) = at.split_first() else {
                    return false;
                };
                retry = Some((after_star, rest));
                pattern = after_star;
                text = rest;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pattern_without_wildcards_matches_only_the_same_text() {
        assert!(matches("content\\a.txt", "content\\a.txt"));
        assert!(!matches("content\\a.txt", "content\\a.txt2"));
        assert!(!matches("content\\a.txt", "content\\a.tx"));
        assert!(!matches("content\\a.txt", "content\\b.txt"));
    }

    #[test]
    fn letter_case_does_not_matter_on_either_side() {
        assert!(matches("CONTENT\\A.TXT", "content\\a.txt"));
        assert!(matches("content\\a.txt", "Content\\A.Txt"));
        assert!(matches("*.SCENE", "content\\tracks\\Eifel.Scene"));
    }

    #[test]
    fn a_forward_slash_matches_a_backslash() {
        assert!(matches("content/*", "content\\a\\b.txt"));
        assert!(matches("content\\*", "content/a.txt"));
        assert!(matches("content/a.txt", "content\\a.txt"));
    }

    #[test]
    fn empty_pattern_and_empty_text() {
        assert!(matches("", ""));
        assert!(!matches("", "a"));
        assert!(!matches("a", ""));
        assert!(matches("*", ""));
        assert!(matches("**", ""));
        assert!(!matches("?", ""));
    }

    #[test]
    fn a_star_matches_any_run_including_backslashes() {
        assert!(matches("*", "content\\cars\\a.txt"));
        assert!(matches("content\\*.txt", "content\\cars\\deep\\a.txt"));
        assert!(matches("content\\*", "content\\"));
        assert!(!matches("content\\*", "content"));
    }

    #[test]
    fn a_leading_star_matches_any_start() {
        assert!(matches(
            "*eifel.scene",
            "content\\tracks\\eifel\\eifel.scene"
        ));
        assert!(matches("*eifel.scene", "eifel.scene"));
        assert!(!matches("*eifel.scene", "content\\eifel.scene.bak"));
        assert!(!matches("*a", "bb"));
    }

    #[test]
    fn a_trailing_star_matches_any_end() {
        assert!(matches(
            "content\\tracks\\*",
            "content\\tracks\\eifel.scene"
        ));
        assert!(matches("abc*", "abc"));
        assert!(!matches("abc*", "xabc"));
        assert!(!matches("abc*", "ab"));
    }

    #[test]
    fn several_stars_backtrack_until_the_rest_fits() {
        assert!(matches("*a*b*c*", "xxaxxbxxcxx"));
        assert!(matches("a*b*c", "abc"));
        assert!(matches("a*b*c", "aXbYbZc"));
        assert!(!matches("a*b*c", "aXbYcZ"));
        assert!(matches("*.t*t", "content\\a.tit.txt"));
        assert!(matches("a**b", "ab"));
        assert!(!matches("*a*b", "ba"));
        assert!(matches("*ab", "aab"));
    }

    #[test]
    fn a_class_matches_one_character_of_its_ranges() {
        assert!(matches("*[0-9].mesh", "content\\cars\\body7.mesh"));
        assert!(!matches("*[0-9].mesh", "content\\cars\\body.mesh"));
        assert!(matches("*[0-9]", "ab12"));
        assert!(matches("[ab]", "b"));
        assert!(!matches("[ab]", "ab"));
        assert!(!matches("[ab]", ""));
        assert!(matches("[a-cx]", "x"));
        assert!(!matches("[a-cx]", "d"));
    }

    #[test]
    fn a_class_opened_with_a_bang_matches_what_it_leaves_out() {
        assert!(matches("[!a]b", "cb"));
        assert!(matches("[!a]b", "\\b"));
        assert!(!matches("[!a]b", "ab"));
        assert!(matches("*[!a].scene", "content\\eifel.scene"));
        assert!(!matches("*[!l].scene", "content\\eifel.scene"));
    }

    #[test]
    fn a_closing_bracket_first_in_a_class_is_one_of_its_members() {
        assert!(matches("[]a]", "]"));
        assert!(matches("[]a]", "a"));
        assert!(!matches("[]a]", "b"));
        assert!(matches("[!]]", "a"));
        assert!(!matches("[!]]", "]"));
    }

    #[test]
    fn a_dash_at_either_end_of_a_class_and_an_open_bracket_are_plain() {
        assert!(matches("[a-]", "-"));
        assert!(matches("[a-]", "a"));
        assert!(matches("[-a]", "-"));
        assert!(!matches("[-a]", "b"));
        assert!(matches("a[b", "a[b"));
        assert!(!matches("a[b", "ab"));
        assert!(matches("[", "["));
        assert!(matches("[!", "[!"));
    }

    #[test]
    fn a_reversed_range_matches_nothing() {
        assert!(!matches("[z-a]", "m"));
        assert!(!matches("[z-a]", "z"));
    }

    #[test]
    fn letter_case_does_not_matter_inside_a_class() {
        assert!(matches("[A-Z]x", "qX"));
        assert!(matches("[q]", "Q"));
    }

    #[test]
    fn a_question_mark_matches_exactly_one_character() {
        assert!(matches("a?c", "abc"));
        assert!(matches("a?c", "a\\c"));
        assert!(!matches("a?c", "ac"));
        assert!(!matches("a?c", "abbc"));
        assert!(matches("??", "\u{e9}\u{20ac}"));
        assert!(!matches("???", "\u{e9}\u{20ac}"));
        assert!(matches("*?", "a"));
        assert!(!matches("*?", ""));
    }
}
