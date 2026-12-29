//! One drive in short, how fast it ran, whether the game's own thread or the
//! graphics card set the pace, what the card spent its time on, the memory
//! and the heat.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

use crate::figures::{Speed, amount, mean, share_under};
use crate::report::{if_there, line, of_100};
use crate::session::around::Surroundings;
use crate::session::card::Card;
use crate::session::cars::Drive;
use crate::session::frames::Frame;
use crate::session::{Memory, Session, SessionError, Span, Stretch, Watch, whole};

/// A frame that waited for the graphics card for less than this many
/// milliseconds did not wait for it.
const NO_WAIT: f64 = 0.15;

/// How many of the card's steps are named.
const NAMED: usize = 10;

/// Writes what a session's drives were like, without the frames near a pause,
/// a load or a stop, or what these stretches of it were like with all their
/// frames. `every` puts a line for each so many seconds below.
pub fn run(
    folder: &Path,
    stretches: &[Stretch],
    every: Option<f64>,
    out: &mut dyn Write,
) -> Result<(), SessionError> {
    let session = Session::open(folder)?;
    let frames = session.frames()?;
    let card = if_there(session.card(&frames), out)?;
    let drive = Drive::of(&if_there(session.physics(), out)?.unwrap_or_default());
    let by_hand = !stretches.is_empty();
    let stretches = if by_hand {
        stretches.to_vec()
    } else {
        stays(&session)?
    };
    let mut any = false;
    for stretch in &stretches {
        let chosen: Vec<(usize, &Frame)> = frames
            .iter()
            .enumerate()
            .filter(|(_, frame)| stretch.span.has(frame.at))
            .filter(|(_, frame)| by_hand || drive.drives_on(frame.at))
            .collect();
        let ms: Vec<f64> = chosen.iter().map(|(_, frame)| frame.ms).collect();
        let Some(speed) = Speed::of(ms.iter().copied()) else {
            if by_hand {
                writeln!(out, "{} has no frame", stretch.name)?;
            }
            continue;
        };
        any = true;
        write_title(stretch, &speed, &chosen, out)?;
        write_speed(&speed, &ms, out)?;
        write_work(&chosen, card.as_ref(), out)?;
        write_memory(&session.memory, &stretch.span, out)?;
        write_around(&session.around(&stretch.span)?, out)?;
        if let Some(every) = every {
            write_parts(&chosen, every, out)?;
        }
    }
    if !any && !by_hand {
        writeln!(
            out,
            "the car drives nowhere in this session, so name a stretch as name=HH:MM:SS-HH:MM:SS"
        )?;
    }
    Ok(())
}

/// The stays in a world by the game's own log, or the whole session where it
/// has none.
pub(crate) fn stays(session: &Session) -> Result<Vec<Stretch>, SessionError> {
    let whole = || Stretch {
        name: "the session".to_owned(),
        span: Span::ALL,
    };
    let Some(log) = session.game_log()? else {
        return Ok(vec![whole()]);
    };
    let stays = log.stays.into_iter().map(|stay| Stretch {
        name: stay.scene,
        span: stay.span,
    });
    Ok(stays.collect())
}

fn write_title(
    stretch: &Stretch,
    speed: &Speed,
    frames: &[(usize, &Frame)],
    out: &mut dyn Write,
) -> Result<(), SessionError> {
    let first = frames.first().map_or(0.0, |(_, frame)| frame.at);
    let last = frames.last().map_or(0.0, |(_, frame)| frame.at);
    writeln!(
        out,
        "{}, {} to {}, {} frames in {:.0} s",
        stretch.name,
        Watch(first),
        Watch(last),
        speed.frames,
        speed.took_ms / 1000.0
    )?;
    Ok(())
}

fn write_speed(speed: &Speed, ms: &[f64], out: &mut dyn Write) -> Result<(), SessionError> {
    let Speed {
        middle,
        average,
        low,
        longest_ms,
        took_ms,
        ..
    } = speed;
    line(
        out,
        "frames a second",
        &format!(
            "{middle:.1} in the middle, {average:.1} on average, {low:.1} over the slowest hundredth"
        ),
    )?;
    line(
        out,
        "slow frames",
        &format!(
            "{} under 80, {} under 70, {} under 60",
            of_100(share_under(80.0, ms)),
            of_100(share_under(70.0, ms)),
            of_100(share_under(60.0, ms))
        ),
    )?;
    let over = |limit: f64| ms.iter().filter(|&&ms| ms > limit).count();
    line(
        out,
        "long frames",
        &format!(
            "{} over 25 ms, {:.1} a minute, {} over 40 ms, the longest {longest_ms:.0} ms",
            over(25.0),
            amount(over(25.0)) * 60_000.0 / took_ms,
            over(40.0)
        ),
    )?;
    Ok(())
}

