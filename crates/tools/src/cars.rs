//! Whether the physics keeps up with the clock, how far the frames run ahead
//! of it, and whether the player's car jumps. A race with many cars or a full
//! server slows the physics first.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

use crate::figures::{middle, sorted};
use crate::report::line;
use crate::session::cars::{Drive, Step, length};
use crate::session::frames::Shown;
use crate::session::{Session, SessionError, Watch, whole};

/// Two steps further apart than this many milliseconds have a pause or a load
/// between them.
const PAUSE: f64 = 500.0;

/// A second counts where the physics ran through so many milliseconds of it,
/// and it kept up where it did this share of the time that went by.
const RAN: f64 = 875.0;
const KEPT_UP: f64 = 0.98;

/// The mod moves the cars of a frame on from the last step for so many
/// milliseconds at most.
const CARRIED: f64 = 45.0;

/// How far off its own speed a car has to go in one step to have jumped, in
/// metres.
const JUMP: f64 = 0.25;

/// How many seconds and jumps are named.
const NAMED: usize = 10;

pub fn run(folder: &Path, out: &mut dyn Write) -> Result<(), SessionError> {
    let session = Session::open(folder)?;
    let steps = session.physics()?;
    let most = steps.iter().map(|step| step.cars).max().unwrap_or_default();
    writeln!(
        out,
        "{} steps of the physics, with up to {most} cars",
        steps.len()
    )?;
    write_pace(&steps, out)?;
    write_ahead(&session.shown()?, &Drive::of(&steps), out)?;
    write_jumps(&steps, out)?;
    Ok(())
}

/// Two steps one behind the other with no pause between them, and how much
/// time went by on the wall and in the physics, in milliseconds.
fn pairs(steps: &[Step]) -> impl Iterator<Item = (&Step, &Step, f64, f64)> {
    steps
        .iter()
        .zip(steps.iter().skip(1))
        .map(|(one, next)| {
            let wall = (next.at - one.at) * 1000.0;
            (one, next, wall, next.end_ms - one.end_ms)
        })
        .filter(|&(_, _, wall, went)| wall < PAUSE && (0.0..PAUSE).contains(&went))
}

fn write_pace(steps: &[Step], out: &mut dyn Write) -> Result<(), SessionError> {
    let mut seconds: BTreeMap<i64, (f64, f64)> = BTreeMap::new();
    let mut longest = 0.0_f64;
    for (one, _, wall, went) in pairs(steps) {
        let second = seconds.entry(whole(one.at.floor())).or_default();
        second.0 += wall;
        second.1 += went;
        longest = longest.max(wall);
    }
    seconds.retain(|_, (wall, _)| *wall >= RAN);
    let behind: Vec<(&i64, f64)> = seconds
        .iter()
        .map(|(second, (wall, went))| (second, went / wall))
        .filter(|&(_, pace)| pace < KEPT_UP)
        .collect();
    line(
        out,
        "pace",
        &format!(
            "kept up with the clock in {} of {} seconds, the longest time without a step {longest:.0} ms",
            seconds.len().saturating_sub(behind.len()),
            seconds.len()
        ),
    )?;
    let mut slowest = behind;
    slowest.sort_by(|(_, one), (_, other)| one.total_cmp(other));
    for (&second, pace) in slowest.into_iter().take(NAMED) {
        let at = Watch(seconds_of(second));
        writeln!(out, "      {at}  at {:.0} of 100", pace * 100.0)?;
    }
    Ok(())
}

/// A second of the day as the clock wants it, which has 86,400 of them.
fn seconds_of(second: i64) -> f64 {
    u32::try_from(second).map_or(0.0, f64::from)
}

/// How far the moment of a frame lies ahead of the last step the physics has
/// done, which is how far its cars have to be moved on.
fn write_ahead(shown: &[Shown], drive: &Drive, out: &mut dyn Write) -> Result<(), SessionError> {
    let ahead = sorted(
        shown
            .iter()
            .filter(|frame| drive.drives_on(frame.at))
            .map(|frame| (frame.now_ms - frame.step_end_ms).max(0.0)),
    );
    let Some(furthest) = ahead.last() else {
        return Ok(());
    };
    let one_in_100 = ahead.get(ahead.len().saturating_mul(99) / 100);
    let too_far = ahead.iter().filter(|&&ms| ms > CARRIED).count();
    line(
        out,
        "frames",
        &format!(
            "{:.1} ms ahead of the physics in the middle, {:.1} in one of 100, {furthest:.1} at most, {too_far} of {} by more than the {CARRIED:.0} the mod moves the cars on",
            middle(&ahead),
            one_in_100.unwrap_or(furthest),
            ahead.len()
        ),
    )?;
    Ok(())
}

