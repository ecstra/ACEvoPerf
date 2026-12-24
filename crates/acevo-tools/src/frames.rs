//! Frame times from PresentMon over named stretches of a session, lined up
//! with the mod's `acevo_diag.csv`, with the memory, the tile pool and the
//! GPU's clocks over each stretch where the session has those files.

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::str::FromStr;

use crate::csv::{Csv, CsvError, Row};

const DIAG: &str = "acevo_diag.csv";
const PRESENTMON: &str = "presentmon.csv";
const POOLS: &str = "acevo_pools.csv";
const GPU: &str = "gpu.csv";

/// Tiles in a megabyte, at 64 KB a tile.
const TILES_PER_MB: u64 = 16;

/// The GPU's slowdown reasons, as nvidia-smi names their columns and as
/// the summary names them.
const SLOWDOWNS: [(&str, &str); 4] = [
    ("clocks_event_reasons.sw_power_cap", "sw power cap"),
    ("clocks_event_reasons.hw_slowdown", "hw slowdown"),
    ("clocks_event_reasons.sw_thermal_slowdown", "sw thermal"),
    ("clocks_event_reasons.hw_thermal_slowdown", "hw thermal"),
];

/// Why a session could not be summarised.
#[derive(Debug, thiserror::Error)]
pub enum FramesError {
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
    #[error(
        "acevo_diag.csv has too few rows, or rows whose clock does not move forward, to time the frames"
    )]
    DiagClock,
    #[error("no process starts presenting after acevo_diag.csv starts and before it ends")]
    NoGame,
    #[error("could not write the summary: {0}")]
    Write(#[from] io::Error),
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

    /// Seconds since midnight, summed the way the Python tool summed them,
    /// so the two pick the same frames to the bit.
    pub fn seconds_of_day(self) -> f64 {
        let whole = self
            .hours
            .saturating_mul(3600)
            .saturating_add(self.minutes.saturating_mul(60));
        f64::from(whole) + self.seconds
    }
}

impl fmt::Display for TimeOfDay {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{:02}:{:02}:{:06.3}",
            self.hours, self.minutes, self.seconds
        )
    }
}

/// A named stretch of the session, from its start up to but not including
/// its end.
#[derive(Clone, Debug, PartialEq)]
pub struct Stretch {
    pub name: String,
    pub from: TimeOfDay,
    pub to: TimeOfDay,
}

/// Reads a stretch written `name=HH:MM:SS-HH:MM:SS`.
pub fn parse_stretch(text: &str) -> Result<Stretch, FramesError> {
    let refused = || FramesError::Stretch(text.to_owned());
    let (name, span) = text.split_once('=').ok_or_else(refused)?;
    let (from, to) = span.split_once('-').ok_or_else(refused)?;
    Ok(Stretch {
        name: name.to_owned(),
        from: TimeOfDay::parse(from).ok_or_else(refused)?,
        to: TimeOfDay::parse(to).ok_or_else(refused)?,
    })
}

/// Writes the summary of a session folder: which process is the game where
/// no `pid` is given, each load the game log names, then the frames and the
/// rest over each stretch. With no stretches given, the stretches are the
/// game log's loads and stays in a track, or the whole session without one.
pub fn run(
    session: &Path,
    stretches: &[Stretch],
    pid: Option<u32>,
    out: &mut dyn Write,
) -> Result<(), FramesError> {
    let diag = read(&session.join(DIAG))?;
    let presentmon = read(&session.join(PRESENTMON))?;
    let pools = read_optional(&session.join(POOLS))?;
    let gpu = read_optional(&session.join(GPU))?;
    let game_log = match newest_game_log(session)? {
        Some(path) => Some(read(&path)?),
        None => None,
    };
    let texts = Texts {
        diag: &diag,
        presentmon: &presentmon,
        pools: pools.as_deref(),
        gpu: gpu.as_deref(),
        game_log: game_log.as_deref(),
    };
    summarise(&texts, stretches, pid, out)
}

/// The text of a session's files.
struct Texts<'a> {
    diag: &'a str,
    presentmon: &'a str,
    pools: Option<&'a str>,
    gpu: Option<&'a str>,
    game_log: Option<&'a str>,
}

pub(crate) fn read(path: &Path) -> Result<String, FramesError> {
    match fs::read(path) {
        Ok(bytes) => Ok(String::from_utf8_lossy(&bytes).into_owned()),
        Err(source) => Err(FramesError::Read {
            path: path.to_owned(),
            source,
        }),
    }
}

fn read_optional(path: &Path) -> Result<Option<String>, FramesError> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(String::from_utf8_lossy(&bytes).into_owned())),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(source) => Err(FramesError::Read {
            path: path.to_owned(),
            source,
        }),
    }
}