/// Who set the pace, and what the graphics card spent a frame on.
fn write_work(
    frames: &[(usize, &Frame)],
    card: Option<&Card>,
    out: &mut dyn Write,
) -> Result<(), SessionError> {
    let waits: Vec<f64> = frames.iter().map(|(_, frame)| frame.waits()).collect();
    let work: Vec<f64> = frames
        .iter()
        .map(|(_, frame)| frame.ms - frame.waits())
        .collect();
    let paced = waits.iter().filter(|&&waits| waits >= NO_WAIT).count();
    line(
        out,
        "the game's thread",
        &format!(
            "works {:.2} ms a frame and waits {:.2}, so the graphics card sets the pace in {}",
            mean(&work),
            mean(&waits),
            of_100(amount(paced) / amount(waits.len()))
        ),
    )?;
    let Some(card) = card else {
        return Ok(());
    };
    let mut steps: BTreeMap<usize, f64> = BTreeMap::new();
    for (step, ms) in frames.iter().flat_map(|&(frame, _)| card.frame(frame)) {
        *steps.entry(step).or_default() += ms / amount(frames.len());
    }
    line(
        out,
        "the graphics card",
        &format!(
            "works {:.2} ms a frame, most of it on",
            steps.values().sum::<f64>()
        ),
    )?;
    let mut steps: Vec<(usize, f64)> = steps.into_iter().collect();
    steps.sort_by(|(_, one), (_, other)| other.total_cmp(one));
    for (step, ms) in steps.into_iter().take(NAMED) {
        writeln!(out, "      {ms:>6.2}  {}", card.name(step))?;
    }
    Ok(())
}

fn write_memory(memory: &[Memory], span: &Span, out: &mut dyn Write) -> Result<(), SessionError> {
    let rows: Vec<&Memory> = memory.iter().filter(|row| span.has(row.at)).collect();
    let used = rows.iter().filter_map(|row| row.video_used).max();
    let budget = rows.iter().filter_map(|row| row.video_budget).min();
    if let Some((used, budget)) = used.zip(budget) {
        line(
            out,
            "video memory",
            &format!("up to {used} MB, where Windows gives it {budget} at least"),
        )?;
    }
    if let Some(commit) = rows.iter().filter_map(|row| row.commit).max() {
        line(out, "the game's memory", &format!("up to {commit} MB"))?;
    }
    Ok(())
}

fn write_around(around: &Surroundings, out: &mut dyn Write) -> Result<(), SessionError> {
    if let Some((used, total)) = around.used_mb.zip(around.total_mb) {
        let waits = around.waits.unwrap_or_default();
        line(
            out,
            "texture memory",
            &format!("up to {used} of {total} MB, {waits} waits for room in it"),
        )?;
    }
    if let Some(card) = around.card {
        line(
            out,
            "heat",
            &format!(
                "up to {:.0} degrees at {:.0} MHz and {:.0} W, held back by it {} of the time",
                card.heat,
                card.clock,
                card.power,
                of_100(card.held_back)
            ),
        )?;
    }
    Ok(())
}

