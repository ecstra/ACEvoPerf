//! Puts the files of a build where they go in the game's folder, and into the
//! zip a player gets.

use std::fmt::Write;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::Outcome;
use crate::build::{self, Kind};

/// The text of each licence in the folder `licences`, with what of the mod it
/// is for and the crates that brings along.
const LICENCES: [(&str, &str, &[&str]); 5] = [
    ("rust", "Rust's standard library", &[]),
    ("mimalloc", "mimalloc, the memory allocator", &[]),
    (
        "mimalloc-rust",
        "libmimalloc-sys, which builds mimalloc for Rust",
        &["libmimalloc-sys"],
    ),
    (
        "windows-rs",
        "windows-sys and windows-link, Microsoft's bindings to Windows",
        &["windows-sys", "windows-link"],
    ),
    ("thiserror", "thiserror", &["thiserror"]),
];

/// One file, by its place in the game's folder.
type File = (&'static str, Vec<u8>);

/// The version of the mod, which this crate shares with all others.
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Builds the mod, lays its files out and packs them.
pub(crate) fn zip() -> Outcome<PathBuf> {
    check_changelog(VERSION, &build::root())?;
    let folder = lay_out(Kind::Player)?;
    let zip = build::target().join(format!("ACEvoPerf-{VERSION}.zip"));
    pack(&folder, &zip)?;
    Ok(zip)
}

/// Fails where this version is a release and the changelog in this folder does
/// not begin with it. A version with a mark such as `-dev` is none.
fn check_changelog(version: &str, folder: &Path) -> Outcome<()> {
    if version.contains('-') {
        return Ok(());
    }
    let text = fs::read_to_string(folder.join("CHANGELOG.md"))
        .map_err(|error| format!("{version} is a release without a CHANGELOG.md, {error}"))?;
    let newest = text.lines().find_map(|line| line.strip_prefix("## "));
    let newest = newest.and_then(|entry| entry.split_whitespace().next());
    if newest == Some(version) {
        Ok(())
    } else {
        let newest = newest.unwrap_or("no version");
        Err(format!("this is {version}, but CHANGELOG.md begins with {newest}").into())
    }
}

/// Packs the files of the mod in this folder.
fn pack(folder: &Path, zip: &Path) -> Outcome<()> {
    let packed = tar()?
        .current_dir(folder)
        .args(["-a", "-c", "-f"])
        .arg(zip)
        .args(["dstorage.dll", "acevoperf"])
        .status()?;
    if packed.success() {
        Ok(())
    } else {
        Err("Windows' tar could not pack the zip".into())
    }
}

/// The one that comes with Windows, which knows zips.
fn tar() -> Outcome<Command> {
    let system = std::env::var("SystemRoot")?;
    let tar = Path::new(&system).join("System32").join("tar.exe");
    Ok(Command::new(tar))
}

/// Builds the mod and lays its files out as they go into the game's folder.
/// The symbols, without which a crash cannot be read, go beside that and never
/// into it, since they are full of this machine's folders.
pub(crate) fn lay_out(kind: Kind) -> Outcome<PathBuf> {
    let built = build::run(kind)?;
    let name = match kind {
        Kind::Player => "player",
        Kind::Test => "test-build",
    };
    let folder = build::target().join(name);
    lay(&files(&built)?, &private_words(), &folder)?;
    let symbols = build::target().join("symbols").join(name);
    fs::create_dir_all(&symbols)?;
    for file in ["dstorage.pdb", "acevoperf.pdb"] {
        fs::copy(built.join(file), symbols.join(file))?;
    }
    Ok(folder)
}

/// Puts the files into this folder and takes out what was there. Where one of
/// them holds one of these words it does neither.
fn lay(files: &[File], words: &[String], folder: &Path) -> Outcome<()> {
    check(files, words)?;
    if folder.exists() {
        fs::remove_dir_all(folder)?;
    }
    for (place, bytes) in files {
        let file = folder.join(place);
        fs::create_dir_all(file.parent().unwrap_or(folder))?;
        fs::write(file, bytes)?;
    }
    Ok(())
}

/// All that goes into the game's folder.
fn files(built: &Path) -> Outcome<Vec<File>> {
    let own = build::root().join("crates").join("acevoperf");
    Ok(vec![
        ("dstorage.dll", fs::read(built.join("dstorage.dll"))?),
        (
            "acevoperf/acevoperf.dll",
            fs::read(built.join("acevoperf.dll"))?,
        ),
        (
            "acevoperf/acevoperf.toml",
            for_windows(&fs::read_to_string(own.join("acevoperf.toml"))?),
        ),
        (
            "acevoperf/readme.txt",
            for_windows(&fs::read_to_string(own.join("readme.txt"))?),
        ),
        ("acevoperf/licences.txt", for_windows(&licences()?)),
    ])
}

/// A text with Windows' line ends, whatever git wrote it with.
fn for_windows(text: &str) -> Vec<u8> {
    text.replace("\r\n", "\n")
        .replace('\n', "\r\n")
        .into_bytes()
}

/// The mod's own licence and those of all that is built into it.
fn licences() -> Outcome<String> {
    let root = build::root();
    let mut text = fs::read_to_string(root.join("LICENSE"))?;
    for (file, what, _) in LICENCES {
        let licence = fs::read_to_string(root.join("licences").join(format!("{file}.txt")))?;
        let line = "=".repeat(78);
        write!(
            text,
            "\n\n{line}\nThe mod holds {what}, under this licence.\n\n{licence}"
        )?;
    }
    Ok(text)
}

/// What no file a player gets may hold, the builder's name and the folder all
/// users of Windows have theirs in.
fn private_words() -> Vec<String> {
    let mut words = vec![r"\Users\".to_owned(), "/Users/".to_owned()];
    words.extend(
        std::env::var("USERNAME")
            .ok()
            .filter(|name| !name.is_empty()),
    );
    words
}

/// Fails where a file holds one of these words, in either way Windows writes
/// text and in capitals or not.
fn check(files: &[File], words: &[String]) -> Outcome<()> {
    for (place, bytes) in files {
        let bytes = bytes.to_ascii_lowercase();
        for word in words {
            let narrow = word.to_lowercase().into_bytes();
            let wide: Vec<u8> = word
                .to_lowercase()
                .encode_utf16()
                .flat_map(u16::to_le_bytes)
                .collect();
            let holds = |word: &[u8]| bytes.windows(word.len()).any(|part| part == word);
            if holds(&narrow) || holds(&wide) {
                return Err(format!("{place} holds {word}, which nobody may see").into());
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_with_the_builder_s_name_is_not_packed() {
        let words = ["Somebody".to_owned(), r"\Users\".to_owned()];
        let wide: Vec<u8> = "at SOMEBODY's"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        for bytes in [
            b"\0C:/x/somebody/y\0".to_vec(),
            wide,
            br"c:\users\else".to_vec(),
        ] {
            let error = check(&[("a.dll", bytes)], &words).unwrap_err();
            assert!(error.to_string().starts_with("a.dll holds "), "{error}");
        }
        let clean = [("a.dll", b"some body, users".to_vec()), ("b", Vec::new())];
        assert!(check(&clean, &words).is_ok());
    }

    /// A folder for one test, which nothing is in yet.
    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("xtask-{name}-{}", std::process::id()));
        if folder.exists() {
            fs::remove_dir_all(&folder).unwrap();
        }
        folder
    }

    #[test]
    fn a_release_needs_its_entry_on_top_of_the_changelog() {
        let at = folder("changelog");
        fs::create_dir_all(&at).unwrap();
        assert!(check_changelog("0.5.0-dev", &at).is_ok());
        let error = check_changelog("0.5.0", &at).unwrap_err().to_string();
        assert!(error.starts_with("0.5.0 is a release without a CHANGELOG.md"));
        for (text, newest) in [
            ("# Changelog\n\n## 0.5.0 (2026-12-31)\n\n## 0.4\n", None),
            ("# Changelog\r\n\r\n## 0.5.0\r\n", None),
            ("## 0.4\n\n## 0.5.0\n", Some("0.4")),
            ("## 0.5.0-dev\n", Some("0.5.0-dev")),
            ("# Changelog\n", Some("no version")),
        ] {
            fs::write(at.join("CHANGELOG.md"), text).unwrap();
            let error = check_changelog("0.5.0", &at)
                .err()
                .map(|error| error.to_string());
            let expected = newest
                .map(|newest| format!("this is 0.5.0, but CHANGELOG.md begins with {newest}"));
            assert_eq!(error, expected, "{text}");
        }
        fs::remove_dir_all(&at).unwrap();
    }

    #[test]
    fn this_version_has_its_entry_if_it_is_a_release() {
        check_changelog(VERSION, &build::root()).unwrap();
    }

    /// The files in a zip, by its own list.
    fn list(zip: &Path) -> Vec<String> {
        let list = tar().unwrap().arg("-tf").arg(zip).output().unwrap();
        String::from_utf8(list.stdout)
            .unwrap()
            .lines()
            .filter(|line| !line.ends_with('/'))
            .map(str::to_owned)
            .collect()
    }

    #[test]
    fn a_build_takes_the_place_of_the_last_and_one_with_a_name_in_it_does_not() {
        let at = folder("lay");
        let words = ["somebody".to_owned()];
        let old = [("acevoperf/old.txt", b"old".to_vec())];
        lay(&old, &words, &at).unwrap();
        let named = [("acevoperf/new.txt", b"by somebody".to_vec())];
        assert!(lay(&named, &words, &at).is_err());
        assert!(at.join("acevoperf/old.txt").exists());
        let new = [
            ("dstorage.dll", b"small".to_vec()),
            ("acevoperf/new.txt", b"new".to_vec()),
        ];
        lay(&new, &words, &at).unwrap();
        assert_eq!(fs::read(at.join("acevoperf/new.txt")).unwrap(), b"new");
        assert_eq!(fs::read(at.join("dstorage.dll")).unwrap(), b"small");
        assert!(!at.join("acevoperf/old.txt").exists());
        fs::remove_dir_all(&at).unwrap();
    }

    #[test]
    fn the_zip_holds_the_mod_as_it_goes_into_the_game_s_folder_and_no_more() {
        let at = folder("zip");
        let files = [
            ("dstorage.dll", b"small".to_vec()),
            ("acevoperf/acevoperf.dll", b"mod".to_vec()),
        ];
        lay(&files, &[], &at).unwrap();
        fs::write(at.join("beside.txt"), "not of the mod").unwrap();
        let zip = at.join("mod.zip");
        // a second one takes the place of the first
        for _ in 0..2 {
            pack(&at, &zip).unwrap();
            assert_eq!(list(&zip), ["dstorage.dll", "acevoperf/acevoperf.dll"]);
        }
        fs::remove_dir_all(at.join("acevoperf")).unwrap();
        assert!(pack(&at, &zip).is_err());
        fs::remove_dir_all(&at).unwrap();
    }

    #[test]
    fn the_words_to_look_for_are_the_builder_s_own() {
        let words = private_words();
        assert!(words.contains(&std::env::var("USERNAME").unwrap()));
        assert!(words.contains(&r"\Users\".to_owned()));
    }

    #[test]
    fn texts_end_their_lines_as_windows_does() {
        assert_eq!(for_windows("a\nb\r\nc"), b"a\r\nb\r\nc");
    }

    #[test]
    fn every_crate_built_into_the_mod_has_its_licence_in_the_zip() {
        let tree = Command::new(env!("CARGO"))
            .current_dir(build::root())
            .args(["tree", "--locked", "--offline", "--prefix", "none"])
            .args(["--edges", "normal,no-proc-macro", "--format", "{p}"])
            .args(["--package", "acevoperf", "--package", "loader"])
            .output()
            .unwrap();
        assert!(tree.status.success());
        let tree = String::from_utf8(tree.stdout).unwrap();
        let named: Vec<_> = LICENCES.iter().flat_map(|(_, _, crates)| *crates).collect();
        let mut others = 0;
        for line in tree.lines().filter(|line| !line.trim().is_empty()) {
            let name = line.split(' ').next().unwrap();
            // ours are named with their folder
            if line.contains(['\\', '/']) {
                continue;
            }
            others += 1;
            assert!(named.contains(&&name), "{name} has no licence in the zip");
        }
        assert!(others >= named.len());
        let text = licences().unwrap();
        for words in [
            "GNU GENERAL PUBLIC LICENSE",
            "Daan Leijen",
            "The Rust Project",
        ] {
            assert!(text.contains(words), "no {words}");
        }
    }
}