/// The newest `log-*.txt` in the folder, whose names sort by when the game
/// started.
fn newest_game_log(session: &Path) -> Result<Option<PathBuf>, FramesError> {
    let unreadable = |source| FramesError::Read {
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

fn summarise(
    texts: &Texts<'_>,
    stretches: &[Stretch],
    pid: Option<u32>,
    out: &mut dyn Write,
) -> Result<(), FramesError> {
    let diag = read_diag(texts.diag)?;
    let clock = Clock::new(&diag)?;
    let presents = read_presentmon(texts.presentmon)?;
    let pools = texts.pools.map(read_pools).transpose()?;
    let gpu = texts.gpu.map(read_gpu).transpose()?;
    let pid = if let Some(pid) = pid {
        pid
    } else {
        let pick = pick_game(&presents, &clock)?;
        writeln!(
            out,
            "picked process {} ({}): first frame {:.1} s after acevo_diag.csv starts, {} frames before it ends, the most of any process that starts after it",
            pick.pid,
            presents.names.get(&pick.pid).map_or("", String::as_str),
            pick.after,
            pick.inside
        )?;
        pick.pid
    };
    let frames: Vec<Frame> = presents
        .frames
        .iter()
        .filter(|present| present.pid == pid)
        .map(|present| Frame {
            at: clock.seconds(present.counter),
            ms: present.frame_ms,
            cpu_busy: present.cpu_busy,
            gpu_busy: present.gpu_busy,
        })
        .collect();
    writeln!(
        out,
        "QPC rate {:.0}/s, game frames {}",
        clock.rate,
        frames.len()
    )?;
    let mut chosen = stretches.to_vec();
    if let Some(text) = texts.game_log {
        let log = read_game_log(text, clock.end);
        for load in &log.loads {
            writeln!(out, "{}", load_line(load))?;
        }
        if chosen.is_empty() {
            chosen = log.stretches;
        }
    }
    if chosen.is_empty() {
        chosen.push(Stretch {
            name: "session".to_owned(),
            from: clock.start,
            to: clock.end,
        });
    }
    for stretch in &chosen {
        let from = stretch.from.seconds_of_day();
        let to = stretch.to.seconds_of_day();
        let inside = |at: f64| from <= at && at < to;
        let frames: Vec<&Frame> = frames.iter().filter(|frame| inside(frame.at)).collect();
        let rows: Vec<&DiagRow> = diag
            .iter()
            .filter(|row| inside(row.time.seconds_of_day()))
            .collect();
        writeln!(out, "{}", frame_line(&stretch.name, &frames, &rows))?;
        if let Some(pools) = &pools {
            let rows: Vec<&PoolRow> = pools
                .iter()
                .filter(|row| inside(row.time.seconds_of_day()))
                .collect();
            writeln!(out, "  {}", pool_line(&rows))?;
        }
        if let Some(gpu) = &gpu {
            let samples: Vec<&GpuSample> = gpu.iter().filter(|sample| inside(sample.at)).collect();
            writeln!(out, "  {}", gpu_line(&samples))?;
        }
    }
    Ok(())
}

/// One row of `acevo_diag.csv`.
#[derive(Debug)]
pub(crate) struct DiagRow {
    counter: i64,
    time: TimeOfDay,
    video_used: Option<u64>,
    video_budget: Option<u64>,
    commit: Option<u64>,
}

pub(crate) fn read_diag(text: &str) -> Result<Vec<DiagRow>, FramesError> {
    let csv = parse(DIAG, text)?;
    let counter = column(&csv, DIAG, "counter")?;
    let time = column(&csv, DIAG, "time")?;
    let used = column(&csv, DIAG, "video_used_mb")?;
    let budget = column(&csv, DIAG, "video_budget_mb")?;
    let commit = column(&csv, DIAG, "commit_mb")?;
    csv.rows()
        .map(|row| {
            Ok(DiagRow {
                counter: required(DIAG, &row, counter)?,
                time: time_of_day(DIAG, &row, time)?,
                video_used: optional(DIAG, &row, used)?,
                video_budget: optional(DIAG, &row, budget)?,
                commit: optional(DIAG, &row, commit)?,
            })
        })
        .collect()
}

/// The session's wall clock: the performance counter's rate, and the time
/// of day a counter value stands for.
#[derive(Debug)]
pub(crate) struct Clock {
    /// The counter and the time of day of the diag CSV's second row, which
    /// the Python tool anchored on.
    counter: i64,
    at: f64,
    /// Counts a second, from the second row to the last.
    rate: f64,
    /// The diag CSV's first row.
    start_counter: i64,
    pub(crate) start: TimeOfDay,
    /// The diag CSV's last row.
    end_counter: i64,
    pub(crate) end: TimeOfDay,
}

impl Clock {
    pub(crate) fn new(diag: &[DiagRow]) -> Result<Self, FramesError> {
        let (Some(first), Some(anchor), Some(last)) = (diag.first(), diag.get(1), diag.last())
        else {
            return Err(FramesError::DiagClock);
        };
        let at = anchor.time.seconds_of_day();
        let rate =
            counts(last.counter.saturating_sub(anchor.counter)) / (last.time.seconds_of_day() - at);
        if !(rate.is_finite() && rate > 0.0) {
            return Err(FramesError::DiagClock);
        }
        Ok(Self {
            counter: anchor.counter,
            at,
            rate,
            start_counter: first.counter,
            start: first.time,
            end_counter: last.counter,
            end: last.time,
        })
    }

    /// The time of day of a counter value, in seconds since midnight. A
    /// counter nowhere near the session's saturates and lands far outside
    /// every stretch.
    pub(crate) fn seconds(&self, counter: i64) -> f64 {
        self.at + counts(counter.saturating_sub(self.counter)) / self.rate
    }
}

/// One frame as PresentMon wrote it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Present {
    pub(crate) pid: u32,
    pub(crate) counter: i64,
    frame_ms: f64,
    cpu_busy: f64,
    gpu_busy: f64,
}

/// Every process's frames, and each process's name.
#[derive(Debug)]
pub(crate) struct Presents {
    pub(crate) frames: Vec<Present>,
    pub(crate) names: BTreeMap<u32, String>,
}

/// The columns of `presentmon.csv` a frame is read from.
struct PresentColumns {
    pid: usize,
    counter: usize,
    frame_ms: usize,
    cpu_busy: usize,
    gpu_busy: usize,
}

pub(crate) fn read_presentmon(text: &str) -> Result<Presents, FramesError> {
    let csv = parse(PRESENTMON, text)?;
    let application = column(&csv, PRESENTMON, "Application")?;
    let columns = PresentColumns {
        pid: column(&csv, PRESENTMON, "ProcessID")?,
        counter: column(&csv, PRESENTMON, "CPUStartQPC")?,
        frame_ms: column(&csv, PRESENTMON, "FrameTime")?,
        cpu_busy: column(&csv, PRESENTMON, "CPUBusy")?,
        gpu_busy: column(&csv, PRESENTMON, "GPUBusy")?,
    };
    let mut presents = Presents {
        frames: Vec::new(),
        names: BTreeMap::new(),
    };
    for row in csv.rows() {
        if let Some(present) = present(&row, &columns) {
            presents
                .names
                .entry(present.pid)
                .or_insert_with(|| row.at(application).unwrap_or_default().to_owned());
            presents.frames.push(present);
        }
    }
    Ok(presents)
}

/// A frame read as the Python tool read it: a row whose process, counter
/// or times do not parse is no frame, and an empty busy time is zero.
fn present(row: &Row<'_>, columns: &PresentColumns) -> Option<Present> {
    let field = |index| row.at(index).unwrap_or_default();
    let busy = |index| match field(index) {
        "" => Some(0.0),
        value => value.parse().ok(),
    };
    Some(Present {
        pid: field(columns.pid).parse().ok()?,
        counter: field(columns.counter).parse().ok()?,
        frame_ms: field(columns.frame_ms).parse().ok()?,
        cpu_busy: busy(columns.cpu_busy)?,
        gpu_busy: busy(columns.gpu_busy)?,
    })
}

/// The process taken for the game.
pub(crate) struct Pick {
    pub(crate) pid: u32,
    /// Seconds from the diag CSV's first row to the process's first frame.
    after: f64,
    /// Its frames up to the diag CSV's last row.
    inside: usize,
}

/// The game is the process whose first frame comes after the diag CSV's
/// first row, which the compositor's never does, and that has the most
/// frames up to its last row.
pub(crate) fn pick_game(presents: &Presents, clock: &Clock) -> Result<Pick, FramesError> {
    let mut processes: BTreeMap<u32, (i64, usize)> = BTreeMap::new();
    for present in &presents.frames {
        let (_, inside) = processes.entry(present.pid).or_insert((present.counter, 0));
        if present.counter <= clock.end_counter {
            *inside = inside.saturating_add(1);
        }
    }
    processes
        .into_iter()
        .filter(|&(_, (first, inside))| first > clock.start_counter && inside > 0)
        .max_by_key(|&(_, (_, inside))| inside)
        .map(|(pid, (first, inside))| Pick {
            pid,
            after: counts(first.saturating_sub(clock.start_counter)) / clock.rate,
            inside,
        })
        .ok_or(FramesError::NoGame)
}

/// A game frame at its time of day, with its length in milliseconds.
struct Frame {
    at: f64,
    ms: f64,
    cpu_busy: f64,
    gpu_busy: f64,
}

/// The Python tool's line: the frame rate, its 1% low, the median frame,
/// the slow frames, the busy medians, and the video memory and the commit
/// over the stretch.
fn frame_line(name: &str, frames: &[&Frame], rows: &[&DiagRow]) -> String {
    if frames.is_empty() {
        return format!("{name} no frames");
    }
    let frame_ms = sorted(frames.iter().map(|frame| frame.ms));
    let count = frame_ms.len();
    let total: f64 = frame_ms.iter().sum();
    // the frames from index floor(count * 0.99), which for any count of
    // frames is count * 99 / 100
    let slowest = frame_ms
        .get(count.saturating_mul(99) / 100..)
        .unwrap_or_default();
    let low = 1000.0 / (slowest.iter().sum::<f64>() / amount(slowest.len()));
    let over = |limit: f64| frame_ms.iter().filter(|&&ms| ms > limit).count();
    let used: Vec<u64> = rows.iter().filter_map(|row| row.video_used).collect();
    let budget: Vec<u64> = rows.iter().filter_map(|row| row.video_budget).collect();
    let commit: Vec<u64> = rows.iter().filter_map(|row| row.commit).collect();
    format!(
        "{name}: {count} frames, avg {:.1} fps, 1% low {low:.1} fps, median {:.1} ms, >33ms {}, >100ms {}, max {:.0} ms | \
         GPU busy median {:.1} ms, CPU busy median {:.1} ms | VRAM {} of {} MB, commit {} MB",
        1000.0 * amount(count) / total,
        middle(&frame_ms),
        over(33.3),
        over(100.0),
        frame_ms.last().copied().unwrap_or_default(),
        middle(&sorted(frames.iter().map(|frame| frame.gpu_busy))),
        middle(&sorted(frames.iter().map(|frame| frame.cpu_busy))),
        range(&used),
        range(&budget),
        range(&commit)
    )
}

/// The texture memory and the card over a stretch of a session, each none
/// where the session has no file of it.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Surroundings {
    /// The most texture memory in use and all there is, in MB.
    pub(crate) used_mb: Option<u64>,
    pub(crate) total_mb: Option<u64>,
    /// Passes of a load through its wait for a free tile.
    pub(crate) waits: Option<u64>,
    /// The card's typical clock in MHz and its highest heat in C.
    pub(crate) clock: Option<u64>,
    pub(crate) heat: Option<f64>,
}

