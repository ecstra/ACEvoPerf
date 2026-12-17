//! Tells the player once, in a message box from a thread of the mod's own,
//! that the mod is off on a game version it does not know. The stamps the
//! player was told about are remembered under `LOCALAPPDATA`, so a later
//! launch on the same version stays quiet. It only reads and writes files
//! and shows the box inside the game, so a launch of the game proves it,
//! beside the tests of `acevo_core::unsupported`.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::thread::{self, JoinHandle};

use acevo_core::unsupported::{TITLE, message, remembered_line, told_before, version_in};
use acevo_hook::dialog;

use crate::MOD;

/// The file of stamps the player was told about, under the mod's own
/// folder in `LOCALAPPDATA`.
const REMEMBERED: &str = "unsupported_versions.txt";

/// The thread that tells the player, which ends once the box is closed.
static TELLER: OnceLock<JoinHandle<()>> = OnceLock::new();

/// Tells the player about the game at `exe`, whose stamp the mod does not
/// know, unless they were told about it before. Returns at once.
pub(crate) fn tell(exe: PathBuf, stamp: u32) {
    let spawned = thread::Builder::new()
        .name("acevo unsupported version".to_owned())
        .spawn(move || run(&exe, stamp));
    match spawned {
        Ok(thread) => {
            if TELLER.set(thread).is_err() {
                MOD.warning("the player was already being told about this game version");
            }
        }
        Err(error) => MOD.warning(&format!(
            "could not start telling the player this game version is unsupported, {error}"
        )),
    }
}

fn run(exe: &Path, stamp: u32) {
    let remembered = std::env::var_os("LOCALAPPDATA")
        .map(|folder| PathBuf::from(folder).join("ACEvoPerf").join(REMEMBERED));
    if let Some(path) = &remembered
        && told_before(&read_remembered(path), stamp)
    {
        MOD.info(
            "the player was told before that ACEvoPerf is off on this game version, so no message box",
        );
        return;
    }
    let version = match File::open(exe).and_then(version_in) {
        Ok(version) => version,
        Err(error) => {
            MOD.warning(&format!(
                "could not read the game's version from its exe, {error}, so the box names the exe stamp"
            ));
            None
        }
    };
    match remembered.as_deref().map(|path| remember(path, stamp)) {
        Some(Ok(())) => {}
        Some(Err(error)) => MOD.warning(&format!(
            "could not remember telling the player, {error}, so the box shows again next launch"
        )),
        None => MOD.warning("LOCALAPPDATA is not set, so the box shows again next launch"),
    }
    MOD.info(&format!(
        "a message box tells the player once that ACEvoPerf is off on game version {}",
        version.as_deref().unwrap_or("unknown")
    ));
    dialog::show_information(TITLE, &message(version.as_deref(), stamp));
}

/// The remembered stamps, nothing where the file is not there yet.
fn read_remembered(path: &Path) -> String {
    match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) => {
            if error.kind() != io::ErrorKind::NotFound {
                MOD.warning(&format!(
                    "could not read the game versions the player was told about, {error}"
                ));
            }
            String::new()
        }
    }
}

fn remember(path: &Path, stamp: u32) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?
        .write_all(remembered_line(stamp).as_bytes())
}
