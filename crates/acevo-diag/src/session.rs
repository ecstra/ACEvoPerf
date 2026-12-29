//! A development build's own folder, `%LOCALAPPDATA%\ACEvoPerf`, which holds
//! the experiment file and one session folder per launch, so nothing but the
//! mod's log lands in the game folder. Under Proton it sits in the game's
//! prefix.

use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};

use acevo_core::log::LocalDateTime;

/// The home folder's name under `LOCALAPPDATA`.
const HOME: &str = "ACEvoPerf";

/// The most launches one second takes before a session folder gives up,
/// far more than a person makes.
const SESSIONS_PER_SECOND: u32 = 1000;

/// The development build's home, from the value of `LOCALAPPDATA`, none
/// where it is not set.
pub fn home(local_app_data: Option<OsString>) -> Option<PathBuf> {
    local_app_data
        .filter(|value| !value.is_empty())
        .map(|value| PathBuf::from(value).join(HOME))
}

/// A session folder's name for a launch at `at`, which sorts by time.
pub fn folder_name(at: LocalDateTime) -> String {
    format!(
        "{:04}{:02}{:02}-{:02}{:02}{:02}",
        at.year, at.month, at.day, at.time.hour, at.time.minute, at.time.second
    )
}

/// Makes this launch's folder under `home\sessions`, with `-1`, `-2` and so
/// on after its name where a launch in the same second took it.
pub fn create(home: &Path, at: LocalDateTime) -> io::Result<PathBuf> {
    let sessions = home.join("sessions");
    std::fs::create_dir_all(&sessions)?;
    let name = folder_name(at);
    for suffix in 0..SESSIONS_PER_SECOND {
        let folder = if suffix == 0 {
            sessions.join(&name)
        } else {
            sessions.join(format!("{name}-{suffix}"))
        };
        match std::fs::create_dir(&folder) {
            Ok(()) => return Ok(folder),
            // #[gamma::skip(match_guard, reason = "Windows fails here for no other reason a test can bring about, once the folder above is there")]
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        format!("every session folder named {name} is taken"),
    ))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use acevo_core::log::WallClock;

    use super::*;

    fn at() -> LocalDateTime {
        LocalDateTime {
            year: 2026,
            month: 1,
            day: 2,
            time: WallClock {
                hour: 3,
                minute: 4,
                second: 5,
                millis: 6,
            },
        }
    }

    fn scratch(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("acevo-diag-session-{name}-{}", std::process::id()));
        if folder.exists() {
            fs::remove_dir_all(&folder).unwrap();
        }
        folder
    }

    #[test]
    fn the_home_sits_under_local_app_data() {
        assert_eq!(
            home(Some(OsString::from(r"C:\Users\jo\AppData\Local"))),
            Some(PathBuf::from(r"C:\Users\jo\AppData\Local\ACEvoPerf"))
        );
        assert_eq!(home(None), None);
        assert_eq!(home(Some(OsString::new())), None);
    }

    #[test]
    fn a_session_folder_is_named_by_its_date_and_time() {
        assert_eq!(folder_name(at()), "20260102-030405");
    }

    #[test]
    fn each_launch_gets_a_folder_of_its_own_even_in_the_same_second() {
        let home = scratch("create");
        let first = create(&home, at()).unwrap();
        let second = create(&home, at()).unwrap();
        let third = create(&home, at()).unwrap();
        assert_eq!(first, home.join("sessions").join("20260102-030405"));
        assert_eq!(second, home.join("sessions").join("20260102-030405-1"));
        assert_eq!(third, home.join("sessions").join("20260102-030405-2"));
        assert!(first.is_dir() && second.is_dir() && third.is_dir());
        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn a_home_that_cannot_be_made_fails() {
        let home = scratch("blocked");
        fs::create_dir_all(home.parent().unwrap()).unwrap();
        fs::write(&home, b"a file where the folder would go").unwrap();
        assert!(create(&home, at()).is_err());
        fs::remove_file(home).unwrap();
    }
}
