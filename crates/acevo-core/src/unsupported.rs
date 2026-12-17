//! What the player is told once when the game's version is one the mod
//! does not know: the message box's text, the game version found in the
//! exe's own text, and the stamps the player was already told about.

use std::io::{self, Read};

/// The message box's title.
pub const TITLE: &str = "ACEvoPerf";

/// Where an update for a new game version comes out.
pub const RELEASES: &str = "https://github.com/ecstra/ACEvoPerf/releases";

/// What follows the version in the exe's text, as in `0.10.2+release.122`.
const MARKER: &[u8] = b"+release.";

/// How much of the exe is read at a time.
const PIECE: usize = 1 << 20;

/// The bytes kept from one piece to the next, room for a version and its
/// marker split between them.
const CARRY: usize = 64;

/// The message box's text, naming the version where it was found and the
/// exe stamp where it was not.
pub fn message(version: Option<&str>, stamp: u32) -> String {
    let which = match version {
        Some(version) => format!("this game version, {version}"),
        None => format!("this game version, whose exe stamp is {stamp:#010X}"),
    };
    format!(
        "ACEvoPerf is off on {which}. The game runs normally without it.\n\n\
         An update for this version will follow at {RELEASES}"
    )
}

/// The game version the exe carries in its text, such as `0.10.2` from
/// `0.10.2+release.122`, read a piece at a time.
pub fn version_in(reader: impl Read) -> io::Result<Option<String>> {
    version_in_pieces(reader, PIECE)
}

fn version_in_pieces(mut reader: impl Read, piece: usize) -> io::Result<Option<String>> {
    let mut chunk = vec![0; piece.max(1)];
    let mut window: Vec<u8> = Vec::with_capacity(chunk.len() + CARRY);
    loop {
        let read = reader.read(&mut chunk)?;
        if read == 0 {
            return Ok(None);
        }
        window.extend_from_slice(chunk.get(..read).unwrap_or_default());
        if let Some(version) = find_version(&window) {
            return Ok(Some(version));
        }
        let spent = window.len().saturating_sub(CARRY);
        window.drain(..spent);
    }
}

/// The first version in `bytes` with a build number after its marker.
fn find_version(bytes: &[u8]) -> Option<String> {
    let mut from = 0;
    while let Some(found) = bytes
        .get(from..)?
        .windows(MARKER.len())
        .position(|window| window == MARKER)
    {
        let at = from + found;
        from = at + 1;
        if !bytes.get(at + MARKER.len()).is_some_and(u8::is_ascii_digit) {
            continue;
        }
        let before = bytes.get(..at).unwrap_or_default();
        let begin = before
            .iter()
            .rposition(|&byte| !(byte.is_ascii_digit() || byte == b'.'))
            .map_or(0, |index| index + 1);
        let text = before.get(begin..).unwrap_or_default();
        let digits = text
            .iter()
            .position(u8::is_ascii_digit)
            .and_then(|first| text.get(first..))
            .unwrap_or_default();
        if is_version(digits) {
            return Some(String::from_utf8_lossy(digits).into_owned());
        }
    }
    None
}

/// Numbers joined by single dots, at least two of them.
fn is_version(text: &[u8]) -> bool {
    text.contains(&b'.')
        && text.last().is_some_and(u8::is_ascii_digit)
        && !text.windows(2).any(|pair| pair == b"..")
}

/// Whether the remembered text holds `stamp`, one stamp a line.
pub fn told_before(remembered: &str, stamp: u32) -> bool {
    remembered
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            let hex = line
                .strip_prefix("0x")
                .or_else(|| line.strip_prefix("0X"))?;
            u32::from_str_radix(hex, 16).ok()
        })
        .any(|remembered| remembered == stamp)
}

