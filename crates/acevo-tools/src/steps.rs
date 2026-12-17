//! Each render step's GPU time per frame over named stretches of a
//! session, from the development build's `gpu_steps.csv` with the frames
//! PresentMon wrote, lined up through the mod's `acevo_diag.csv`.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::Path;

use crate::frames::{
    Clock, FramesError, Stretch, amount, column, parse, pick_game, read, read_diag,
    read_presentmon, required,
};

const DIAG: &str = "acevo_diag.csv";
const PRESENTMON: &str = "presentmon.csv";
const STEPS: &str = "gpu_steps.csv";

/// How many steps the comparison of two stretches names.
const DIFFERENCES: usize = 10;

/// Writes each step's mean and 95th percentile GPU milliseconds a frame in
/// each stretch, the whole session where none is given, and the steps that
/// differ most between the first two stretches.
pub fn run(
    session: &Path,
    stretches: &[Stretch],
    pid: Option<u32>,
    out: &mut dyn Write,
) -> Result<(), FramesError> {
    let diag = read(&session.join(DIAG))?;
    let presentmon = read(&session.join(PRESENTMON))?;
    let steps = read(&session.join(STEPS))?;
    summarise(&diag, &presentmon, &steps, stretches, pid, out)
}

/// One timed command list, its label the step and its queue.
struct StepRow {
    start: i64,
    gpu_ms: f64,
    label: String,
}

/// One row of `gpu_steps.csv` as written, before its copies merge and its
/// chunks go to their steps.
struct RawRow {
    start: i64,
    gpu_ms: f64,
    queue: String,
    step: String,
}

/// The name the game gives the lists a step's draws are split into.
const CHUNK: &str = "drawcallChunk";

/// The name of a list's step, its copy mark taken off: a trailing `#<n>`
/// or `#<n>.<m>`, a trailing `[<n>]`, or one digit straight after a letter.
/// A name that is nothing but its mark stays whole.
fn step_name(name: &str) -> &str {
    match hash_mark(name)
        .or_else(|| bracket_mark(name))
        .or_else(|| letter_digit_mark(name))
    {
        Some(step) if !step.is_empty() => step,
        _ => name,
    }
}

fn is_number(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
}

fn hash_mark(name: &str) -> Option<&str> {
    let (step, mark) = name.rsplit_once('#')?;
    let numbered = match mark.split_once('.') {
        Some((copy, part)) => is_number(copy) && is_number(part),
        None => is_number(mark),
    };
    numbered.then(|| step.trim_end())
}

fn bracket_mark(name: &str) -> Option<&str> {
    let (step, copy) = name.strip_suffix(']')?.rsplit_once('[')?;
    is_number(copy).then_some(step)
}

fn letter_digit_mark(name: &str) -> Option<&str> {
    let bytes = name.as_bytes();
    let last = bytes.last()?;
    let before = bytes.get(bytes.len().checked_sub(2)?)?;
    if last.is_ascii_digit() && before.is_ascii_alphabetic() {
        name.get(..bytes.len() - 1)
    } else {
        None
    }
}

/// The rows by step, in the order they started: copies merged, and each
/// chunk counted toward the last list before it on its queue that is no
/// chunk.
fn by_step(mut rows: Vec<RawRow>) -> Vec<StepRow> {
    rows.sort_by_key(|row| row.start);
    let mut owners: BTreeMap<String, String> = BTreeMap::new();
    rows.into_iter()
        .map(|row| {
            let name = step_name(&row.step);
            let step = if name == CHUNK {
                owners
                    .get(&row.queue)
                    .map_or(name, String::as_str)
                    .to_owned()
            } else {
                owners.insert(row.queue.clone(), name.to_owned());
                name.to_owned()
            };
            StepRow {
                start: row.start,
                gpu_ms: row.gpu_ms,
                label: format!("{step} on {}", row.queue),
            }
        })
        .collect()
}

fn read_steps(text: &str) -> Result<Vec<StepRow>, FramesError> {
    let csv = parse(STEPS, text)?;
    let start = column(&csv, STEPS, "start_counter")?;
    let gpu_ms = column(&csv, STEPS, "gpu_ms")?;
    let queue = column(&csv, STEPS, "queue")?;
    let step = column(&csv, STEPS, "step")?;
    let rows = csv
        .rows()
        .map(|row| {
            Ok(RawRow {
                start: required(STEPS, &row, start)?,
                gpu_ms: required(STEPS, &row, gpu_ms)?,
                queue: row.at(queue).unwrap_or_default().to_owned(),
                step: row.at(step).unwrap_or_default().to_owned(),
            })
        })
        .collect::<Result<Vec<RawRow>, FramesError>>()?;
    Ok(by_step(rows))
}

