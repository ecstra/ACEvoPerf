//! The mod's log, `acevo_perf.log` in the game folder, one fresh file per
//! launch, each line opening with the local time the way the game's own log
//! does, so the two line up.

use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, PoisonError};

use crate::scrub::Scrub;

/// Moves the last launch's log at `path` to `<name>.previous.log`, replacing
/// the one before it, and answers whether there was one to move.
fn keep_previous(path: &Path) -> io::Result<bool> {
    if !path.exists() {
        return Ok(false);
    }
    // Windows' rename replaces a file already at the new name.
    std::fs::rename(path, path.with_extension("previous.log"))?;
    Ok(true)
}

/// A local time of day to the millisecond.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WallClock {
    pub hour: u16,
    pub minute: u16,
    pub second: u16,
    pub millis: u16,
}

/// A local date with its time of day.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocalDateTime {
    pub year: u16,
    pub month: u16,
    pub day: u16,
    pub time: WallClock,
}

/// One line of the log, as the game's own log writes its time.
pub fn format_line(at: WallClock, message: &str) -> String {
    format!(
        "[{:02}:{:02}:{:02}.{:03}] {message}\n",
        at.hour, at.minute, at.second, at.millis
    )
}

/// A log file, the clock its lines are stamped with and what each line is
/// scrubbed of.
pub struct Log {
    files: Mutex<Files>,
    path: PathBuf,
    clock: fn() -> WallClock,
    scrub: Scrub,
}

/// The log and its copy, behind one lock, so a line reaches both or a copy
/// starts between two lines and never inside one.
struct Files {
    log: Option<File>,
    copy: Option<File>,
}

impl Files {
    /// Writes `text` to each file, dropping a file that refuses it.
    fn write(&mut self, text: &str) {
        for file in [&mut self.log, &mut self.copy] {
            if let Some(open) = file.as_mut()
                && open.write_all(text.as_bytes()).is_err()
            {
                *file = None;
            }
        }
    }
}

impl Log {
    /// Creates the file at `path`, emptying the last launch's.
    pub fn create(path: &Path, clock: fn() -> WallClock) -> io::Result<Log> {
        Self::create_scrubbed(path, clock, Scrub::new())
    }

    /// Creates the file at `path`, every line scrubbed with `scrub`.
    pub fn create_scrubbed(path: &Path, clock: fn() -> WallClock, scrub: Scrub) -> io::Result<Log> {
        Ok(Log {
            files: Mutex::new(Files {
                log: Some(File::create(path)?),
                copy: None,
            }),
            path: path.to_path_buf(),
            clock,
            scrub,
        })
    }

    /// Copies what the log holds so far to `copy`, and writes every later
    /// line there too.
    pub fn copy_to(&self, copy: &Path) -> io::Result<()> {
        let mut files = self.files.lock().unwrap_or_else(PoisonError::into_inner);
        std::fs::copy(&self.path, copy)?;
        files.copy = Some(OpenOptions::new().append(true).open(copy)?);
        Ok(())
    }

    /// Writes one line. A file that refuses a write is dropped, and the mod
    /// goes on without its log rather than failing the game's call.
    pub fn line(&self, message: &str) {
        let text = format_line((self.clock)(), &self.scrub.apply(message));
        self.files
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .write(&text);
    }
}