/// A line for each so many seconds.
fn write_parts(
    frames: &[(usize, &Frame)],
    every: f64,
    out: &mut dyn Write,
) -> Result<(), SessionError> {
    let start = frames.first().map_or(0.0, |(_, frame)| frame.at);
    let mut parts: BTreeMap<i64, Vec<f64>> = BTreeMap::new();
    for (_, frame) in frames {
        let part = whole(((frame.at - start) / every).floor());
        parts.entry(part).or_default().push(frame.ms);
    }
    let mut at = start;
    for number in 0..=parts.keys().last().copied().unwrap_or_default() {
        if let Some(speed) = parts
            .get(&number)
            .and_then(|ms| Speed::of(ms.iter().copied()))
        {
            writeln!(
                out,
                "    {}  {:>5.1} in the middle  {:>5.1} on average  the longest {:>3.0} ms",
                Watch(at),
                speed.middle,
                speed.average,
                speed.longest_ms
            )?;
        }
        at += every;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use super::*;
    use crate::session::cars::tests::{along, step_bytes};
    use crate::session::tests::{DIAG_CSV, Folder, counter};

    const POOLS: &str = "counter,time,tiles_used,tiles_total,tile_waits\n\
                         1,10:00:02.200,9600,16000,2\n1,10:00:03.900,16000,16000,90\n";

    const LOG: &str = "\
[2026-12-13 10:00:00.000] [dataUtils] [info] Finished loading car_dealership.scene
[2026-12-13 10:00:01.000] [gameplay] [info] GameScenePresenter dtor (0x1)
[2026-12-13 10:00:01.500] [dataUtils] [info] Finished loading eifel.scene
[2026-12-13 10:00:03.500] [gameplay] [info] GameScenePresenter dtor (0x1)
";

    /// Frames of 20 ms from second 1 to 4 after ten, of 50 every half second,
    /// each with 4 ms of waiting in every other one, and 8 ms of the card's.
    /// The car drives from the start to second 5, so only the frames of second
    /// 2 have two seconds of it to either side.
    fn session(name: &str, log: Option<&str>) -> Folder {
        let mut steps = "counter,frame_us,all,steps\n".to_owned();
        let mut lists = "start_counter,end_counter,gpu_ms,queue,step\n".to_owned();
        for frame in 0..150_u32 {
            let start = counter(1.0 + f64::from(frame) * 0.02);
            let took = if frame % 25 == 0 { 50_000 } else { 20_000 };
            let waits = if frame % 2 == 0 { " 1F1C285:4000" } else { "" };
            writeln!(steps, "{start},{took},1,0:900{waits}").unwrap();
            writeln!(lists, "{start},{start},6.0,q,ground #0").unwrap();
            writeln!(lists, "{start},{start},2.0,q,sky").unwrap();
        }
        let mut physics = Vec::new();
        for at in [0.5, 1.5, 2.5, 3.5, 4.5] {
            physics.extend(step_bytes(counter(at), 0.0, 1, Some(along(0.0, 30.0))));
        }
        let mut files = vec![
            ("acevo_diag.csv", DIAG_CSV.as_bytes()),
            ("acevo_steps.csv", steps.as_bytes()),
            ("gpu_steps.csv", lists.as_bytes()),
            ("acevo_cars.bin", &physics),
            ("acevo_pools.csv", POOLS.as_bytes()),
        ];
        files.extend(log.map(|log| ("log-261213-100000.txt", log.as_bytes())));
        Folder::with(name, &files)
    }

    fn said(folder: &Folder, stretches: &[&str], every: Option<f64>) -> String {
        let stretches: Vec<Stretch> = stretches
            .iter()
            .map(|text| Stretch::parse(text).unwrap())
            .collect();
        let mut out = Vec::new();
        run(&folder.0, &stretches, every, &mut out).unwrap();
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn a_drive_is_told_where_the_car_drives() {
        let folder = session("drive", Some(LOG));
        assert_eq!(
            said(&folder, &[], None),
            "\
eifel, 10:00:02 to 10:00:02, 50 frames in 1 s
  frames a second         50.0 in the middle, 47.2 on average, 20.0 over the slowest hundredth
  slow frames             100 of 100 under 80, 100 of 100 under 70, 100 of 100 under 60
  long frames             2 over 25 ms, 113.2 a minute, 2 over 40 ms, the longest 50 ms
  the game's thread       works 19.20 ms a frame and waits 2.00, so the graphics card sets the pace in 50 of 100
  the graphics card       works 8.00 ms a frame, most of it on
        6.00  ground
        2.00  sky
  video memory            up to 999 MB, where Windows gives it 4900 at least
  the game's memory       up to 9999 MB
  texture memory          up to 600 of 1000 MB, 2 waits for room in it
"
        );
    }

    #[test]
    fn a_frame_of_just_25_or_40_ms_is_not_over_it() {
        let ms = [10.0, 25.0, 40.0, 41.0];
        let mut out = Vec::new();
        write_speed(&Speed::of(ms).unwrap(), &ms, &mut out).unwrap();
        let text = String::from_utf8(out).unwrap();
        assert!(text.contains("2 over 25 ms"), "{text}");
        assert!(text.contains("1 over 40 ms"), "{text}");
    }

    #[test]
    fn the_card_sets_the_pace_where_the_thread_waits_long_enough_for_it() {
        let waited = |ms| Frame {
            counter: 0,
            at: 0.0,
            ms: 10.0,
            steps: vec![(0x1F1_C285, ms)],
        };
        let frames = [NO_WAIT, 4.0, 5.0, 0.0].map(waited);
        let numbered: Vec<(usize, &Frame)> = frames.iter().enumerate().collect();
        let mut out = Vec::new();
        write_work(&numbered, None, &mut out).unwrap();
        let text = String::from_utf8(out).unwrap();
        assert!(text.ends_with("sets the pace in 75 of 100\n"), "{text}");
    }

    #[test]
    fn a_stretch_by_hand_has_all_its_frames_and_a_line_for_each_part() {
        let folder = session("drive-by-hand", Some(LOG));
        let text = said(
            &folder,
            &["all=10:00:01-10:00:04", "none=11:00:00-11:01:00"],
            Some(1.0),
        );
        assert!(text.starts_with("all, 10:00:01 to 10:00:03, 150 frames in 3 s\n"));
        let parts = "    10:00:01   50.0 in the middle   47.2 on average  the longest  50 ms\n\
                     \x20   10:00:02   50.0 in the middle   47.2 on average  the longest  50 ms\n\
                     \x20   10:00:03   50.0 in the middle   47.2 on average  the longest  50 ms\n\
                     none has no frame\n";
        assert!(text.ends_with(parts), "{text}");
    }

    #[test]
    fn a_session_with_no_game_log_is_one_stretch_and_one_with_no_drive_says_so() {
        let folder = session("drive-no-log", None);
        assert!(said(&folder, &[], None).starts_with("the session, 10:00:02 to"));
        let garage = "[2026-12-13 10:00:00.000] [dataUtils] [info] Finished loading a.scene\n\
                      [2026-12-13 10:00:01.900] [gameplay] [info] GameScenePresenter dtor\n";
        let folder = session("drive-nowhere", Some(garage));
        assert_eq!(
            said(&folder, &[], None),
            "the car drives nowhere in this session, so name a stretch as name=HH:MM:SS-HH:MM:SS\n"
        );
    }
}