fn summarise(
    diag: &str,
    presentmon: &str,
    steps: &str,
    stretches: &[Stretch],
    pid: Option<u32>,
    out: &mut dyn Write,
) -> Result<(), FramesError> {
    let diag = read_diag(diag)?;
    let clock = Clock::new(&diag)?;
    let presents = read_presentmon(presentmon)?;
    let pid = match pid {
        Some(pid) => pid,
        None => pick_game(&presents, &clock)?.pid,
    };
    let mut frames: Vec<i64> = presents
        .frames
        .iter()
        .filter(|present| present.pid == pid)
        .map(|present| present.counter)
        .collect();
    frames.sort_unstable();
    writeln!(
        out,
        "game process {pid} ({}), {} frames",
        presents.names.get(&pid).map_or("", String::as_str),
        frames.len()
    )?;
    let steps = read_steps(steps)?;
    let per_frame = frame_sums(&frames, &steps);
    let mut chosen = stretches.to_vec();
    if chosen.is_empty() {
        chosen.push(Stretch {
            name: "session".to_owned(),
            from: clock.start,
            to: clock.end,
        });
    }
    let mut means = Vec::new();
    for stretch in &chosen {
        let from = stretch.from.seconds_of_day();
        let to = stretch.to.seconds_of_day();
        let inside = |counter: i64| {
            let at = clock.seconds(counter);
            from <= at && at < to
        };
        let sums: Vec<&BTreeMap<&str, f64>> = frames
            .iter()
            .zip(&per_frame)
            .filter(|&(&counter, _)| inside(counter))
            .map(|(_, sums)| sums)
            .collect();
        if sums.is_empty() {
            writeln!(
                out,
                "{}: no frames, so each step's GPU time is summed over the stretch's {:.1} s",
                stretch.name,
                to - from
            )?;
            write_totals(out, steps.iter().filter(|step| inside(step.start)))?;
            means.push(BTreeMap::new());
        } else {
            writeln!(
                out,
                "{}: {} frames, GPU ms a frame by step, mean then 95th percentile",
                stretch.name,
                sums.len()
            )?;
            means.push(write_means(out, &sums)?);
        }
    }
    if let (Some(first), Some(second), Some(before), Some(after)) =
        (chosen.first(), chosen.get(1), means.first(), means.get(1))
    {
        writeln!(
            out,
            "from {} to {}, the steps that differ most, GPU ms a frame",
            first.name, second.name
        )?;
        write_changes(out, before, after)?;
    }
    Ok(())
}

/// Each frame's GPU milliseconds by step. A step goes to the last frame
/// that started at or before it, and the session's last frame, with no
/// frame after it, ends one usual frame on.
fn frame_sums<'a>(frames: &[i64], steps: &'a [StepRow]) -> Vec<BTreeMap<&'a str, f64>> {
    let mut gaps: Vec<i64> = frames
        .windows(2)
        .filter_map(|pair| Some(pair.get(1)? - pair.first()?))
        .collect();
    gaps.sort_unstable();
    let usual_gap = gaps.get(gaps.len() / 2).copied().unwrap_or_default();
    let last_end = frames
        .last()
        .map_or(i64::MIN, |&last| last.saturating_add(usual_gap));
    let mut per_frame: Vec<BTreeMap<&str, f64>> = vec![BTreeMap::new(); frames.len()];
    for step in steps.iter().filter(|step| step.start < last_end) {
        let after = frames.partition_point(|&frame| frame <= step.start);
        if let Some(sums) = after
            .checked_sub(1)
            .and_then(|index| per_frame.get_mut(index))
        {
            *sums.entry(step.label.as_str()).or_default() += step.gpu_ms;
        }
    }
    per_frame
}

/// Each step's total over a stretch with no frames, most first.
fn write_totals<'a>(
    out: &mut dyn Write,
    steps: impl Iterator<Item = &'a StepRow>,
) -> Result<(), FramesError> {
    let mut totals: BTreeMap<&str, f64> = BTreeMap::new();
    for step in steps {
        *totals.entry(step.label.as_str()).or_default() += step.gpu_ms;
    }
    let mut totals: Vec<(&str, f64)> = totals.into_iter().collect();
    totals.sort_by(|a, b| b.1.total_cmp(&a.1));
    for (label, ms) in totals {
        writeln!(out, "  {label} {ms:.1} ms in all")?;
    }
    Ok(())
}

