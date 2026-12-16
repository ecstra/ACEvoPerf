//! The mod's log, `acevo_perf.log` in the game folder, one fresh file per
//! launch, each line opening with the local time the way the game's own log
//! does, so the two line up.

use std::fs::File;
use std::io::{self, Write};
use std::path::Path;
use std::sync::{Mutex, OnceLock, PoisonError};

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

/// A log file and the clock its lines are stamped with.
pub struct Log {
    file: Mutex<Option<File>>,
    clock: fn() -> WallClock,
}

impl Log {
    /// Creates the file at `path`, emptying the last launch's.
    pub fn create(path: &Path, clock: fn() -> WallClock) -> io::Result<Log> {
        Ok(Log {
            file: Mutex::new(Some(File::create(path)?)),
            clock,
        })
    }

    /// Writes one line. A file that refuses a write is dropped, and the mod
    /// goes on without its log rather than failing the game's call.
    pub fn line(&self, message: &str) {
        let text = format_line((self.clock)(), message);
        let mut file = self.file.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(open) = file.as_mut()
            && open.write_all(text.as_bytes()).is_err()
        {
            *file = None;
        }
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
    let log = Log::create(path, clock)?;
    match LOG.set(log) {
        Ok(()) => Ok(()),
        Err(_second) => Err(OpenError::AlreadyOpen),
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
        open(&first, half_past_two).unwrap();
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

    #[test]
    fn a_feature_knows_its_name() {
        assert_eq!(Feature::new("dstorage").name(), "dstorage");
    }
}
