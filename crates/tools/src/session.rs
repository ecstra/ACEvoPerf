//! Reads the folder a test build leaves of a launch, the session. Its files
//! are lined up by the performance counter and the time of day, which
//! `acevo_diag.csv` holds side by side.

pub mod around;
pub mod card;
pub mod cars;
pub mod frames;
pub mod game_log;

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use crate::csv::{Csv, CsvError, Row};
use around::Surroundings;
use card::Card;
use cars::Step;
use frames::{Frame, Shown};
use game_log::GameLog;

const DIAG: &str = "acevo_diag.csv";

/// The copy of the mod's log in the session.
const LOG: &str = "acevo_perf.log";

/// Why a session could not be read.
#[derive(Debug, thiserror::Error)]
pub enum SessionError {
    #[error("{0:?} is not HH:MM:SS-HH:MM:SS")]
    Span(String),
    #[error("{0:?} is not name=HH:MM:SS-HH:MM:SS")]
    Stretch(String),
    #[error("could not read {}: {source}", .path.display())]
    Read { path: PathBuf, source: io::Error },
    #[error("{file}: {source}")]
    Csv {
        file: &'static str,
        source: CsvError,
    },
    #[error("{file} has no {column} column")]
    Column {
        file: &'static str,
        column: &'static str,
    },
    #[error("{file} line {line}: {value:?} is not a number")]
    Number {
        file: &'static str,
        line: usize,
        value: String,
    },
    #[error("{file} line {line}: {value:?} is not a time of day")]
    Time {
        file: &'static str,
        line: usize,
        value: String,
    },
    #[error("{file} line {line} is cut short or no row of numbers")]
    Row { file: &'static str, line: usize },
    #[error(
        "acevo_diag.csv has too few rows, or rows whose clock does not move forward, to time the frames"
    )]
    DiagClock,
    #[error("could not write what came of it: {0}")]
    Write(#[from] io::Error),
}

/// A session's folder and its clock.
#[derive(Debug)]
pub struct Session {
    folder: PathBuf,
    pub clock: Clock,
    /// The memory, once in a while.
    pub memory: Vec<Memory>,
}

impl Session {
    pub fn open(folder: &Path) -> Result<Session, SessionError> {
        let memory = read_memory(&read(&folder.join(DIAG))?)?;
        Ok(Session {
            folder: folder.to_owned(),
            clock: Clock::new(&memory)?,
            memory,
        })
    }

    /// Every frame of the game's own thread.
    pub fn frames(&self) -> Result<Vec<Frame>, SessionError> {
        let text = read(&self.folder.join(frames::STEPS))?;
        frames::read(frames::STEPS, &text, &self.clock)
    }

    /// Every run of the job that lays the ground out, none where the session
    /// has no such file.
    pub fn ground(&self) -> Result<Vec<Frame>, SessionError> {
        let text = read_optional(&self.folder.join(frames::GROUND))?;
        text.map_or_else(
            || Ok(Vec::new()),
            |text| frames::read(frames::GROUND, &text, &self.clock),
        )
    }

    /// Each texture a loading thread placed, when it was done and how many
    /// milliseconds it took, none where the session has no such file.
    pub fn placings(&self) -> Result<Vec<(f64, f64)>, SessionError> {
        let text = read_optional(&self.folder.join(around::PLACINGS))?;
        text.map_or_else(
            || Ok(Vec::new()),
            |text| around::read_placings(&text, &self.clock),
        )
    }

    /// The moment of the physics each frame shows.
    pub fn shown(&self) -> Result<Vec<Shown>, SessionError> {
        let text = read(&self.folder.join(frames::CLOCKS))?;
        frames::read_shown(&text, &self.clock)
    }

    /// The steps of the physics.
    pub fn physics(&self) -> Result<Vec<Step>, SessionError> {
        let path = self.folder.join(cars::FILE);
        let bytes = fs::read(&path).map_err(|source| SessionError::Read { path, source })?;
        Ok(cars::read(&bytes, &self.clock))
    }

    /// What the graphics card did in these frames.
    pub fn card(&self, frames: &[Frame]) -> Result<Card, SessionError> {
        let text = read(&self.folder.join(card::FILE))?;
        let starts: Vec<i64> = frames.iter().map(|frame| frame.counter).collect();
        card::read(&text, &starts)
    }