/// Each step's mean and 95th percentile over a stretch's frames, most
/// first, and answers the means.
fn write_means<'a>(
    out: &mut dyn Write,
    sums: &[&BTreeMap<&'a str, f64>],
) -> Result<BTreeMap<&'a str, f64>, FramesError> {
    let labels: BTreeSet<&str> = sums.iter().flat_map(|sums| sums.keys().copied()).collect();
    let mut lines = Vec::new();
    let mut means = BTreeMap::new();
    for label in labels {
        let mut values: Vec<f64> = sums
            .iter()
            .map(|sums| sums.get(label).copied().unwrap_or_default())
            .collect();
        values.sort_by(f64::total_cmp);
        let mean = values.iter().sum::<f64>() / amount(values.len());
        means.insert(label, mean);
        lines.push((label, mean, percentile_95(&values)));
    }
    lines.sort_by(|a, b| b.1.total_cmp(&a.1));
    for (label, mean, high) in lines {
        writeln!(out, "  {label} {mean:.2} {high:.2}")?;
    }
    Ok(means)
}

/// The steps whose mean changed most from one stretch to the next.
fn write_changes(
    out: &mut dyn Write,
    before: &BTreeMap<&str, f64>,
    after: &BTreeMap<&str, f64>,
) -> Result<(), FramesError> {
    let labels: BTreeSet<&str> = before.keys().chain(after.keys()).copied().collect();
    let mut changes: Vec<(&str, f64, f64)> = labels
        .into_iter()
        .map(|label| {
            (
                label,
                before.get(label).copied().unwrap_or_default(),
                after.get(label).copied().unwrap_or_default(),
            )
        })
        .collect();
    changes.sort_by(|a, b| (b.2 - b.1).abs().total_cmp(&(a.2 - a.1).abs()));
    for (label, was, now) in changes.into_iter().take(DIFFERENCES) {
        writeln!(out, "  {label} {was:.2} to {now:.2}, {:+.2}", now - was)?;
    }
    Ok(())
}