/// Reads the surroundings of a stretch that starts `ahead` seconds before
/// the counter reads `from` and ends as it reads `to`.
pub(crate) fn surroundings(
    session: &Path,
    from: i64,
    ahead: f64,
    to: i64,
) -> Result<Surroundings, FramesError> {
    let Some(diag) = read_optional(&session.join(DIAG))? else {
        return Ok(Surroundings::default());
    };
    let clock = Clock::new(&read_diag(&diag)?)?;
    let (from, to) = (clock.seconds(from) - ahead, clock.seconds(to));
    let inside = |at: f64| from <= at && at <= to;
    let mut found = Surroundings::default();
    if let Some(pools) = read_optional(&session.join(POOLS))? {
        let rows = read_pools(&pools)?;
        let rows = rows.iter().filter(|row| inside(row.time.seconds_of_day()));
        for row in rows {
            let megabytes = |tiles: Option<u64>| tiles.map(|tiles| tiles / TILES_PER_MB);
            found.used_mb = found.used_mb.max(megabytes(row.used));
            found.total_mb = found.total_mb.max(megabytes(row.total));
            if let Some(waits) = row.waits {
                found.waits = Some(found.waits.unwrap_or_default().saturating_add(waits));
            }
        }
    }
    if let Some(gpu) = read_optional(&session.join(GPU))? {
        let samples = read_gpu(&gpu)?;
        let samples: Vec<&GpuSample> = samples.iter().filter(|sample| inside(sample.at)).collect();
        let mut clocks: Vec<u64> = samples.iter().filter_map(|sample| sample.clock).collect();
        clocks.sort_unstable();
        found.clock = clocks.get(clocks.len() / 2).copied();
        found.heat = samples
            .iter()
            .filter_map(|sample| sample.temperature)
            .reduce(f64::max);
    }
    Ok(found)
}

pub(crate) fn sorted(values: impl Iterator<Item = f64>) -> Vec<f64> {
    let mut values: Vec<f64> = values.collect();
    values.sort_by(f64::total_cmp);
    values
}

/// The value at index `len / 2` of sorted values, as the Python tool took it.
fn middle(sorted: &[f64]) -> f64 {
    sorted.get(sorted.len() / 2).copied().unwrap_or_default()
}

/// `min..max`, or `-..-` with no values.
fn range<T: Ord + Copy + fmt::Display>(values: &[T]) -> String {
    values
        .iter()
        .min()
        .zip(values.iter().max())
        .map_or_else(|| "-..-".to_owned(), |(low, high)| format!("{low}..{high}"))
}

/// One row of `acevo_pools.csv`.
#[derive(Debug)]
struct PoolRow {
    time: TimeOfDay,
    used: Option<u64>,
    total: Option<u64>,
    waits: Option<u64>,
}

fn read_pools(text: &str) -> Result<Vec<PoolRow>, FramesError> {
    let csv = parse(POOLS, text)?;
    let time = column(&csv, POOLS, "time")?;
    let used = column(&csv, POOLS, "tiles_used")?;
    let total = column(&csv, POOLS, "tiles_total")?;
    let waits = column(&csv, POOLS, "tile_waits")?;
    csv.rows()
        .map(|row| {
            Ok(PoolRow {
                time: time_of_day(POOLS, &row, time)?,
                used: optional(POOLS, &row, used)?,
                total: optional(POOLS, &row, total)?,
                waits: optional(POOLS, &row, waits)?,
            })
        })
        .collect()
}

/// The tile pool's tiles in use and in all, in tiles and in megabytes, and
/// the passes through the tile wait over the stretch.
fn pool_line(rows: &[&PoolRow]) -> String {
    let used: Vec<u64> = rows.iter().filter_map(|row| row.used).collect();
    let total: Vec<u64> = rows.iter().filter_map(|row| row.total).collect();
    let megabytes =
        |tiles: &[u64]| -> Vec<u64> { tiles.iter().map(|tiles| tiles / TILES_PER_MB).collect() };
    let waits = rows
        .iter()
        .filter_map(|row| row.waits)
        .fold(0, u64::saturating_add);
    format!(
        "tiles in use {} of {} ({} of {} MB), tile waits {waits}",
        range(&used),
        range(&total),
        range(&megabytes(&used)),
        range(&megabytes(&total))
    )
}

/// One sample of nvidia-smi.
#[derive(Debug)]
struct GpuSample {
    at: f64,
    clock: Option<u64>,
    temperature: Option<f64>,
    power: Option<f64>,
    slowdowns: [bool; 4],
    /// Seconds to the next sample, which this one stands for.
    lasts: f64,
}

fn read_gpu(text: &str) -> Result<Vec<GpuSample>, FramesError> {
    let csv = parse(GPU, text)?;
    let find = |name: &'static str| {
        csv.header()
            .iter()
            .position(|column| without_unit(column) == name)
            .ok_or(FramesError::Column {
                file: GPU,
                column: name,
            })
    };
    let timestamp = find("timestamp")?;
    let temperature = find("temperature.gpu")?;
    let clock = find("clocks.current.graphics")?;
    let power = find("power.draw")?;
    let mut slowdowns = [0; 4];
    for (slot, (name, _)) in slowdowns.iter_mut().zip(SLOWDOWNS) {
        *slot = find(name)?;
    }
    let mut samples = Vec::new();
    for row in csv.rows() {
        let stamp = row.at(timestamp).unwrap_or_default().trim();
        let at = stamp
            .rsplit(' ')
            .next()
            .and_then(TimeOfDay::parse)
            .ok_or_else(|| FramesError::Time {
                file: GPU,
                line: row.line(),
                value: stamp.to_owned(),
            })?;
        samples.push(GpuSample {
            at: at.seconds_of_day(),
            clock: gpu_value(&row, clock)?,
            temperature: gpu_value(&row, temperature)?,
            power: gpu_value(&row, power)?,
            slowdowns: slowdowns.map(|index| row.at(index).map(str::trim) == Some("Active")),
            lasts: 0.0,
        });
    }
    let starts: Vec<f64> = samples.iter().map(|sample| sample.at).collect();
    for (sample, next) in samples.iter_mut().zip(starts.iter().skip(1)) {
        sample.lasts = next - sample.at;
    }
    Ok(samples)
}

/// A column name without its unit, `power.draw` for `power.draw [W]`.
fn without_unit(column: &str) -> &str {
    let column = column.trim();
    column.split_once(" [").map_or(column, |(name, _)| name)
}