    /// The texture memory and the heat of the card over a part of it.
    pub fn around(&self, span: &Span) -> Result<Surroundings, SessionError> {
        around::of(&self.folder, span)
    }

    /// What the game's own log says, none where the session has no such log.
    pub fn game_log(&self) -> Result<Option<GameLog>, SessionError> {
        let path = newest_game_log(&self.folder)?;
        path.map(|path| Ok(game_log::read(&read(&path)?)))
            .transpose()
    }

    /// The mod's log.
    pub fn log(&self) -> Result<String, SessionError> {
        read(&self.folder.join(LOG))
    }
}

/// A local time of day, as the session's files write it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimeOfDay {
    hours: u32,
    minutes: u32,
    seconds: f64,
}

impl TimeOfDay {
    /// Reads `HH:MM:SS`, with or without a fraction of a second.
    pub fn parse(text: &str) -> Option<Self> {
        let mut parts = text.split(':');
        let hours = parts.next()?.parse().ok()?;
        let minutes = parts.next()?.parse().ok()?;
        let seconds: f64 = parts.next()?.parse().ok()?;
        let valid =
            parts.next().is_none() && hours < 24 && minutes < 60 && (0.0..60.0).contains(&seconds);
        valid.then_some(Self {
            hours,
            minutes,
            seconds,
        })
    }

    pub fn seconds_of_day(self) -> f64 {
        let whole = self
            .hours
            .saturating_mul(3600)
            .saturating_add(self.minutes.saturating_mul(60));
        f64::from(whole) + self.seconds
    }
}

/// Seconds since midnight as a clock shows them, `21:41:04`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Watch(pub f64);

impl fmt::Display for Watch {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let seconds = whole(self.0.floor());
        let (hours, minutes) = (seconds / 3600, seconds / 60 % 60);
        write!(formatter, "{hours:02}:{minutes:02}:{:02}", seconds % 60)
    }
}

/// A part of a session, from its start up to but not including its end, in
/// seconds since midnight.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    pub from: f64,
    pub to: f64,
}

impl Span {
    /// All of a session.
    pub const ALL: Span = Span {
        from: f64::NEG_INFINITY,
        to: f64::INFINITY,
    };

    /// Reads `HH:MM:SS-HH:MM:SS`.
    pub fn parse(text: &str) -> Result<Span, SessionError> {
        let refused = || SessionError::Span(text.to_owned());
        let (from, to) = text.split_once('-').ok_or_else(refused)?;
        let second = |text| TimeOfDay::parse(text).map(TimeOfDay::seconds_of_day);
        Ok(Span {
            from: second(from).ok_or_else(refused)?,
            to: second(to).ok_or_else(refused)?,
        })
    }

    pub fn has(&self, at: f64) -> bool {
        self.from <= at && at < self.to
    }
}

/// A named part of a session.
#[derive(Clone, Debug, PartialEq)]
pub struct Stretch {
    pub name: String,
    pub span: Span,
}

impl Stretch {
    /// Reads `name=HH:MM:SS-HH:MM:SS`.
    pub fn parse(text: &str) -> Result<Stretch, SessionError> {
        let refused = || SessionError::Stretch(text.to_owned());
        let (name, span) = text.split_once('=').ok_or_else(refused)?;
        Ok(Stretch {
            name: name.to_owned(),
            span: Span::parse(span).ok().ok_or_else(refused)?,
        })
    }
}

/// One row of `acevo_diag.csv`, in MB.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Memory {
    counter: i64,
    pub at: f64,
    pub video_used: Option<u64>,
    pub video_budget: Option<u64>,
    pub commit: Option<u64>,
}

fn read_memory(text: &str) -> Result<Vec<Memory>, SessionError> {
    let csv = parse(DIAG, text)?;
    let counter = column(&csv, DIAG, "counter")?;
    let time = column(&csv, DIAG, "time")?;
    let used = column(&csv, DIAG, "video_used_mb")?;
    let budget = column(&csv, DIAG, "video_budget_mb")?;
    let commit = column(&csv, DIAG, "commit_mb")?;
    csv.rows()
        .map(|row| {
            Ok(Memory {
                counter: required(DIAG, &row, counter)?,
                at: time_of_day(DIAG, &row, time)?.seconds_of_day(),
                video_used: optional(DIAG, &row, used)?,
                video_budget: optional(DIAG, &row, budget)?,
                commit: optional(DIAG, &row, commit)?,
            })
        })
        .collect()
}