/// The 95th percentile of sorted values by nearest rank.
fn percentile_95(sorted: &[f64]) -> f64 {
    let rank = sorted.len().saturating_mul(95).div_ceil(100);
    sorted
        .get(rank.saturating_sub(1))
        .copied()
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;
    use std::fs;
    use std::path::PathBuf;

    use super::*;
    use crate::frames::parse_stretch;

    /// A counter of 10 MHz, one row a second from 10:00:00 to 10:00:10.
    fn diag() -> String {
        let mut text = "counter,time,video_used_mb,video_budget_mb,commit_mb\n".to_owned();
        for second in 0..=10 {
            writeln!(
                text,
                "{},10:00:{second:02}.000,1,1,1",
                100_000_000 + second * 10_000_000
            )
            .unwrap();
        }
        text
    }

    /// The game's 80 frames, one every 0.1 s from 10:00:01, after a frame of
    /// the compositor's before the session starts.
    fn presentmon() -> String {
        let mut text = "Application,ProcessID,CPUStartQPC,FrameTime,CPUBusy,GPUBusy\n".to_owned();
        writeln!(text, "dwm.exe,900,90000000,16.6,1,1").unwrap();
        for frame in 0..80 {
            writeln!(
                text,
                "Game.exe,7000,{},100.0,5,50",
                110_000_000 + frame * 1_000_000
            )
            .unwrap();
        }
        text
    }

    /// Stretch A, 10:00:01 to 10:00:05, has shadows at 2 ms a frame with
    /// one frame at 10 ms and AO at 1 ms. Stretch B, 10:00:05 to 10:00:09,
    /// has shadows at 4 ms, grass at 3 ms and AO at 1 ms. One step lands
    /// at 10:00:09.6, after the last frame.
    fn steps() -> String {
        let mut text = "start_counter,end_counter,gpu_ms,queue,step\n".to_owned();
        for frame in 0..80 {
            let start = 110_000_000 + frame * 1_000_000 + 10_000;
            let (shadows, grass) = match frame {
                7 => (10.0, None),
                0..40 => (2.0, None),
                _ => (4.0, Some(3.0)),
            };
            writeln!(
                text,
                "{start},{},{shadows},direct queue 1,shadows",
                start + 1
            )
            .unwrap();
            writeln!(text, "{start},{},1.0,direct queue 1,AO", start + 1).unwrap();
            if let Some(grass) = grass {
                writeln!(text, "{start},{},{grass},direct queue 1,grass", start + 1).unwrap();
            }
        }
        writeln!(text, "196000000,196000001,5.0,\"compute, async\",late").unwrap();
        text
    }

    fn summary(stretches: &[&str], pid: Option<u32>) -> String {
        let stretches: Vec<Stretch> = stretches
            .iter()
            .map(|text| parse_stretch(text).unwrap())
            .collect();
        let mut out = Vec::new();
        summarise(&diag(), &presentmon(), &steps(), &stretches, pid, &mut out).unwrap();
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn each_stretch_gives_each_step_its_mean_and_95th_percentile_a_frame() {
        let text = summary(&["A=10:00:01-10:00:05", "B=10:00:05-10:00:09"], None);
        assert!(text.contains(
            "A: 40 frames, GPU ms a frame by step, mean then 95th percentile\n\
             \x20 shadows on direct queue 1 2.20 2.00\n\
             \x20 AO on direct queue 1 1.00 1.00\n"
        ));
        assert!(text.contains(
            "B: 40 frames, GPU ms a frame by step, mean then 95th percentile\n\
             \x20 shadows on direct queue 1 4.00 4.00\n\
             \x20 grass on direct queue 1 3.00 3.00\n\
             \x20 AO on direct queue 1 1.00 1.00\n"
        ));
    }

    #[test]
    fn the_first_two_stretches_are_compared_step_by_step() {
        let text = summary(&["A=10:00:01-10:00:05", "B=10:00:05-10:00:09"], None);
        assert!(text.ends_with(
            "from A to B, the steps that differ most, GPU ms a frame\n\
             \x20 grass on direct queue 1 0.00 to 3.00, +3.00\n\
             \x20 shadows on direct queue 1 2.20 to 4.00, +1.80\n\
             \x20 AO on direct queue 1 1.00 to 1.00, +0.00\n"
        ));
    }

    #[test]
    fn the_game_is_picked_by_its_frames_where_no_pid_is_given() {
        let text = summary(&["A=10:00:01-10:00:05"], None);
        assert!(text.starts_with("game process 7000 (Game.exe), 80 frames\n"));
    }

    #[test]
    fn a_given_pid_is_taken_as_it_is() {
        let text = summary(&["A=10:00:01-10:00:05"], Some(900));
        assert!(text.starts_with("game process 900 (dwm.exe), 1 frames\n"));
        assert!(text.contains("A: no frames"));
    }

    #[test]
    fn a_stretch_with_no_frames_gives_each_step_its_total() {
        let text = summary(&["late=10:00:09.5-10:00:10"], None);
        assert!(text.ends_with(
            "late: no frames, so each step's GPU time is summed over the stretch's 0.5 s\n\
             \x20 late on compute, async 5.0 ms in all\n"
        ));
    }

    #[test]
    fn no_stretch_means_the_whole_session() {
        let text = summary(&[], None);
        assert!(text.contains("session: 80 frames, GPU ms a frame by step"));
        assert!(!text.contains("differ most"));
    }

    #[test]
    fn a_session_folder_is_read_whole() {
        let folder = scratch("steps-session");
        fs::write(folder.join("acevo_diag.csv"), diag()).unwrap();
        fs::write(folder.join("presentmon.csv"), presentmon()).unwrap();
        fs::write(folder.join(STEPS), steps()).unwrap();
        let mut out = Vec::new();
        run(
            &folder,
            &[parse_stretch("A=10:00:01-10:00:05").unwrap()],
            None,
            &mut out,
        )
        .unwrap();
        let text = String::from_utf8(out).unwrap();
        assert!(text.contains("A: 40 frames"));
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_session_with_no_steps_file_names_it() {
        let folder = scratch("steps-missing");
        fs::write(folder.join("acevo_diag.csv"), diag()).unwrap();
        fs::write(folder.join("presentmon.csv"), presentmon()).unwrap();
        let error = run(&folder, &[], None, &mut Vec::new()).unwrap_err();
        assert!(error.to_string().contains("gpu_steps.csv"));
        fs::remove_dir_all(&folder).unwrap();
    }

    fn scratch(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("acevo-tools-{name}-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn a_step_starting_as_the_last_frame_ends_belongs_to_no_frame() {
        let frames = [0, 100, 300, 600, 1000, 1500];
        let steps = [
            StepRow {
                start: 1799,
                gpu_ms: 1.0,
                label: "inside".to_owned(),
            },
            StepRow {
                start: 1800,
                gpu_ms: 1.0,
                label: "at the end".to_owned(),
            },
        ];
        let sums = frame_sums(&frames, &steps);
        assert_eq!(sums.last().unwrap().get("inside"), Some(&1.0));
        assert!(sums.iter().all(|sums| !sums.contains_key("at the end")));
    }

    #[test]
    fn the_last_frame_ends_one_median_frame_gap_after_it_starts() {
        // gaps of 100 to 500, so the median gap is 300 and the last frame,
        // at 1500, takes steps up to 1800
        let frames = [0, 100, 300, 600, 1000, 1500];
        let row = |start, label: &str| StepRow {
            start,
            gpu_ms: 1.0,
            label: label.to_owned(),
        };
        let steps = [row(1750, "late"), row(1850, "past"), row(-5, "early")];
        let sums = frame_sums(&frames, &steps);
        assert_eq!(sums.last().unwrap().get("late"), Some(&1.0));
        assert!(sums.iter().all(|sums| !sums.contains_key("past")));
        assert!(sums.iter().all(|sums| !sums.contains_key("early")));
    }

    #[test]
    fn changes_rank_by_how_far_each_mean_moved_either_way() {
        // sky grows fourfold but moves less than shadows, and fog falls the most
        let before = BTreeMap::from([("AO", 1.0), ("fog", 3.0), ("shadows", 2.2), ("sky", 0.5)]);
        let after = BTreeMap::from([("AO", 0.9), ("fog", 1.0), ("shadows", 4.0), ("sky", 2.0)]);
        let mut out = Vec::new();
        write_changes(&mut out, &before, &after).unwrap();
        assert_eq!(
            String::from_utf8(out).unwrap(),
            "  fog 3.00 to 1.00, -2.00\n\
             \x20 shadows 2.20 to 4.00, +1.80\n\
             \x20 sky 0.50 to 2.00, +1.50\n\
             \x20 AO 1.00 to 0.90, -0.10\n"
        );
    }

    #[test]
    fn a_copy_mark_comes_off_the_name() {
        for (name, step) in [
            ("postProcessingUpdate #1", "postProcessingUpdate"),
            ("volumetrics#0", "volumetrics"),
            ("convolutionCommandList1", "convolutionCommandList"),
            (
                "renderState.beforeRenderUploadCommandLists[0]",
                "renderState.beforeRenderUploadCommandLists",
            ),
            ("drawcallChunk #1.12", "drawcallChunk"),
            ("csm 0cmdlist #1", "csm 0cmdlist"),
            ("tileCulling#10", "tileCulling"),
        ] {
            assert_eq!(step_name(name), step, "{name}");
        }
    }

    #[test]
    fn digits_that_are_no_copy_mark_stay() {
        for name in [
            "reflectionProbe realtimeCubemap 0,1",
            "renderTargetOpen for backbuffer 0",
            "csm 0cmdlist",
            "unnamed list 3",
            "tileCulling",
            "#3",
            "[2]",
            "x[]",
            "list #",
            "chunk #1.",
            "7",
        ] {
            assert_eq!(step_name(name), name);
        }
    }

    #[test]
    #[expect(
        clippy::float_cmp,
        reason = "the milliseconds pass through untouched, so they compare exactly"
    )]
    fn chunks_count_toward_the_step_before_them_on_their_own_queue() {
        let raw = |start, queue: &str, step: &str| RawRow {
            start,
            gpu_ms: 1.0,
            queue: queue.to_owned(),
            step: step.to_owned(),
        };
        let rows = by_step(vec![
            raw(5, "q1", "drawcallChunk #0.0"),
            raw(10, "q1", "ZPrepass dynamic #0"),
            raw(30, "q1", "drawcallChunk #0.1"),
            raw(20, "q1", "drawcallChunk #0.0"),
            raw(25, "q2", "drawcallChunk #0.5"),
            raw(40, "q1", "LBuffer Opaque #1"),
            raw(50, "q1", "drawcallChunk #1.2"),
            raw(45, "q2", "AO #1"),
            raw(55, "q2", "drawcallChunk #1.3"),
        ]);
        let labels: Vec<(i64, &str)> = rows
            .iter()
            .map(|row| (row.start, row.label.as_str()))
            .collect();
        assert_eq!(
            labels,
            [
                (5, "drawcallChunk on q1"),
                (10, "ZPrepass dynamic on q1"),
                (20, "ZPrepass dynamic on q1"),
                (25, "drawcallChunk on q2"),
                (30, "ZPrepass dynamic on q1"),
                (40, "LBuffer Opaque on q1"),
                (45, "AO on q2"),
                (50, "LBuffer Opaque on q1"),
                (55, "AO on q2"),
            ]
        );
        assert!(rows.iter().all(|row| row.gpu_ms == 1.0));
    }
}
