//! What went on around the frames, the texture memory from
//! `acevo_pools.csv`, and the heat and the clock of the graphics card from
//! `gpu.csv`, which `nvidia-smi` writes where somebody has it run beside the
//! game.

use std::path::Path;
use std::str::FromStr;

use super::{
    Clock, DIAG, SessionError, Span, TimeOfDay, column, number, optional, parse, read_memory,
    read_optional, required, time_of_day,
};
use crate::csv::Row;
use crate::figures::mean;

const POOLS: &str = "acevo_pools.csv";
pub(super) const PLACINGS: &str = "acevo_placings.csv";
const GPU: &str = "gpu.csv";

/// Tiles in a megabyte, at 64 KB a tile.
const TILES_PER_MB: u64 = 16;

/// The columns that say the card held itself back for its heat, as nvidia-smi
/// names them.
const HOT: [&str; 2] = [
    "clocks_event_reasons.sw_thermal_slowdown",
    "clocks_event_reasons.hw_thermal_slowdown",
];

/// The texture memory and the card over a part of a session, each none where
/// the session has no file of it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Surroundings {
    /// The most texture memory in use and all there is, in MB.
    pub used_mb: Option<u64>,
    pub total_mb: Option<u64>,
    /// Passes of a load through its wait for a free tile.
    pub waits: Option<u64>,
    pub card: Option<Heat>,
}

/// How the graphics card ran.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Heat {
    /// Its clock in the middle, in MHz.
    pub clock: u64,
    /// Its highest heat in C, and its power on average in W.
    pub heat: f64,
    pub power: f64,
    /// The share of the time it held itself back for its heat.
    pub held_back: f64,
}

/// Reads the surroundings of a part of a session that starts `ahead` seconds
/// before the counter reads `from` and ends as it reads `to`.
pub(crate) fn between(
    session: &Path,
    from: i64,
    ahead: f64,
    to: i64,
) -> Result<Surroundings, SessionError> {
    let Some(diag) = read_optional(&session.join(DIAG))? else {
        return Ok(Surroundings::default());
    };
    let clock = Clock::new(&read_memory(&diag)?)?;
    let span = Span {
        from: clock.seconds(from) - ahead,
        to: clock.seconds(to),
    };
    of(session, &span)
}

/// Reads the surroundings of a part of a session, its last moment with it.
pub fn of(session: &Path, span: &Span) -> Result<Surroundings, SessionError> {
    let inside = |at: f64| span.from <= at && at <= span.to;
    let mut found = Surroundings::default();
    if let Some(pools) = read_optional(&session.join(POOLS))? {
        for row in read_pools(&pools)?.iter().filter(|row| inside(row.at)) {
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
        let samples: Vec<&Sample> = samples.iter().filter(|sample| inside(sample.at)).collect();
        found.card = heat(&samples);
    }
    Ok(found)
}

fn heat(samples: &[&Sample]) -> Option<Heat> {
    let all = |figure: fn(&Sample) -> Option<f64>| -> Vec<f64> {
        samples.iter().filter_map(|sample| figure(sample)).collect()
    };
    let hot = |sample: &Sample| Some(if sample.hot { 1.0 } else { 0.0 });
    let mut clocks: Vec<u64> = samples.iter().filter_map(|sample| sample.clock).collect();
    clocks.sort_unstable();
    Some(Heat {
        clock: *clocks.get(clocks.len() / 2)?,
        heat: all(|sample| sample.temperature)
            .into_iter()
            .reduce(f64::max)?,
        power: mean(&all(|sample| sample.power)),
        held_back: mean(&all(hot)),
    })
}

/// One row of `acevo_pools.csv`.
#[derive(Debug)]
struct PoolRow {
    at: f64,
    used: Option<u64>,
    total: Option<u64>,
    waits: Option<u64>,
}

fn read_pools(text: &str) -> Result<Vec<PoolRow>, SessionError> {
    let csv = parse(POOLS, text)?;
    let time = column(&csv, POOLS, "time")?;
    let used = column(&csv, POOLS, "tiles_used")?;
    let total = column(&csv, POOLS, "tiles_total")?;
    let waits = column(&csv, POOLS, "tile_waits")?;
    csv.rows()
        .map(|row| {
            Ok(PoolRow {
                at: time_of_day(POOLS, &row, time)?.seconds_of_day(),
                used: optional(POOLS, &row, used)?,
                total: optional(POOLS, &row, total)?,
                waits: optional(POOLS, &row, waits)?,
            })
        })
        .collect()
}

/// Each texture a loading thread placed, when it was done in seconds since
/// midnight and how long it took in milliseconds.
pub(super) fn read_placings(text: &str, clock: &Clock) -> Result<Vec<(f64, f64)>, SessionError> {
    let csv = parse(PLACINGS, text)?;
    let end = column(&csv, PLACINGS, "end_counter")?;
    let took = column(&csv, PLACINGS, "took_ms")?;
    csv.rows()
        .map(|row| {
            let end = clock.seconds(required(PLACINGS, &row, end)?);
            Ok((end, required(PLACINGS, &row, took)?))
        })
        .collect()
}

/// One sample of nvidia-smi.
#[derive(Debug)]
struct Sample {
    at: f64,
    clock: Option<u64>,
    temperature: Option<f64>,
    power: Option<f64>,
    hot: bool,
}

fn read_gpu(text: &str) -> Result<Vec<Sample>, SessionError> {
    let csv = parse(GPU, text)?;
    let find = |name: &'static str| {
        csv.header()
            .iter()
            .position(|column| without_unit(column) == name)
            .ok_or(SessionError::Column {
                file: GPU,
                column: name,
            })
    };
    let timestamp = find("timestamp")?;
    let temperature = find("temperature.gpu")?;
    let clock = find("clocks.current.graphics")?;
    let power = find("power.draw")?;
    let hot = [find(HOT[0])?, find(HOT[1])?];
    csv.rows()
        .map(|row| {
            let stamp = row.at(timestamp).unwrap_or_default().trim();
            let at = stamp.rsplit(' ').next().and_then(TimeOfDay::parse);
            let at = at.ok_or_else(|| SessionError::Time {
                file: GPU,
                line: row.line(),
                value: stamp.to_owned(),
            })?;
            Ok(Sample {
                at: at.seconds_of_day(),
                clock: gpu_value(&row, clock)?,
                temperature: gpu_value(&row, temperature)?,
                power: gpu_value(&row, power)?,
                hot: hot
                    .iter()
                    .any(|&index| row.at(index).map(str::trim) == Some("Active")),
            })
        })
        .collect()
}