/// Why the mod's log was not opened.
#[derive(Debug, thiserror::Error)]
pub enum OpenError {
    #[error("could not create the log, {0}")]
    Create(#[from] io::Error),
    #[error("the log is already open")]
    AlreadyOpen,
}

/// The one log of the process, which every crate writes through [`line`].
static LOG: OnceLock<Log> = OnceLock::new();

/// Opens the process's log at `path`. Only the first open takes.
pub fn open(path: &Path, clock: fn() -> WallClock) -> Result<(), OpenError> {
    let kept = keep_previous(path);
    let log = Log::create_scrubbed(path, clock, Scrub::from_environment())?;
    match LOG.set(log) {
        Ok(()) => {
            // A last log that could not be moved is written over, so this
            // launch still gets its log, and the line says the old one is lost.
            if let Err(error) = kept {
                ITSELF.warning(&format!(
                    "the last launch's log could not be kept as the previous one, {error}"
                ));
            }
            Ok(())
        }
        Err(_second) => Err(OpenError::AlreadyOpen),
    }
}

/// The name of the log's own lines.
const ITSELF: Feature = Feature::new("log");

/// Copies the process's log to `copy` and writes every later line there
/// too, as a development build keeps one in its session folder.
pub fn copy_to(copy: &Path) -> io::Result<()> {
    match LOG.get() {
        Some(log) => log.copy_to(copy),
        None => Err(io::Error::other("the log is not open")),
    }
}

/// How much a line matters to someone reading the log after a problem.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Info,
    Warning,
    Error,
}

/// A part of the mod, named in every line it writes, so a log points at the
/// part that misbehaved. Each crate keeps its own as a constant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Feature {
    name: &'static str,
}

impl Feature {
    pub const fn new(name: &'static str) -> Self {
        Feature { name }
    }

    pub fn name(self) -> &'static str {
        self.name
    }

    pub fn info(self, message: &str) {
        self.write(Level::Info, message);
    }

    pub fn warning(self, message: &str) {
        self.write(Level::Warning, message);
    }

    pub fn error(self, message: &str) {
        self.write(Level::Error, message);
    }

    /// Writes one line at `level` to the process's log, where it is open.
    pub fn write(self, level: Level, message: &str) {
        line(&entry(level, self, message));
    }
}

/// An entry's text after its time, the level then the feature then the
/// message.
pub fn entry(level: Level, feature: Feature, message: &str) -> String {
    let level = match level {
        Level::Info => "info",
        Level::Warning => "warning",
        Level::Error => "error",
    };
    format!("{level} [{}] {message}", feature.name)
}