/// The session's wall clock: the performance counter's rate, and the time
/// of day a counter value stands for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clock {
    /// The counter and the time of day of the second row, since the first
    /// one is written as the mod starts and may be off.
    counter: i64,
    at: f64,
    /// Counts a second, from the second row to the last.
    rate: f64,
}

impl Clock {
    fn new(rows: &[Memory]) -> Result<Self, SessionError> {
        let (Some(anchor), Some(last)) = (rows.get(1), rows.last()) else {
            return Err(SessionError::DiagClock);
        };
        let rate = counts(last.counter.saturating_sub(anchor.counter)) / (last.at - anchor.at);
        if !(rate.is_finite() && rate > 0.0) {
            return Err(SessionError::DiagClock);
        }
        Ok(Self {
            counter: anchor.counter,
            at: anchor.at,
            rate,
        })
    }

    /// The time of day of a counter value, in seconds since midnight. A
    /// counter nowhere near the session's saturates and lands far outside
    /// every stretch.
    pub fn seconds(&self, counter: i64) -> f64 {
        self.at + counts(counter.saturating_sub(self.counter)) / self.rate
    }
}

/// The newest `log-*.txt` in the folder, whose names sort by when the game
/// started.
fn newest_game_log(session: &Path) -> Result<Option<PathBuf>, SessionError> {
    let unreadable = |source| SessionError::Read {
        path: session.to_owned(),
        source,
    };
    let mut logs = Vec::new();
    for entry in fs::read_dir(session).map_err(unreadable)? {
        let name = entry.map_err(unreadable)?.file_name();
        if let Some(name) = name.to_str()
            && name.starts_with("log-")
            && Path::new(name)
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("txt"))
        {
            logs.push(name.to_owned());
        }
    }
    Ok(logs.into_iter().max().map(|name| session.join(name)))
}

fn read(path: &Path) -> Result<String, SessionError> {
    match fs::read(path) {
        Ok(bytes) => Ok(String::from_utf8_lossy(&bytes).into_owned()),
        Err(source) => Err(SessionError::Read {
            path: path.to_owned(),
            source,
        }),
    }
}

fn read_optional(path: &Path) -> Result<Option<String>, SessionError> {
    match read(path) {
        Err(SessionError::Read { source, .. }) if source.kind() == io::ErrorKind::NotFound => {
            Ok(None)
        }
        read => read.map(Some),
    }
}

fn parse(file: &'static str, text: &str) -> Result<Csv, SessionError> {
    Csv::parse(text).map_err(|source| SessionError::Csv { file, source })
}

fn column(csv: &Csv, file: &'static str, name: &'static str) -> Result<usize, SessionError> {
    csv.column(name)
        .ok_or(SessionError::Column { file, column: name })
}

fn required<T: FromStr>(
    file: &'static str,
    row: &Row<'_>,
    index: usize,
) -> Result<T, SessionError> {
    number(file, row, row.at(index).unwrap_or_default())
}

/// A number, or none where the field is empty or the row ends before it.
fn optional<T: FromStr>(
    file: &'static str,
    row: &Row<'_>,
    index: usize,
) -> Result<Option<T>, SessionError> {
    match row.at(index).unwrap_or_default() {
        "" => Ok(None),
        value => number(file, row, value).map(Some),
    }
}

fn number<T: FromStr>(file: &'static str, row: &Row<'_>, value: &str) -> Result<T, SessionError> {
    match value.parse() {
        Ok(parsed) => Ok(parsed),
        Err(_) => Err(SessionError::Number {
            file,
            line: row.line(),
            value: value.to_owned(),
        }),
    }
}

fn time_of_day(file: &'static str, row: &Row<'_>, index: usize) -> Result<TimeOfDay, SessionError> {
    let value = row.at(index).unwrap_or_default();
    TimeOfDay::parse(value).ok_or_else(|| SessionError::Time {
        file,
        line: row.line(),
        value: value.to_owned(),
    })
}