/// A column name without its unit, `power.draw` for `power.draw [W]`.
fn without_unit(column: &str) -> &str {
    let column = column.trim();
    column.split_once(" [").map_or(column, |(name, _)| name)
}

/// A number nvidia-smi wrote with its unit after it, none where it wrote
/// `[N/A]` or another word in brackets.
fn gpu_value<T: FromStr>(row: &Row<'_>, index: usize) -> Result<Option<T>, SessionError> {
    match row.at(index).unwrap_or_default().split_whitespace().next() {
        None => Ok(None),
        Some(word) if word.starts_with('[') => Ok(None),
        Some(word) => number(GPU, row, word).map(Some),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::session::tests::{DIAG_CSV, Folder};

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
timestamp, temperature.gpu, clocks.current.graphics [MHz], clocks.current.memory [MHz], power.draw [W], clocks_event_reasons.sw_thermal_slowdown, clocks_event_reasons.hw_thermal_slowdown
2026/12/13 10:00:00.500, 40.00, 300 MHz, 405 MHz, 20.00 W, Active, Active
2026/12/13 10:00:01.000, 60.25, 1500 MHz, 7001 MHz, 80.00 W, Not Active, Not Active
2026/12/13 10:00:02.000, 71.75, 1747 MHz, 7001 MHz, [N/A], Not Active, Active
2026/12/13 10:00:02.400, 65.00, 1200 MHz, 7001 MHz, 90.00 W, Active, Not Active
2026/12/13 10:00:02.500, 65.00, 1300 MHz, 7001 MHz, 100.00 W, Not Active, Not Active
2026/12/13 10:00:03.500, 90.00, 2000 MHz, 7001 MHz, 200.00 W, Active, Active
";

    #[test]
    fn the_surroundings_are_those_between_two_counters() {
        let folder = Folder::with(
            "around",
            &[
                (DIAG, DIAG_CSV.as_bytes()),
                (POOLS, POOLS_CSV.as_bytes()),
                (GPU, GPU_CSV.as_bytes()),
            ],
        );
        // from 10:00:01 to 10:00:02.5, the first half second of it ahead of the first counter
        let found = between(&folder.0, 105_000_000, 0.5, 115_000_000).unwrap();
        assert_eq!((found.used_mb, found.total_mb), (Some(1216), Some(1280)));
        assert_eq!(found.waits, Some(12));
        let card = found.card.unwrap();
        assert_eq!(card.clock, 1500);
        for (figure, expected) in [
            (card.heat, 71.75),
            (card.power, 90.0),
            (card.held_back, 0.5),
        ] {
            assert!((figure - expected).abs() < 1e-9, "{card:?}");
        }
        let later = between(&folder.0, 105_000_000, 0.0, 115_000_000).unwrap();
        assert_eq!(later.waits, Some(9));
        let before = Span { from: 0.0, to: 1.0 };
        assert_eq!(of(&folder.0, &before).unwrap(), Surroundings::default());
        fs::remove_file(folder.0.join(DIAG)).unwrap();
        let blind = between(&folder.0, 105_000_000, 0.5, 115_000_000).unwrap();
        assert_eq!(blind, Surroundings::default());
    }

    #[test]
    fn a_file_that_does_not_read_is_an_error() {
        let header = "time,tiles_used,tiles_total,tile_waits\n";
        for (text, message) in [
            (
                "counter,time,tiles_used,tiles_total\n".to_owned(),
                " has no tile_waits column",
            ),
            (
                format!("{header}10:00:00,x,1,1\n"),
                " line 2: \"x\" is not a number",
            ),
            (
                format!("{header}10:00,1,1,1\n"),
                " line 2: \"10:00\" is not a time of day",
            ),
        ] {
            let error = read_pools(&text).unwrap_err();
            assert_eq!(error.to_string(), format!("{POOLS}{message}"));
        }
        let header = GPU_CSV.lines().next().unwrap();
        for (text, message) in [
            (
                "timestamp, temperature.gpu\n".to_owned(),
                " has no clocks.current.graphics column",
            ),
            (
                format!("{header}\n2026/12/13 10:00:00.500, hot, 300 MHz\n"),
                " line 2: \"hot\" is not a number",
            ),
            (
                format!("{header}\n2026/12/13 10:00, 40, 300 MHz\n"),
                " line 2: \"2026/12/13 10:00\" is not a time of day",
            ),
        ] {
            let error = read_gpu(&text).unwrap_err();
            assert_eq!(error.to_string(), format!("{GPU}{message}"));
        }
    }
}
