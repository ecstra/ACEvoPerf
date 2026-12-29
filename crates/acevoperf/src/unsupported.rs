//! Tells the player once, in a message box from a thread of the mod's own,
//! that the mod is off on a game version it does not know. The stamps the
//! player was told about are remembered in the mod's folder, so a later
//! launch on the same version stays quiet. It only reads and writes files
//! and shows the box inside the game, so a launch proves it, beside the tests
//! of `acevo_core::unsupported`.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::thread::{self, JoinHandle};

use acevo_core::unsupported::{TITLE, message, remembered_line, told_before, version_in};
use acevo_hook::dialog;

use crate::MOD;

/// The file of stamps the player was told about, in the mod's own folder.
const REMEMBERED: &str = "unsupported_versions.txt";

/// The thread that tells the player, which ends once the box is closed.
static TELLER: OnceLock<JoinHandle<()>> = OnceLock::new();

/// Tells the player about the game at `exe`, whose stamp the mod does not
/// know, unless they were told about it before. Returns at once.
pub(crate) fn tell(exe: PathBuf, stamp: u32, own: &Path) {
    let remembered = own.join(REMEMBERED);
    let spawned = thread::Builder::new()
        .name("acevo unsupported version".to_owned())
        .spawn(move || run(&exe, stamp, &remembered));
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

fn run(exe: &Path, stamp: u32, remembered: &Path) {
    if told_before(&read_remembered(remembered), stamp) {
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
    if let Err(error) = remember(remembered, stamp) {
        MOD.warning(&format!(
            "could not remember telling the player, {error}, so the box shows again next launch"
        ));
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
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?
        .write_all(remembered_line(stamp).as_bytes())
}