/// Writes one line to the process's log, where it is open. Other crates
/// write through a [`Feature`], so every line names its level and its part.
fn line(message: &str) {
    if let Some(log) = LOG.get() {
        log.line(message);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn half_past_two() -> WallClock {
        WallClock {
            hour: 14,
            minute: 42,
            second: 30,
            millis: 312,
        }
    }

    #[test]
    fn a_line_opens_with_the_time_to_the_millisecond() {
        assert_eq!(
            format_line(half_past_two(), "hello"),
            "[14:42:30.312] hello\n"
        );
    }

    #[test]
    fn every_field_of_the_time_is_zero_padded() {
        let early = WallClock {
            hour: 4,
            minute: 5,
            second: 6,
            millis: 7,
        };
        assert_eq!(format_line(early, "x"), "[04:05:06.007] x\n");
    }

    #[test]
    fn a_new_log_starts_empty_and_keeps_every_line() {
        let path = std::env::temp_dir().join("acevo-core-a-new-log-starts-empty.log");
        std::fs::write(&path, "the last launch's lines\n").unwrap();
        let log = Log::create(&path, half_past_two).unwrap();
        log.line("first");
        log.line("second");
        let written = std::fs::read_to_string(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert_eq!(written, "[14:42:30.312] first\n[14:42:30.312] second\n");
    }

    #[test]
    fn the_process_log_takes_its_first_open_and_refuses_a_second() {
        let first = std::env::temp_dir().join("acevo-core-the-process-log-first.log");
        let second = std::env::temp_dir().join("acevo-core-the-process-log-second.log");
        std::fs::write(&first, "the last launch's lines\n").unwrap();
        open(&first, half_past_two).unwrap();
        assert_eq!(
            std::fs::read_to_string(first.with_extension("previous.log")).unwrap(),
            "the last launch's lines\n"
        );
        assert!(matches!(
            open(&second, half_past_two),
            Err(OpenError::AlreadyOpen)
        ));
        line("through the process log");
        let written = std::fs::read_to_string(&first).unwrap();
        std::fs::remove_file(&second).unwrap();
        assert_eq!(written, "[14:42:30.312] through the process log\n");

        Feature::new("dstorage").warning("through a feature");
        Feature::new("tile-wait").info("a note");
        Feature::new("diag").error("a fault");
        let written = std::fs::read_to_string(&first).unwrap();
        assert_eq!(
            written,
            "[14:42:30.312] through the process log\n\
             [14:42:30.312] warning [dstorage] through a feature\n\
             [14:42:30.312] info [tile-wait] a note\n\
             [14:42:30.312] error [diag] a fault\n"
        );

        let copy = first.with_extension("copy.log");
        copy_to(&copy).unwrap();
        Feature::new("diag").info("after the copy");
        assert_eq!(
            std::fs::read_to_string(&copy).unwrap(),
            std::fs::read_to_string(&first).unwrap()
        );
        std::fs::remove_file(copy).unwrap();
    }

    #[test]
    fn an_entry_names_its_level_then_its_feature() {
        for (level, text) in [
            (Level::Info, "info [tile-wait] the load is cancelled"),
            (Level::Warning, "warning [tile-wait] the load is cancelled"),
            (Level::Error, "error [tile-wait] the load is cancelled"),
        ] {
            assert_eq!(
                entry(level, Feature::new("tile-wait"), "the load is cancelled"),
                text
            );
        }
    }

    /// A fresh folder of the test's own.
    fn folder(name: &str) -> std::path::PathBuf {
        let folder = std::env::temp_dir().join(format!("acevo-core-{name}-{}", std::process::id()));
        if folder.exists() {
            std::fs::remove_dir_all(&folder).unwrap();
        }
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn the_last_log_becomes_the_previous_one_replacing_the_one_before() {
        let folder = folder("previous");
        let log = folder.join("acevo_perf.log");
        let previous = folder.join("acevo_perf.previous.log");
        std::fs::write(&previous, "two launches ago\n").unwrap();
        std::fs::write(&log, "the last launch\n").unwrap();
        assert!(keep_previous(&log).unwrap());
        assert_eq!(
            std::fs::read_to_string(&previous).unwrap(),
            "the last launch\n"
        );
        assert!(!log.exists());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn with_no_last_log_there_is_nothing_to_keep() {
        let folder = folder("no-previous");
        let log = folder.join("acevo_perf.log");
        assert!(!keep_previous(&log).unwrap());
        assert!(!folder.join("acevo_perf.previous.log").exists());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_scrubbed_log_writes_each_line_without_the_players_names() {
        let folder = folder("scrubbed");
        let path = folder.join("acevo_perf.log");
        let scrub = Scrub::new()
            .path(Some(r"C:\Users\jo"), "%USERPROFILE%")
            .word(Some("jo"), "%USERNAME%");
        let log = Log::create_scrubbed(&path, half_past_two, scrub).unwrap();
        log.line(r"read C:\Users\jo\x for jo");
        let written = std::fs::read_to_string(&path).unwrap();
        assert_eq!(
            written,
            "[14:42:30.312] read %USERPROFILE%\\x for %USERNAME%\n"
        );
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_copy_holds_the_lines_written_before_it_and_every_line_after() {
        let folder = folder("copy");
        let path = folder.join("acevo_perf.log");
        let copy = folder.join("session-copy.log");
        let log = Log::create(&path, half_past_two).unwrap();
        log.line("before the copy");
        log.copy_to(&copy).unwrap();
        log.line("after the copy");
        let expected = "[14:42:30.312] before the copy\n[14:42:30.312] after the copy\n";
        assert_eq!(std::fs::read_to_string(&path).unwrap(), expected);
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), expected);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_copy_into_a_folder_that_is_not_there_fails_and_the_log_goes_on() {
        let folder = folder("copy-fails");
        let path = folder.join("acevo_perf.log");
        let log = Log::create(&path, half_past_two).unwrap();
        assert!(log.copy_to(&folder.join("nope").join("copy.log")).is_err());
        log.line("still here");
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "[14:42:30.312] still here\n"
        );
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_feature_knows_its_name() {
        assert_eq!(Feature::new("dstorage").name(), "dstorage");
    }
}