/// Where the player's car went further in a step than its speed takes it.
fn write_jumps(steps: &[Step], out: &mut dyn Write) -> Result<(), SessionError> {
    let mut jumps = Vec::new();
    for (one, next, _, went) in pairs(steps) {
        if let Some((from, to)) = one.own.zip(next.own) {
            let [x, y, z] = to.place;
            let [from_x, from_y, from_z] = from.place;
            let way = length([x - from_x, y - from_y, z - from_z]);
            let fits = from.pace().max(to.pace()) * went / 1000.0;
            if way - fits > JUMP {
                jumps.push((next.at, way - fits));
            }
        }
    }
    line(
        out,
        "the player's car",
        &format!("jumped {} times", jumps.len()),
    )?;
    for (at, off) in jumps.into_iter().take(NAMED) {
        writeln!(out, "      {}  by {off:.2} m", Watch(at))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use super::*;
    use crate::session::cars::tests::{along, step_bytes};
    use crate::session::tests::{Folder, counter};

    /// Ten seconds of driving at 30 m/s with a step every 10 ms. From second
    /// 4 to 5 the physics makes half of what goes by, and in second 6 the car
    /// jumps by a metre. After it comes a pause of two seconds.
    fn session(name: &str) -> Folder {
        let mut cars = Vec::new();
        let mut clocks = "frame_counter,frame_ms,took_s,taken_counter,step_end_ms\n".to_owned();
        let (mut end, mut x) = (0.0, 0.0);
        for step in 0..=1000_u32 {
            let at = f64::from(step) / 100.0;
            let went = if (4.0..5.0).contains(&at) { 5.0 } else { 10.0 };
            let own = Some(along(x, 30.0));
            cars.extend(step_bytes(counter(at), end, 3, own));
            // every tenth frame is further ahead, one as far as the mod goes and one beyond it
            let ahead = match step {
                700 => 50.0,
                710 => 45.0,
                _ if step % 10 == 0 => 8.0,
                _ => 4.0,
            };
            let frame = counter(at + 0.001);
            writeln!(clocks, "{frame},{},0,{frame},{end}", end + ahead).unwrap();
            end += went;
            x += 30.0 * went / 1000.0 + if step == 600 { 1.0 } else { 0.0 };
        }
        cars.extend(step_bytes(counter(12.0), end, 3, Some(along(900.0, 30.0))));
        let diag = "counter,time,video_used_mb,video_budget_mb,commit_mb\n\
                    90000000,10:00:00.000,,,\n90000000,10:00:00.000,,,\n\
                    190000000,10:00:10.000,,,\n";
        Folder::with(
            name,
            &[
                ("acevo_diag.csv", diag.as_bytes()),
                ("acevo_cars.bin", &cars),
                ("acevo_clocks.csv", clocks.as_bytes()),
            ],
        )
    }

    #[test]
    fn a_physics_that_falls_behind_and_a_car_that_jumps_are_told() {
        let folder = session("cars");
        let mut out = Vec::new();
        run(&folder.0, &mut out).unwrap();
        assert_eq!(
            String::from_utf8(out).unwrap(),
            "\
1002 steps of the physics, with up to 3 cars
  pace                    kept up with the clock in 9 of 10 seconds, the longest time without a step 10 ms
      10:00:04  at 50 of 100
  frames                  4.0 ms ahead of the physics in the middle, 8.0 in one of 100, 50.0 at most, 1 of 700 by more than the 45 the mod moves the cars on
  the player's car        jumped 1 times
      10:00:06  by 1.00 m
"
        );
    }

    /// Steps done at these seconds, which end at these milliseconds of the
    /// physics, with a car that stands at these metres.
    fn steps(steps: &[(f64, f64, f64)]) -> Vec<Step> {
        steps
            .iter()
            .map(|&(at, end_ms, x)| Step {
                at,
                end_ms,
                cars: 1,
                own: Some(along(x, 0.0)),
            })
            .collect()
    }

    fn said(write: impl Fn(&mut dyn Write) -> Result<(), SessionError>) -> String {
        let mut out = Vec::new();
        write(&mut out).unwrap();
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn half_a_second_between_two_steps_is_a_pause() {
        let apart = steps(&[(1.0, 0.0, 0.0), (1.5, 9.0, 0.0), (1.875, 18.0, 0.0)]);
        let walls: Vec<f64> = pairs(&apart).map(|(_, _, wall, _)| wall).collect();
        assert_eq!(walls, [375.0]);
    }

    #[test]
    fn a_second_counts_from_seven_eighths_of_it_on() {
        // just as much of the clock, and just as slow, as still counts and still keeps up
        let enough = steps(&[(1.0, 0.0, 0.0), (1.4375, 428.75, 0.0), (1.875, 857.5, 0.0)]);
        let text = said(|out| write_pace(&enough, out));
        assert!(text.contains("in 1 of 1 seconds"), "{text}");
        let slower = steps(&[(1.0, 0.0, 0.0), (1.4375, 428.0, 0.0), (1.875, 857.0, 0.0)]);
        let text = said(|out| write_pace(&slower, out));
        assert!(text.contains("in 0 of 1 seconds"), "{text}");
        let short = steps(&[(1.0, 0.0, 0.0), (1.4375, 437.0, 0.0), (1.75, 750.0, 0.0)]);
        let text = said(|out| write_pace(&short, out));
        assert!(text.contains("in 0 of 0 seconds"), "{text}");
    }

    #[test]
    fn a_quarter_of_a_metre_is_no_jump() {
        let steps = steps(&[(1.0, 0.0, 0.0), (1.1, 3.0, 0.25), (1.2, 6.0, 0.75)]);
        let text = said(|out| write_jumps(&steps, out));
        assert!(text.contains("jumped 1 times"), "{text}");
        assert!(text.ends_with("by 0.50 m\n"), "{text}");
    }

    #[test]
    fn a_session_with_no_step_has_no_pace() {
        let diag = crate::session::tests::DIAG_CSV;
        let clocks = "frame_counter,frame_ms,took_s,taken_counter,step_end_ms\n";
        let folder = Folder::with(
            "cars-none",
            &[
                ("acevo_diag.csv", diag.as_bytes()),
                ("acevo_cars.bin", b""),
                ("acevo_clocks.csv", clocks.as_bytes()),
            ],
        );
        let mut out = Vec::new();
        run(&folder.0, &mut out).unwrap();
        let text = String::from_utf8(out).unwrap();
        assert!(text.starts_with("0 steps of the physics, with up to 0 cars\n"));
        assert!(text.contains("in 0 of 0 seconds"), "{text}");
    }
}