#[expect(
    clippy::cast_precision_loss,
    reason = "counter differences stay far below 2^53, where every integer is exact"
)]
fn counts(difference: i64) -> f64 {
    difference as f64
}

/// A number that was rounded before as a whole one. One out of reach, which
/// no second of a day and no square of a map is, comes out as the nearest
/// there is.
#[expect(
    clippy::cast_possible_truncation,
    reason = "the number is a whole one, and one out of reach saturates"
)]
pub(crate) fn whole(rounded: f64) -> i64 {
    rounded as i64
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A counter of 10 MHz, anchored on the second row at 10:00:01. The first
    /// row is half a second off that clock, so anchoring on it would move
    /// every frame.
    pub(crate) const DIAG_CSV: &str = "\
counter,time,video_used_mb,video_budget_mb,shared_used_mb,commit_mb,working_set_mb
95000000,10:00:00.000,50,5000,1,900,1
100000000,10:00:01.000,300,5000,1,2000,1
105000000,10:00:01.500,,5100,1,,1
110000000,10:00:02.000,100,4900,1,3000,1
115000000,10:00:02.500,200,5050,1,1000,1
120000000,10:00:03.000,999,9999,1,9999,1
130000000,10:00:04.000,400,5200,1,4000,1
";

    /// The clock of those rows, which reads 36,001 s after midnight at a
    /// counter of 100,000,000.
    pub(crate) fn clock() -> Clock {
        Clock::new(&read_memory(DIAG_CSV).unwrap()).unwrap()
    }

    /// The counter at so many seconds after ten o'clock.
    pub(crate) fn counter(after_ten: f64) -> i64 {
        whole(((after_ten - 1.0) * 10_000_000.0).round()) + 100_000_000
    }

    /// A session's folder of its own under the temporary folder, removed with
    /// it.
    pub(crate) struct Folder(pub(crate) PathBuf);

    impl Folder {
        /// One with these files in it.
        pub(crate) fn with(name: &str, files: &[(&str, &[u8])]) -> Folder {
            let path =
                std::env::temp_dir().join(format!("acevo-tools-{name}-{}", std::process::id()));
            if path.exists() {
                fs::remove_dir_all(&path).unwrap();
            }
            fs::create_dir_all(&path).unwrap();
            for (file, bytes) in files {
                fs::write(path.join(file), bytes).unwrap();
            }
            Folder(path)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    #[test]
    fn a_time_of_day_out_of_range_or_malformed_is_refused() {
        for text in [
            "24:00:00",
            "10:60:00",
            "10:00:60",
            "10:00:-1",
            "10:00",
            "10:00:00:00",
            "aa:00:00",
            "10:bb:00",
            "10:00:cc",
            "10:00:NaN",
        ] {
            assert_eq!(TimeOfDay::parse(text), None, "{text}");
        }
        let at = TimeOfDay::parse("21:41:04.587").unwrap().seconds_of_day();
        assert!((at - 78_064.587).abs() < 1e-9);
        assert_eq!(Watch(at).to_string(), "21:41:04");
        assert_eq!(Watch(59.999).to_string(), "00:00:59");
    }

    #[test]
    fn a_stretch_is_a_name_and_two_times() {
        let stretch = Stretch::parse("free roam=21:41:46-21:44:14").unwrap();
        assert_eq!(stretch.name, "free roam");
        assert!((stretch.span.from - 78_106.0).abs() < 1e-9);
        assert!((stretch.span.to - 78_254.0).abs() < 1e-9);
        assert!(stretch.span.has(78_106.0) && !stretch.span.has(78_254.0));
        assert!(Span::ALL.has(0.0));
        for text in [
            "free roam",
            "free roam=21:41:46",
            "x=21:41:46-21:61:00",
            "x=21:61:00-21:44:14",
        ] {
            let error = Stretch::parse(text).unwrap_err().to_string();
            assert_eq!(error, format!("{text:?} is not name=HH:MM:SS-HH:MM:SS"));
        }
        let error = Span::parse("21:41").unwrap_err().to_string();
        assert_eq!(error, "\"21:41\" is not HH:MM:SS-HH:MM:SS");
    }

    #[test]
    fn the_clock_needs_rows_that_move_forward() {
        let header = "counter,time,video_used_mb,video_budget_mb,commit_mb\n";
        let clock_of = |rows: &str| {
            read_memory(&format!("{header}{rows}")).and_then(|memory| Clock::new(&memory))
        };
        for rows in [
            "",
            "1,10:00:00.000,,,\n",
            "1,10:00:00.000,,,\n2,10:00:01.000,,,\n",
            "1,10:00:00.000,,,\n2,10:00:01.000,,,\n3,10:00:01.000,,,\n",
            "1,10:00:00.000,,,\n2,10:00:01.000,,,\n2,10:00:02.000,,,\n",
            "1,10:00:00.000,,,\n2,10:00:01.000,,,\n1,10:00:02.000,,,\n",
        ] {
            let error = clock_of(rows).unwrap_err();
            assert!(matches!(error, SessionError::DiagClock), "{rows}");
        }
        let clock = clock_of("1,10:00:00.000,,,\n2,10:00:01.000,,,\n3,10:00:02.000,,,\n").unwrap();
        assert!((clock.seconds(4) - 36_003.0).abs() < 1e-9);
    }

    #[test]
    fn a_value_that_is_not_a_number_or_a_time_is_an_error_on_its_line() {
        let header = "counter,time,video_used_mb,video_budget_mb,commit_mb\n";
        for (row, message) in [
            ("x,10:00:00.000,1,1,1\n", "\"x\" is not a number"),
            ("1,10:00:00.000,1.5,1,1\n", "\"1.5\" is not a number"),
            ("1,10:00:00.000,1,b,1\n", "\"b\" is not a number"),
            ("1,10:00:00.000,1,1,c\n", "\"c\" is not a number"),
            ("1,10:00\n", "\"10:00\" is not a time of day"),
        ] {
            let error = read_memory(&format!("{header}{row}")).unwrap_err();
            assert_eq!(
                error.to_string(),
                format!("acevo_diag.csv line 2: {message}")
            );
        }
        let error = read_memory("counter,time,video_used_mb,video_budget_mb\n").unwrap_err();
        assert_eq!(error.to_string(), "acevo_diag.csv has no commit_mb column");
        let error = read_memory("a,b\n\"1,2\n").unwrap_err();
        assert_eq!(
            error.to_string(),
            "acevo_diag.csv: line 2: a quoted field never closes"
        );
    }

    #[test]
    fn a_session_reads_its_files_and_the_newest_game_log() {
        let started = |scene: &str| {
            format!(
                "[2026-12-13 10:00:00.000] [dataUtils] [info] [LoadingProfiler] ===== Loading started: {scene}.scene =====\n"
            )
        };
        let folder = Folder::with(
            "session-full",
            &[
                (DIAG, DIAG_CSV.as_bytes()),
                ("log-261213-100000.txt", started("older").as_bytes()),
                ("log-261213-110000.txt", started("newer").as_bytes()),
                ("log-261213-120000.csv", started("other").as_bytes()),
                ("readme.txt", started("other").as_bytes()),
                (LOG, b"a line"),
            ],
        );
        let session = Session::open(&folder.0).unwrap();
        assert!((session.clock.seconds(105_000_000) - 36_001.5).abs() < 1e-9);
        assert_eq!(session.memory.len(), 7);
        let log = session.game_log().unwrap().unwrap();
        assert_eq!(log.loads[0].scene, "newer");
        assert_eq!(session.log().unwrap(), "a line");
        assert_eq!(session.ground().unwrap(), []);
        let missing = session.frames().unwrap_err().to_string();
        assert!(missing.starts_with("could not read "), "{missing}");
        assert!(missing.contains("acevo_steps.csv"), "{missing}");
        // one that is there and does not read is no missing one
        fs::create_dir(folder.0.join(frames::GROUND)).unwrap();
        let unreadable = session.ground().unwrap_err().to_string();
        assert!(unreadable.contains(frames::GROUND), "{unreadable}");
    }

    #[test]
    fn a_folder_that_is_no_session_says_what_is_missing() {
        let folder = Folder::with("session-none", &[]);
        let error = Session::open(&folder.0).unwrap_err().to_string();
        assert!(error.contains("acevo_diag.csv"), "{error}");
        assert_eq!(newest_game_log(&folder.0).unwrap(), None);
    }
}