/// A number nvidia-smi wrote with its unit after it, none where it wrote
/// `[N/A]` or another word in brackets.
fn gpu_value<T: FromStr>(row: &Row<'_>, index: usize) -> Result<Option<T>, FramesError> {
    match row.at(index).unwrap_or_default().split_whitespace().next() {
        None => Ok(None),
        Some(word) if word.starts_with('[') => Ok(None),
        Some(word) => number(GPU, row, word).map(Some),
    }
}

/// The GPU's graphics clock, temperature, average power and the seconds
/// each slowdown reason was active over the stretch.
fn gpu_line(samples: &[&GpuSample]) -> String {
    let clock: Vec<u64> = samples.iter().filter_map(|sample| sample.clock).collect();
    let temperature: Vec<f64> = samples
        .iter()
        .filter_map(|sample| sample.temperature)
        .collect();
    let power: Vec<f64> = samples.iter().filter_map(|sample| sample.power).collect();
    let average = if power.is_empty() {
        "-".to_owned()
    } else {
        format!("{:.1}", power.iter().sum::<f64>() / amount(power.len()))
    };
    let mut active = [0.0; 4];
    for sample in samples {
        for (seconds, on) in active.iter_mut().zip(sample.slowdowns) {
            if on {
                *seconds += sample.lasts;
            }
        }
    }
    let slowdowns: Vec<String> = SLOWDOWNS
        .iter()
        .zip(active)
        .map(|((_, label), seconds)| format!("{label} {seconds:.1} s"))
        .collect();
    format!(
        "GPU clock {} MHz, temperature {} C, power avg {average} W, slowdowns active: {}",
        range(&clock),
        temperature_range(&temperature),
        slowdowns.join(", ")
    )
}

/// `min..max` in whole degrees, or `-..-` with no values.
fn temperature_range(values: &[f64]) -> String {
    let low = values.iter().copied().reduce(f64::min);
    let high = values.iter().copied().reduce(f64::max);
    low.zip(high).map_or_else(
        || "-..-".to_owned(),
        |(low, high)| format!("{low:.0}..{high:.0}"),
    )
}

/// One load the game log names.
struct Load {
    name: String,
    from: TimeOfDay,
    to: Option<TimeOfDay>,
    /// The game's own figure from its `Loading complete` line.
    total: Option<String>,
}

/// The loads and the stretches the game log names.
struct GameLog {
    loads: Vec<Load>,
    stretches: Vec<Stretch>,
}

/// Each load runs from its `Loading started` line to the next `Finished
/// loading` line, and each stay in a track from that line to the next
/// `GameScenePresenter dtor`. A load or a stay the log never ends runs to
/// `end`.
fn read_game_log(text: &str, end: TimeOfDay) -> GameLog {
    let mut log = GameLog {
        loads: Vec::new(),
        stretches: Vec::new(),
    };
    let mut stay: Option<(String, TimeOfDay)> = None;
    for line in text.lines() {
        let Some((at, message)) = log_line(line) else {
            continue;
        };
        if let Some((_, path)) = message.split_once("===== Loading started: ") {
            log.loads.push(Load {
                name: scene(path.split(" =====").next().unwrap_or_default()),
                from: at,
                to: None,
                total: None,
            });
        } else if let Some((_, path)) = message.split_once("] Finished loading ") {
            if let Some(load) = log.loads.last_mut()
                && load.to.is_none()
            {
                load.to = Some(at);
                log.stretches.push(Stretch {
                    name: format!("load {}", load.name),
                    from: load.from,
                    to: at,
                });
            }
            stay = Some((scene(path), at));
        } else if message.contains("GameScenePresenter dtor") {
            if let Some((name, from)) = stay.take() {
                log.stretches.push(Stretch {
                    name: format!("in {name}"),
                    from,
                    to: at,
                });
            }
        } else if let Some((_, rest)) = message.split_once("===== Loading complete: ")
            && let Some(load) = log.loads.last_mut()
        {
            load.total = rest
                .rsplit_once(" - total ")
                .map(|(_, total)| total.trim_end_matches(" =====").to_owned());
        }
    }
    if let Some((name, from)) = stay {
        log.stretches.push(Stretch {
            name: format!("in {name}"),
            from,
            to: end,
        });
    }
    if let Some(load) = log.loads.last()
        && load.to.is_none()
    {
        log.stretches.push(Stretch {
            name: format!("load {}", load.name),
            from: load.from,
            to: end,
        });
    }
    log
}

/// The time of day and the rest of a game log line, which starts
/// `[2026-12-13 21:41:22.126]`.
fn log_line(line: &str) -> Option<(TimeOfDay, &str)> {
    let (stamp, message) = line.strip_prefix('[')?.split_once(']')?;
    let (_, time) = stamp.split_once(' ')?;
    Some((TimeOfDay::parse(time)?, message))
}

/// A scene's file name without its folder or extension, `eifel` for
/// `content\tracks\eifel\eifel.scene`.
fn scene(path: &str) -> String {
    let file = path.trim().rsplit(['\\', '/']).next().unwrap_or_default();
    file.rsplit_once('.')
        .map_or(file, |(stem, _)| stem)
        .to_owned()
}

fn load_line(load: &Load) -> String {
    let Some(to) = load.to else {
        return format!("load {}: from {}, never finished", load.name, load.from);
    };
    let seconds = to.seconds_of_day() - load.from.seconds_of_day();
    let mut line = format!("load {}: {} to {to}, {seconds:.2} s", load.name, load.from);
    if let Some(total) = &load.total {
        line.push_str(", the game's own total ");
        line.push_str(total);
    }
    line
}

pub(crate) fn parse(file: &'static str, text: &str) -> Result<Csv, FramesError> {
    Csv::parse(text).map_err(|source| FramesError::Csv { file, source })
}

pub(crate) fn column(
    csv: &Csv,
    file: &'static str,
    name: &'static str,
) -> Result<usize, FramesError> {
    csv.column(name)
        .ok_or(FramesError::Column { file, column: name })
}

pub(crate) fn required<T: FromStr>(
    file: &'static str,
    row: &Row<'_>,
    index: usize,
) -> Result<T, FramesError> {
    number(file, row, row.at(index).unwrap_or_default())
}

/// A number, or none where the field is empty or the row ends before it.
fn optional<T: FromStr>(
    file: &'static str,
    row: &Row<'_>,
    index: usize,
) -> Result<Option<T>, FramesError> {
    match row.at(index).unwrap_or_default() {
        "" => Ok(None),
        value => number(file, row, value).map(Some),
    }
}

fn number<T: FromStr>(file: &'static str, row: &Row<'_>, value: &str) -> Result<T, FramesError> {
    match value.parse() {
        Ok(parsed) => Ok(parsed),
        Err(_) => Err(FramesError::Number {
            file,
            line: row.line(),
            value: value.to_owned(),
        }),
    }
}