/// The line that remembers `stamp`.
pub fn remembered_line(stamp: u32) -> String {
    format!("{stamp:#010X}\n")
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;

    const EXE: &[u8] = b"MZ\0junk\0v4 = 0.10.1\0{}+release.{}\0x0.10.2+release.122\0more text";

    #[test]
    fn the_message_names_the_version_and_the_releases_page() {
        assert_eq!(
            message(Some("0.10.2"), 0x6B22_C5E3),
            "ACEvoPerf is off on this game version, 0.10.2. The game runs normally without it.\n\n\
             An update for this version will follow at https://github.com/ecstra/ACEvoPerf/releases"
        );
    }

    #[test]
    fn the_message_names_the_exe_stamp_where_no_version_was_found() {
        assert_eq!(
            message(None, 0x6B22_C5E3),
            "ACEvoPerf is off on this game version, whose exe stamp is 0x6B22C5E3. The game runs normally without it.\n\n\
             An update for this version will follow at https://github.com/ecstra/ACEvoPerf/releases"
        );
    }

    #[test]
    fn the_version_is_the_one_before_the_release_marker() {
        assert_eq!(
            version_in(Cursor::new(EXE)).unwrap().as_deref(),
            Some("0.10.2")
        );
    }

    #[test]
    fn a_version_split_across_two_pieces_is_still_found() {
        for piece in 1..=EXE.len() {
            assert_eq!(
                version_in_pieces(Cursor::new(EXE), piece)
                    .unwrap()
                    .as_deref(),
                Some("0.10.2"),
                "with pieces of {piece} bytes"
            );
        }
    }

    #[test]
    fn a_marker_with_no_version_or_no_build_after_it_is_no_version() {
        assert_eq!(
            version_in(Cursor::new(b"{}+release.{} and .+release.5")).unwrap(),
            None
        );
        assert_eq!(version_in(Cursor::new(b"text 1.2+release.")).unwrap(), None);
        assert_eq!(version_in(Cursor::new(b"7+release.3")).unwrap(), None);
        assert_eq!(version_in(Cursor::new(b"")).unwrap(), None);
    }

    #[test]
    fn a_version_runs_from_its_first_digit() {
        assert_eq!(
            version_in(Cursor::new(b"..1.2.3+release.9"))
                .unwrap()
                .as_deref(),
            Some("1.2.3")
        );
        assert_eq!(
            version_in(Cursor::new(b"build 1..2+release.9 then 4.5+release.6"))
                .unwrap()
                .as_deref(),
            Some("4.5")
        );
    }

    #[test]
    fn stamps_are_remembered_one_a_line_and_other_lines_are_nothing() {
        let remembered = "0x6B22C5E3\nhello\n0x1\n  0x00ABCDEF  \n0x6b1bdfe2\n";
        assert!(told_before(remembered, 0x6B22_C5E3));
        assert!(told_before(remembered, 0x1));
        assert!(told_before(remembered, 0x00AB_CDEF));
        assert!(told_before(remembered, 0x6B1B_DFE2));
        assert!(!told_before(remembered, 0x2));
        assert!(!told_before("", 0x6B22_C5E3));
    }

    #[test]
    fn a_remembered_line_is_read_back_as_its_stamp() {
        assert_eq!(remembered_line(0x6B22_C5E3), "0x6B22C5E3\n");
        assert!(told_before(&remembered_line(0x0000_00FF), 0xFF));
    }

    #[test]
    #[ignore = "reads the installed game's exe through ACEVO_GAME_DIR, run by hand with --ignored"]
    fn the_installed_game_names_its_version() {
        let game =
            std::env::var_os("ACEVO_GAME_DIR").expect("ACEVO_GAME_DIR names the game folder");
        let exe =
            std::fs::File::open(std::path::Path::new(&game).join("AssettoCorsaEVO.exe")).unwrap();
        let started = std::time::Instant::now();
        let version = version_in(exe).unwrap();
        let took = started.elapsed();
        assert!(
            version
                .as_deref()
                .is_some_and(|version| version.starts_with("0.10.")),
            "found {version:?} in {took:?}"
        );
        assert!(took.as_secs() < 5, "took {took:?}");
    }
}
