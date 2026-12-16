//! The game's folder and its running process, which every command that
//! reads or writes the game's files needs.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use thiserror::Error;

/// The game's exe, in its folder and in the process list.
pub const EXE: &str = "AssettoCorsaEVO.exe";

/// The environment variable that names the game folder.
pub const FOLDER_VARIABLE: &str = "ACEVO_GAME_DIR";

/// Why the game folder could not be found.
#[derive(Debug, Error)]
pub enum GameError {
    #[error("set {FOLDER_VARIABLE} to the game folder, or pass --game")]
    NoFolder,
    #[error("{} holds no {EXE}", .0.display())]
    NotTheGame(PathBuf),
}

/// The game folder, `--game` where given, else `ACEVO_GAME_DIR`, checked to
/// hold the game's exe.
pub fn folder(option: Option<&Path>, variable: Option<OsString>) -> Result<PathBuf, GameError> {
    let folder = match (option, variable) {
        (Some(path), _) => path.to_path_buf(),
        (None, Some(value)) if !value.is_empty() => PathBuf::from(value),
        (None, Some(_) | None) => return Err(GameError::NoFolder),
    };
    if folder.join(EXE).is_file() {
        Ok(folder)
    } else {
        Err(GameError::NotTheGame(folder))
    }
}

/// The process ids of the game in the output of
/// `tasklist /fo csv /nh`, a quoted name then a quoted id on each line.
pub fn pids_in_tasklist(output: &str) -> Vec<u32> {
    output
        .lines()
        .filter_map(|line| {
            let mut fields = line.trim().split("\",\"");
            let name = fields.next()?.strip_prefix('"')?;
            let pid = fields.next()?;
            if name.eq_ignore_ascii_case(EXE) {
                pid.parse().ok()
            } else {
                None
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn game_folder(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("acevo-tools-game-{}-{name}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join(EXE), b"MZ").unwrap();
        folder
    }

    #[test]
    fn the_option_wins_over_the_variable() {
        let option = game_folder("option");
        let variable = game_folder("variable");
        assert_eq!(
            folder(Some(&option), Some(variable.clone().into_os_string())).unwrap(),
            option
        );
        assert_eq!(
            folder(None, Some(variable.clone().into_os_string())).unwrap(),
            variable
        );
        fs::remove_dir_all(option).unwrap();
        fs::remove_dir_all(variable).unwrap();
    }

    #[test]
    fn no_folder_or_an_empty_variable_is_refused() {
        assert!(matches!(folder(None, None), Err(GameError::NoFolder)));
        assert!(matches!(
            folder(None, Some(OsString::new())),
            Err(GameError::NoFolder)
        ));
    }

    #[test]
    fn a_folder_without_the_game_is_refused() {
        let empty =
            std::env::temp_dir().join(format!("acevo-tools-game-{}-none", std::process::id()));
        fs::create_dir_all(&empty).unwrap();
        assert!(matches!(
            folder(Some(&empty), None),
            Err(GameError::NotTheGame(path)) if path == empty
        ));
        fs::remove_dir_all(empty).unwrap();
    }

    #[test]
    fn tasklist_lines_name_the_games_processes() {
        let output = "\r\n\"AssettoCorsaEVO.exe\",\"139452\",\"Console\",\"1\",\"5,321,004 K\"\r\n\
                      \"explorer.exe\",\"4410\",\"Console\",\"1\",\"201,224 K\"\r\n\
                      \"assettocorsaevo.EXE\",\"7\",\"Console\",\"1\",\"1 K\"\r\n\
                      \"AssettoCorsaEVO.exe\",\"x\",\"Console\",\"1\",\"1 K\"\r\n\
                      AssettoCorsaEVO.exe,12\r\n";
        assert_eq!(pids_in_tasklist(output), vec![139_452, 7]);
    }

    #[test]
    fn no_game_running_gives_none() {
        let output = "INFO: No tasks are running which match the specified criteria.\r\n";
        assert_eq!(pids_in_tasklist(output), Vec::<u32>::new());
    }
}