fn time_of_day(file: &'static str, row: &Row<'_>, index: usize) -> Result<TimeOfDay, FramesError> {
    let value = row.at(index).unwrap_or_default();
    TimeOfDay::parse(value).ok_or_else(|| FramesError::Time {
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

#[expect(
    clippy::cast_precision_loss,
    reason = "frame and sample counts stay far below 2^53, where every integer is exact"
)]
pub(crate) fn amount(count: usize) -> f64 {
    count as f64
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;
    use std::fs;
    use std::path::PathBuf;

    use super::*;

    /// A counter of 10 MHz, anchored on the second row at 10:00:01. The first
    /// row is half a second off that clock, so anchoring on it would move
    /// every frame.
    const DIAG_CSV: &str = "\
counter,time,video_used_mb,video_budget_mb,shared_used_mb,commit_mb,working_set_mb
95000000,10:00:00.000,50,5000,1,900,1
100000000,10:00:01.000,300,5000,1,2000,1
105000000,10:00:01.500,,5100,1,,1
110000000,10:00:02.000,100,4900,1,3000,1
115000000,10:00:02.500,200,5050,1,1000,1
120000000,10:00:03.000,999,9999,1,9999,1
130000000,10:00:04.000,400,5200,1,4000,1
";

    const PRESENTMON_HEADER: &str =
        "\u{feff}Application,ProcessID,CPUStartQPC,FrameTime,CPUBusy,GPUBusy\n";

    fn present(text: &mut String, app: &str, pid: u32, counter: i64, frame_ms: f64) {
        let gpu = frame_ms - 1.0;
        let cpu = frame_ms / 2.0;
        writeln!(
            text,
            "{app},{pid},{counter},{frame_ms:.4},{cpu:.4},{gpu:.4}"
        )
        .unwrap();
    }

    /// The game's frames: 100 between 10:00:01 and 10:00:03, one at
    /// 10:00:03.5 and two just outside the first stretch, among a
    /// compositor's frames.
    fn presentmon() -> String {
        let mut text = PRESENTMON_HEADER.to_owned();
        for index in 0..300 {
            present(
                &mut text,
                "<unknown>",
                2160,
                50_000_000 + index * 250_000,
                7.0,
            );
        }
        present(&mut text, "Game.exe", 7000, 99_000_000, 500.0);
        let mut times = vec![10.0; 47];
        times.extend([20.0; 49]);
        times.extend([110.0, 33.3, 100.0, 33.4]);
        for (index, frame_ms) in (0..).zip(times) {
            present(
                &mut text,
                "Game.exe",
                7000,
                100_000_000 + index * 100_000,
                frame_ms,
            );
        }
        present(&mut text, "Game.exe", 7000, 120_000_000, 500.0);
        present(&mut text, "Game.exe", 7000, 125_000_000, 40.0);
        text
    }

    const POOLS_CSV: &str = "\
counter,time,tiles_used,tiles_total,tiles_peak,mesh_budget_mb,tile_waits,mesh_w80
95000000,10:00:00.000,1,1,1,,1000,
100000000,10:00:01.000,9000,20480,9000,1118,3,0x1
105000000,10:00:01.500,,,,,4,
110000000,10:00:02.000,19456,20480,19456,1118,0,0x1
115000000,10:00:02.500,16000,16384,19456,1118,5,0x1
120000000,10:00:03.000,1,99999,1,1118,1000,0x1
";

    const GPU_CSV: &str = "\
timestamp, temperature.gpu, clocks.current.graphics [MHz], clocks.current.memory [MHz], power.draw [W], power.limit [W], pstate, utilization.gpu [%], memory.used [MiB], clocks_event_reasons.active, clocks_event_reasons.sw_power_cap, clocks_event_reasons.hw_slowdown, clocks_event_reasons.sw_thermal_slowdown, clocks_event_reasons.hw_thermal_slowdown
2026/12/13 10:00:00.500, 40.00, 300 MHz, 405 MHz, 20.00 W, [N/A], P8, 5 %, 1000 MiB, 0x0000000000000001, Active, Active, Active, Active
2026/12/13 10:00:01.000, 60.25, 1500 MHz, 7001 MHz, 80.00 W, [N/A], P0, 99 %, 5000 MiB, 0x0000000000000004, Active, Not Active, Not Active, Not Active
2026/12/13 10:00:02.000, 71.75, 1747 MHz, 7001 MHz, [N/A], [N/A], P0, 99 %, 5000 MiB, 0x0000000000000004, Active, Active, Not Active, Not Active
2026/12/13 10:00:02.500, 65.00, 1200 MHz, 7001 MHz, 90.00 W, [N/A], P0, 99 %, 5000 MiB, 0x0000000000000004, Not Active, Not Active, Active, Not Active
2026/12/13 10:00:03.500, 90.00, 2000 MHz, 7001 MHz, 200.00 W, [N/A], P0, 99 %, 5000 MiB, 0x0000000000000004, Active, Active, Active, Active
";

    const GAME_LOG: &str = "\
[2026-12-13 09:59:59.000] [gameplay] [info] GameScenePresenter dtor (0x1)
[2026-12-13 10:00:00.100] [dataUtils] [info] [LoadingProfiler] ===== Loading started: content\\tracks\\interns\\track_garage\\track_garage.scene =====
[2026-12-13 10:00:00.150] [dataUtils] [info] [LoadingProfiler] Server connection took 5.8 ms
[2026-12-13 10:00:00.200] [dataUtils] [info] Finished loading content\\tracks\\interns\\car_dealership\\car_dealership.scene
[2026-12-13 10:00:00.300] [dataUtils] [info] [LoadingProfiler] ===== Loading complete: content\\tracks\\interns\\track_garage\\track_garage.scene - total 0.20 s =====
[2026-12-13 10:00:00.400] [dataUtils] [info] [LoadingProfiler] ===== Loading started: content\\tracks\\eifel\\eifel.scene =====
[2026-12-13 10:00:00.500] [gameplay] [info] GameScenePresenter dtor (0x1ff63865010)
not a log line, Finished loading content\\tracks\\wrong\\wrong.scene
[2026-12-13 99:00:00.000] [dataUtils] [info] Finished loading content\\tracks\\wrong\\wrong.scene
[2026-12-13 10:00:01.000] [dataUtils] [info] Finished loading content\\tracks\\eifel\\eifel.scene
[2026-12-13 10:00:01.250] [dataUtils] [info] [LoadingProfiler] ===== Loading complete: content\\tracks\\eifel\\eifel.scene - total 1.10 s =====
[2026-12-13 10:00:03.000] [gameplay] [info] GameScenePresenter dtor (0x20000e2a820)
[2026-12-13 10:00:03.100] [dataUtils] [info] [LoadingProfiler] ===== Loading started: content\\tracks\\monza\\monza.scene =====
";

    fn time(text: &str) -> TimeOfDay {
        TimeOfDay::parse(text).unwrap()
    }

    fn stretch(name: &str, from: &str, to: &str) -> Stretch {
        Stretch {
            name: name.to_owned(),
            from: time(from),
            to: time(to),
        }
    }

    fn texts(presentmon: &str) -> Texts<'_> {
        Texts {
            diag: DIAG_CSV,
            presentmon,
            pools: None,
            gpu: None,
            game_log: None,
        }
    }

    fn summary(
        texts: &Texts<'_>,
        stretches: &[Stretch],
        pid: Option<u32>,
    ) -> Result<String, FramesError> {
        let mut out = Vec::new();
        summarise(texts, stretches, pid, &mut out)?;
        Ok(String::from_utf8(out).unwrap())
    }

    #[test]
    fn a_time_of_day_counts_seconds_as_the_python_tool_did() {
        let at = time("21:41:04.587");
        assert_eq!(
            at.seconds_of_day().to_bits(),
            (78_060.0_f64 + 4.587).to_bits()
        );
        assert_eq!(time("21:41:46").seconds_of_day(), 78_106.0);
        assert_eq!(at.to_string(), "21:41:04.587");
        assert_eq!(time("9:05:03").to_string(), "09:05:03.000");
        assert_eq!(time("23:59:59.999").to_string(), "23:59:59.999");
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
        assert!(TimeOfDay::parse("00:00:00").is_some());
    }

    #[test]
    fn a_stretch_is_a_name_and_two_times() {
        assert_eq!(
            parse_stretch("free roam=21:41:46-21:44:14").unwrap(),
            stretch("free roam", "21:41:46", "21:44:14")
        );
        for text in [
            "free roam",
            "free roam=21:41:46",
            "x=21:41:46-21:61:00",
            "x=21:61:00-21:44:14",
        ] {
            let error = parse_stretch(text).unwrap_err();
            assert_eq!(
                error.to_string(),
                format!("{text:?} is not name=HH:MM:SS-HH:MM:SS")
            );
        }
    }

    #[test]
    fn each_stretch_gives_the_frame_memory_pool_and_gpu_numbers() {
        let presentmon = presentmon();
        let session = Texts {
            pools: Some(POOLS_CSV),
            gpu: Some(GPU_CSV),
            ..texts(&presentmon)
        };
        let stretches = [
            stretch("drive", "10:00:01", "10:00:03"),
            stretch("between", "10:00:03.1", "10:00:03.9"),
            stretch("parked", "10:00:05", "10:00:06"),
        ];
        assert_eq!(
            summary(&session, &stretches, Some(7000)).unwrap(),
            "\
QPC rate 10000000/s, game frames 103
drive: 100 frames, avg 57.9 fps, 1% low 9.1 fps, median 20.0 ms, >33ms 3, >100ms 1, max 110 ms | GPU busy median 19.0 ms, CPU busy median 10.0 ms | VRAM 100..300 of 4900..5100 MB, commit 1000..3000 MB
  tiles in use 9000..19456 of 16384..20480 (562..1216 of 1024..1280 MB), tile waits 12
  GPU clock 1200..1747 MHz, temperature 60..72 C, power avg 85.0 W, slowdowns active: sw power cap 1.5 s, hw slowdown 0.5 s, sw thermal 1.0 s, hw thermal 0.0 s
between: 1 frames, avg 25.0 fps, 1% low 25.0 fps, median 40.0 ms, >33ms 1, >100ms 0, max 40 ms | GPU busy median 39.0 ms, CPU busy median 20.0 ms | VRAM -..- of -..- MB, commit -..- MB
  tiles in use -..- of -..- (-..- of -..- MB), tile waits 0
  GPU clock 2000..2000 MHz, temperature 90..90 C, power avg 200.0 W, slowdowns active: sw power cap 0.0 s, hw slowdown 0.0 s, sw thermal 0.0 s, hw thermal 0.0 s
parked no frames
  tiles in use -..- of -..- (-..- of -..- MB), tile waits 0
  GPU clock -..- MHz, temperature -..- C, power avg - W, slowdowns active: sw power cap 0.0 s, hw slowdown 0.0 s, sw thermal 0.0 s, hw thermal 0.0 s
"
        );
    }

    #[test]
    fn the_one_percent_low_is_the_mean_of_the_frames_from_index_floor_n_times_0_99() {
        let mut text = PRESENTMON_HEADER.to_owned();
        let mut times = vec![10.0; 147];
        times.extend([100.0, 50.0, 30.0]);
        for (index, frame_ms) in (0..).zip(times) {
            present(
                &mut text,
                "Game.exe",
                7000,
                100_000_000 + index * 50_000,
                frame_ms,
            );
        }
        let output = summary(
            &texts(&text),
            &[stretch("s", "10:00:01", "10:00:03")],
            Some(7000),
        )
        .unwrap();
        assert!(
            output.contains("s: 150 frames, avg 90.9 fps, 1% low 13.3 fps"),
            "{output}"
        );
    }

    fn picking_presentmon() -> String {
        let mut text = presentmon();
        for index in 0..10 {
            present(
                &mut text,
                "Late.exe",
                8000,
                96_000_000 + index * 1_000_000,
                16.0,
            );
        }
        for index in 0..200 {
            present(
                &mut text,
                "Late.exe",
                8000,
                131_000_000 + index * 100_000,
                16.0,
            );
        }
        for index in 0..500 {
            present(
                &mut text,
                "Edge.exe",
                9000,
                95_000_000 + index * 10_000,
                16.0,
            );
        }
        present(&mut text, "After.exe", 9500, 131_000_000, 16.0);
        text
    }

    #[test]
    fn the_game_is_the_late_starter_with_the_most_frames_inside_the_diag_span() {
        let presentmon = picking_presentmon();
        let output = summary(
            &texts(&presentmon),
            &[stretch("s", "10:00:05", "10:00:06")],
            None,
        )
        .unwrap();
        assert_eq!(
            output,
            "\
picked process 7000 (Game.exe): first frame 0.4 s after acevo_diag.csv starts, 103 frames before it ends, the most of any process that starts after it
QPC rate 10000000/s, game frames 103
s no frames
"
        );
    }

    #[test]
    fn frames_on_the_diag_csv_last_row_count_as_inside_it() {
        let mut text = PRESENTMON_HEADER.to_owned();
        for index in 0..100 {
            present(&mut text, "A.exe", 7000, 100_000_000 + index * 1000, 16.0);
        }
        for index in 0..99 {
            present(&mut text, "B.exe", 7100, 100_000_000 + index * 1000, 16.0);
        }
        present(&mut text, "B.exe", 7100, 130_000_000, 16.0);
        present(&mut text, "B.exe", 7100, 130_000_000, 16.0);
        let output = summary(&texts(&text), &[], None).unwrap();
        assert!(output.starts_with("picked process 7100 (B.exe): first frame 0.5 s after acevo_diag.csv starts, 101 frames before it ends"), "{output}");
    }

    #[test]
    fn with_no_process_starting_inside_the_diag_span_there_is_no_game() {
        let mut text = PRESENTMON_HEADER.to_owned();
        present(&mut text, "<unknown>", 2160, 90_000_000, 7.0);
        present(&mut text, "<unknown>", 2160, 100_000_000, 7.0);
        present(&mut text, "After.exe", 9500, 131_000_000, 16.0);
        let error = summary(&texts(&text), &[], None).unwrap_err();
        assert!(matches!(error, FramesError::NoGame));
        assert_eq!(
            error.to_string(),
            "no process starts presenting after acevo_diag.csv starts and before it ends"
        );
    }

    #[test]
    fn without_stretches_the_game_log_gives_each_load_and_each_stay() {
        let mut presentmon = PRESENTMON_HEADER.to_owned();
        present(&mut presentmon, "Game.exe", 7000, 105_000_000, 10.0);
        let session = Texts {
            game_log: Some(GAME_LOG),
            ..texts(&presentmon)
        };
        assert_eq!(
            summary(&session, &[], Some(7000)).unwrap(),
            "\
QPC rate 10000000/s, game frames 1
load track_garage: 10:00:00.100 to 10:00:00.200, 0.10 s, the game's own total 0.20 s
load eifel: 10:00:00.400 to 10:00:01.000, 0.60 s, the game's own total 1.10 s
load monza: from 10:00:03.100, never finished
load track_garage no frames
in car_dealership no frames
load eifel no frames
in eifel: 1 frames, avg 100.0 fps, 1% low 100.0 fps, median 10.0 ms, >33ms 0, >100ms 0, max 10 ms | GPU busy median 9.0 ms, CPU busy median 5.0 ms | VRAM 100..300 of 4900..5100 MB, commit 1000..3000 MB
load monza no frames
"
        );
    }

    #[test]
    fn the_game_log_stretches_run_from_start_to_finish_and_from_finish_to_the_presenter_going() {
        let log = read_game_log(GAME_LOG, time("10:00:04"));
        assert_eq!(
            log.stretches,
            [
                stretch("load track_garage", "10:00:00.100", "10:00:00.200"),
                stretch("in car_dealership", "10:00:00.200", "10:00:00.500"),
                stretch("load eifel", "10:00:00.400", "10:00:01.000"),
                stretch("in eifel", "10:00:01.000", "10:00:03.000"),
                stretch("load monza", "10:00:03.100", "10:00:04.000"),
            ]
        );
    }

    #[test]
    fn a_stay_the_log_never_ends_runs_to_the_end_and_a_finish_without_a_start_is_no_load() {
        let log = "\
[2026-12-13 10:00:00.200] [dataUtils] [info] Finished loading content/tracks/eifel/eifel.scene
";
        let log = read_game_log(log, time("10:00:04"));
        assert!(log.loads.is_empty());
        assert_eq!(
            log.stretches,
            [stretch("in eifel", "10:00:00.200", "10:00:04.000")]
        );
    }

    #[test]
    fn a_load_without_the_game_s_total_says_only_its_own_time() {
        let log = "\
[2026-12-13 10:00:00.000] [dataUtils] [info] [LoadingProfiler] ===== Loading started: scene =====
[2026-12-13 10:00:02.500] [dataUtils] [info] Finished loading scene
";
        let log = read_game_log(log, time("10:00:04"));
        assert_eq!(log.loads.len(), 1);
        assert_eq!(
            load_line(&log.loads[0]),
            "load scene: 10:00:00.000 to 10:00:02.500, 2.50 s"
        );
    }

    #[test]
    fn without_stretches_or_a_game_log_the_whole_session_is_one_stretch() {
        let mut presentmon = PRESENTMON_HEADER.to_owned();
        present(&mut presentmon, "Game.exe", 7000, 105_000_000, 10.0);
        assert_eq!(
            summary(&texts(&presentmon), &[], Some(7000)).unwrap(),
            "\
QPC rate 10000000/s, game frames 1
session: 1 frames, avg 100.0 fps, 1% low 100.0 fps, median 10.0 ms, >33ms 0, >100ms 0, max 10 ms | GPU busy median 9.0 ms, CPU busy median 5.0 ms | VRAM 50..999 of 4900..9999 MB, commit 900..9999 MB
"
        );
    }

    #[test]
    fn given_stretches_take_the_place_of_the_game_log_s_but_its_loads_still_show() {
        let mut presentmon = PRESENTMON_HEADER.to_owned();
        present(&mut presentmon, "Game.exe", 7000, 105_000_000, 10.0);
        let session = Texts {
            game_log: Some(GAME_LOG),
            ..texts(&presentmon)
        };
        let output = summary(
            &session,
            &[stretch("mine", "10:00:05", "10:00:06")],
            Some(7000),
        )
        .unwrap();
        assert_eq!(
            output,
            "\
QPC rate 10000000/s, game frames 1
load track_garage: 10:00:00.100 to 10:00:00.200, 0.10 s, the game's own total 0.20 s
load eifel: 10:00:00.400 to 10:00:01.000, 0.60 s, the game's own total 1.10 s
load monza: from 10:00:03.100, never finished
mine no frames
"
        );
    }

    #[test]
    fn presentmon_rows_that_do_not_parse_are_skipped_and_an_empty_busy_time_is_zero() {
        let text = "\
Application,ProcessID,CPUStartQPC,FrameTime,CPUBusy,GPUBusy
Game.exe,7000,100,16.5,8.25,
Game.exe,7000,200,16.5,,4.5
Game.exe,7000,300,16.5,NA,4.5
Game.exe,7000,400,16.5,8.25,NA
Game.exe,7000,x,16.5,8.25,4.5
Game.exe,7000,500,NA,8.25,4.5
Game.exe,pid,600,16.5,8.25,4.5
Other.exe,7100,700,10
";
        let presents = read_presentmon(text).unwrap();
        assert_eq!(
            presents.frames,
            [
                Present {
                    pid: 7000,
                    counter: 100,
                    frame_ms: 16.5,
                    cpu_busy: 8.25,
                    gpu_busy: 0.0
                },
                Present {
                    pid: 7000,
                    counter: 200,
                    frame_ms: 16.5,
                    cpu_busy: 0.0,
                    gpu_busy: 4.5
                },
                Present {
                    pid: 7100,
                    counter: 700,
                    frame_ms: 10.0,
                    cpu_busy: 0.0,
                    gpu_busy: 0.0
                },
            ]
        );
        assert_eq!(
            presents.names.get(&7000).map(String::as_str),
            Some("Game.exe")
        );
        assert_eq!(
            presents.names.get(&7100).map(String::as_str),
            Some("Other.exe")
        );
    }

    #[test]
    fn a_presentmon_file_without_a_needed_column_is_refused() {
        let error =
            read_presentmon("Application,ProcessID,CPUStartQPC,FrameTime,CPUBusy\n").unwrap_err();
        assert_eq!(error.to_string(), "presentmon.csv has no GPUBusy column");
    }

    #[test]
    fn the_diag_csv_needs_rows_whose_clock_moves_forward() {
        let header = "counter,time,video_used_mb,video_budget_mb,commit_mb\n";
        for rows in [
            "",
            "1,10:00:00.000,,,\n",
            "1,10:00:00.000,,,\n2,10:00:01.000,,,\n",
            "1,10:00:00.000,,,\n2,10:00:01.000,,,\n3,10:00:01.000,,,\n",
            "1,10:00:00.000,,,\n2,10:00:01.000,,,\n2,10:00:02.000,,,\n",
            "1,10:00:00.000,,,\n2,10:00:01.000,,,\n1,10:00:02.000,,,\n",
        ] {
            let error = read_diag(&format!("{header}{rows}"))
                .and_then(|diag| Clock::new(&diag))
                .unwrap_err();
            assert!(matches!(error, FramesError::DiagClock), "{rows}");
        }
        let diag = read_diag(&format!(
            "{header}1,10:00:00.000,,,\n2,10:00:01.000,,,\n3,10:00:02.000,,,\n"
        ))
        .unwrap();
        let clock = Clock::new(&diag).unwrap();
        assert_eq!(clock.rate, 1.0);
        assert_eq!(clock.seconds(4), 36_003.0);
    }

    #[test]
    fn a_diag_value_that_is_not_a_number_or_a_time_is_an_error_on_its_line() {
        let header = "counter,time,video_used_mb,video_budget_mb,commit_mb\n";
        let cases = [
            (
                "x,10:00:00.000,1,1,1\n",
                "acevo_diag.csv line 2: \"x\" is not a number",
            ),
            (
                "1,10:00:00.000,1.5,1,1\n",
                "acevo_diag.csv line 2: \"1.5\" is not a number",
            ),
            (
                "1,10:00:00.000,1,b,1\n",
                "acevo_diag.csv line 2: \"b\" is not a number",
            ),
            (
                "1,10:00:00.000,1,1,c\n",
                "acevo_diag.csv line 2: \"c\" is not a number",
            ),
            (
                "1,10:00\n",
                "acevo_diag.csv line 2: \"10:00\" is not a time of day",
            ),
        ];
        for (row, message) in cases {
            let error = read_diag(&format!("{header}{row}")).unwrap_err();
            assert_eq!(error.to_string(), message);
        }
        let error = read_diag("counter,time,video_used_mb,video_budget_mb\n").unwrap_err();
        assert_eq!(error.to_string(), "acevo_diag.csv has no commit_mb column");
        let error = read_diag("a,b\n\"1,2\n").unwrap_err();
        assert_eq!(
            error.to_string(),
            "acevo_diag.csv: line 2: a quoted field never closes"
        );
    }

    #[test]
    fn a_pools_or_gpu_file_that_does_not_read_is_an_error() {
        let error = read_pools("counter,time,tiles_used,tiles_total\n").unwrap_err();
        assert_eq!(
            error.to_string(),
            "acevo_pools.csv has no tile_waits column"
        );
        let error =
            read_pools("time,tiles_used,tiles_total,tile_waits\n10:00:00,x,1,1\n").unwrap_err();
        assert_eq!(
            error.to_string(),
            "acevo_pools.csv line 2: \"x\" is not a number"
        );
        let error =
            read_pools("time,tiles_used,tiles_total,tile_waits\n10:00,1,1,1\n").unwrap_err();
        assert_eq!(
            error.to_string(),
            "acevo_pools.csv line 2: \"10:00\" is not a time of day"
        );
        let error = read_gpu("timestamp, temperature.gpu\n").unwrap_err();
        assert_eq!(
            error.to_string(),
            "gpu.csv has no clocks.current.graphics column"
        );
        let header = GPU_CSV.lines().next().unwrap();
        let error = read_gpu(&format!(
            "{header}\n2026/12/13 10:00:00.500, hot, 300 MHz, 405 MHz, 20.00 W\n"
        ))
        .unwrap_err();
        assert_eq!(error.to_string(), "gpu.csv line 2: \"hot\" is not a number");
        let error = read_gpu(&format!(
            "{header}\n2026/12/13 10:00, 40, 300 MHz, 405 MHz, 20.00 W\n"
        ))
        .unwrap_err();
        assert_eq!(
            error.to_string(),
            "gpu.csv line 2: \"2026/12/13 10:00\" is not a time of day"
        );
    }

    /// A session folder of its own under the temporary folder.
    fn folder(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("acevo-frames-{name}-{}", std::process::id()));
        if path.exists() {
            fs::remove_dir_all(&path).unwrap();
        }
        fs::create_dir_all(&path).unwrap();
        path
    }

    fn run_text(
        session: &Path,
        stretches: &[Stretch],
        pid: Option<u32>,
    ) -> Result<String, FramesError> {
        let mut out = Vec::new();
        run(session, stretches, pid, &mut out)?;
        Ok(String::from_utf8(out).unwrap())
    }

    #[test]
    fn a_session_folder_reads_its_files_and_the_newest_game_log() {
        let session = folder("full");
        let mut presentmon = PRESENTMON_HEADER.to_owned();
        present(&mut presentmon, "Game.exe", 7000, 105_000_000, 10.0);
        fs::write(session.join("acevo_diag.csv"), DIAG_CSV).unwrap();
        fs::write(session.join("presentmon.csv"), presentmon).unwrap();
        fs::write(session.join("acevo_pools.csv"), POOLS_CSV).unwrap();
        fs::write(session.join("gpu.csv"), GPU_CSV).unwrap();
        let older = "[2026-12-13 10:00:00.000] [dataUtils] [info] [LoadingProfiler] ===== Loading started: older =====\n";
        let newer = "[2026-12-13 10:00:00.000] [dataUtils] [info] [LoadingProfiler] ===== Loading started: newer =====\n";
        let other = "[2026-12-13 10:00:00.000] [dataUtils] [info] [LoadingProfiler] ===== Loading started: other =====\n";
        fs::write(session.join("log-261213-100000.txt"), older).unwrap();
        fs::write(session.join("log-261213-110000.txt"), newer).unwrap();
        fs::write(session.join("log-261213-120000.csv"), other).unwrap();
        fs::write(session.join("readme.txt"), other).unwrap();
        let output = run_text(
            &session,
            &[stretch("s", "10:00:01", "10:00:03")],
            Some(7000),
        )
        .unwrap();
        fs::remove_dir_all(&session).unwrap();
        assert_eq!(
            output,
            "\
QPC rate 10000000/s, game frames 1
load newer: from 10:00:00.000, never finished
s: 1 frames, avg 100.0 fps, 1% low 100.0 fps, median 10.0 ms, >33ms 0, >100ms 0, max 10 ms | GPU busy median 9.0 ms, CPU busy median 5.0 ms | VRAM 100..300 of 4900..5100 MB, commit 1000..3000 MB
  tiles in use 9000..19456 of 16384..20480 (562..1216 of 1024..1280 MB), tile waits 12
  GPU clock 1200..1747 MHz, temperature 60..72 C, power avg 85.0 W, slowdowns active: sw power cap 1.5 s, hw slowdown 0.5 s, sw thermal 1.0 s, hw thermal 0.0 s
"
        );
    }

    #[test]
    fn a_session_folder_without_the_optional_files_leaves_their_parts_out() {
        let session = folder("bare");
        let mut presentmon = PRESENTMON_HEADER.to_owned();
        present(&mut presentmon, "Game.exe", 7000, 105_000_000, 10.0);
        fs::write(session.join("acevo_diag.csv"), DIAG_CSV).unwrap();
        fs::write(session.join("presentmon.csv"), presentmon).unwrap();
        let output = run_text(
            &session,
            &[stretch("s", "10:00:01", "10:00:03")],
            Some(7000),
        )
        .unwrap();
        fs::remove_dir_all(&session).unwrap();
        assert_eq!(
            output,
            "\
QPC rate 10000000/s, game frames 1
s: 1 frames, avg 100.0 fps, 1% low 100.0 fps, median 10.0 ms, >33ms 0, >100ms 0, max 10 ms | GPU busy median 9.0 ms, CPU busy median 5.0 ms | VRAM 100..300 of 4900..5100 MB, commit 1000..3000 MB
"
        );
    }

    #[test]
    fn the_surroundings_of_a_stretch_are_those_between_its_counters() {
        let session = folder("surroundings");
        fs::write(session.join("acevo_diag.csv"), DIAG_CSV).unwrap();
        fs::write(session.join("acevo_pools.csv"), POOLS_CSV).unwrap();
        fs::write(session.join("gpu.csv"), GPU_CSV).unwrap();
        // from 10:00:01 to 10:00:02.5, the first half second of it ahead of the first counter
        let found = surroundings(&session, 105_000_000, 0.5, 115_000_000).unwrap();
        assert_eq!((found.used_mb, found.total_mb), (Some(1216), Some(1280)));
        assert_eq!(found.waits, Some(12));
        // the middle one of 1200, 1500 and 1747
        assert_eq!(found.clock, Some(1500));
        assert_eq!(found.heat, Some(71.75));
        // half a second more takes in the 300 of 10:00:00.5
        let more = surroundings(&session, 105_000_000, 1.0, 115_000_000).unwrap();
        assert_eq!(more.clock, Some(1500));
        let later = surroundings(&session, 105_000_000, 0.0, 115_000_000).unwrap();
        assert_eq!(later.waits, Some(9));
        fs::remove_file(session.join("acevo_diag.csv")).unwrap();
        let blind = surroundings(&session, 105_000_000, 0.5, 115_000_000).unwrap();
        fs::remove_dir_all(&session).unwrap();
        assert_eq!((blind.waits, blind.clock), (None, None));
    }

    #[test]
    fn a_session_folder_without_presentmon_or_with_an_unreadable_file_is_an_error() {
        let session = folder("broken");
        fs::write(session.join("acevo_diag.csv"), DIAG_CSV).unwrap();
        let missing = run_text(&session, &[], Some(7000)).unwrap_err();
        assert!(
            missing.to_string().starts_with("could not read "),
            "{missing}"
        );
        assert!(missing.to_string().contains("presentmon.csv"), "{missing}");
        fs::write(session.join("presentmon.csv"), PRESENTMON_HEADER).unwrap();
        fs::create_dir(session.join("gpu.csv")).unwrap();
        let unreadable = run_text(&session, &[], Some(7000)).unwrap_err();
        fs::remove_dir_all(&session).unwrap();
        assert!(unreadable.to_string().contains("gpu.csv"), "{unreadable}");
    }
}
