//! What a player waits for, the start of the game up to its menu, each load of
//! a world, and each way back to the drive after a pause.

use std::io::Write;
use std::path::Path;

use crate::report::line;
use crate::session::game_log::{GameLog, Load, Pause};
use crate::session::{Session, SessionError, Watch};

/// How many parts of a load are named.
const NAMED: usize = 4;

/// The time all threads of a load get, which is no part of its own.
const NO_PART: &str = "Loading thread boost";

/// The physics has gone on once a step ended so many milliseconds behind the
/// one the pause stood at.
const GONE_ON: f64 = 0.5;

/// How long the frames count that come as the world goes on, in seconds.
const AFTER: f64 = 1.0;

pub fn run(folders: &[impl AsRef<Path>], out: &mut dyn Write) -> Result<(), SessionError> {
    for folder in folders {
        let folder = folder.as_ref();
        writeln!(out, "{}", folder.display())?;
        let session = Session::open(folder)?;
        let Some(log) = session.game_log()? else {
            writeln!(out, "  the game's own log is not in the session")?;
            continue;
        };
        write_start(&log, out)?;
        for load in &log.loads {
            write_load(load, out)?;
        }
        write_pauses(&session, &log.pauses, out)?;
    }
    Ok(())
}

fn write_start(log: &GameLog, out: &mut dyn Write) -> Result<(), SessionError> {
    let Some((started, menu)) = log.started.zip(log.menu) else {
        line(out, "start", "the menu never stood")?;
        return Ok(());
    };
    let pipelines = log.pipelines.as_ref().and_then(|pipelines| {
        let took = pipelines.took?;
        let count = &pipelines.count;
        Some(format!(", {took:.1} of them for {count} pipelines"))
    });
    line(
        out,
        "start",
        &format!(
            "{:.1} s to the menu{}",
            menu - started,
            pipelines.unwrap_or_default()
        ),
    )?;
    Ok(())
}

fn write_load(load: &Load, out: &mut dyn Write) -> Result<(), SessionError> {
    let Some((to, total)) = load.to.zip(load.total.as_ref()) else {
        line(
            out,
            &format!("load of {}", load.scene),
            &format!("from {}, never done", Watch(load.from)),
        )?;
        return Ok(());
    };
    line(
        out,
        &format!("load of {}", load.scene),
        &format!(
            "{total} from {}, the world stood after {:.2} s",
            Watch(load.from),
            to - load.from
        ),
    )?;
    let mut parts: Vec<_> = load
        .parts
        .iter()
        .filter(|part| part.name != NO_PART)
        .collect();
    parts.sort_by(|one, other| other.percent.total_cmp(&one.percent));
    for part in parts.into_iter().take(NAMED) {
        writeln!(out, "      {:>8}  {}", part.took, part.name)?;
    }
    Ok(())
}

/// How long the world stood still after the player went on, and the longest
/// frame as it moved again.
fn write_pauses(
    session: &Session,
    pauses: &[Pause],
    out: &mut dyn Write,
) -> Result<(), SessionError> {
    let ended: Vec<(&Pause, f64)> = pauses
        .iter()
        .filter_map(|pause| Some((pause, pause.resumed?)))
        .collect();
    if ended.is_empty() {
        return Ok(());
    }
    let shown = session.shown()?;
    let frames = session.frames()?;
    for (pause, resumed) in ended {
        let mut after = shown.iter().skip_while(|frame| frame.at < resumed);
        let stands = after.next().map(|frame| frame.step_end_ms);
        let on = stands.and_then(|stands| {
            after
                .find(|frame| frame.step_end_ms > stands + GONE_ON)
                .map(|frame| frame.at)
        });
        let Some(on) = on else {
            line(
                out,
                "pause",
                &format!("at {}, and the world never went on", Watch(pause.from)),
            )?;
            continue;
        };
        let longest = frames
            .iter()
            .filter(|frame| on <= frame.at && frame.at < on + AFTER)
            .map(|frame| frame.ms)
            .fold(0.0, f64::max);
        let screen = pause.screen.map_or_else(String::new, |screen| {
            format!(
                ", the driving screen was there after {:.0}",
                (screen - resumed) * 1000.0
            )
        });
        line(
            out,
            "pause",
            &format!(
                "at {}, the world went on {:.0} ms after the player{screen}, the longest frame then {longest:.0} ms",
                Watch(pause.from),
                (on - resumed) * 1000.0
            ),
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;
    use std::path::PathBuf;

    use super::*;
    use crate::session::tests::{DIAG_CSV, Folder, counter};

    const LOG: &str = "\
[2026-12-13 09:59:50.000] [others] [info] Build release 0.10.2
[2026-12-13 09:59:51.000] [rendering] [info] PSO Cache: preloading 677 pipelines (loaded)
[2026-12-13 09:59:53.500] [rendering] [info] PSO Cache: preload completed, 677 PSOs in cache
[2026-12-13 10:00:00.380] [dataUtils] [info] Last ui url loaded coui://uiresources/menu.html
[2026-12-13 10:00:00.400] [dataUtils] [info] [LoadingProfiler] ===== Loading started: eifel.scene =====
[2026-12-13 10:00:01.000] [dataUtils] [info] Finished loading eifel.scene
[2026-12-13 10:00:01.250] [dataUtils] [info] [LoadingProfiler] ===== Loading complete: eifel.scene - total 1.10 s =====
[2026-12-13 10:00:01.250] [dataUtils] [info] [LoadingProfiler]   Commit meshes          0.11 s   10.0%  [A]
[2026-12-13 10:00:01.250] [dataUtils] [info] [LoadingProfiler]   Loading thread boost   1.00 s   90.0%  [A]
[2026-12-13 10:00:01.250] [dataUtils] [info] [LoadingProfiler]   Streaming              659 ms   59.9%  [A]
[2026-12-13 10:00:02.000] [gameface] [info] request made GameModeRequestPause
[2026-12-13 10:00:02.500] [gameface] [info] request made GameModeRequestResume
[2026-12-13 10:00:02.750] [dataUtils] [info] Last ui url loaded coui://uiresources/hud.html
[2026-12-13 10:00:05.000] [gameface] [info] request made GameModeRequestPause
[2026-12-13 10:00:05.500] [gameface] [info] request made GameModeRequestResume
[2026-12-13 10:00:06.000] [gameface] [info] request made GameModeRequestPause
[2026-12-13 10:00:07.000] [dataUtils] [info] [LoadingProfiler] ===== Loading started: monza.scene =====
";

    /// The world stands from second 2 on, and goes on at 2.875 with its longest
    /// frame. A longer one comes just a second later.
    fn session(name: &str, log: Option<&str>) -> Folder {
        let mut clocks = "frame_counter,frame_ms,took_s,taken_counter,step_end_ms\n".to_owned();
        let mut steps = "counter,frame_us,all,steps\n".to_owned();
        for (at, end, us) in [
            (2.4, 100.0, 70_000),
            (2.6, 100.0, 60_000),
            (2.8, 100.5, 50_000),
            (2.875, 103.0, 33_000),
            (3.8, 900.0, 31_000),
            (3.875, 900.0, 99_000),
        ] {
            let at = counter(at);
            writeln!(clocks, "{at},0,0,{at},{end}").unwrap();
            writeln!(steps, "{at},{us},1,").unwrap();
        }
        let mut files = vec![
            ("acevo_diag.csv", DIAG_CSV.as_bytes()),
            ("acevo_clocks.csv", clocks.as_bytes()),
            ("acevo_steps.csv", steps.as_bytes()),
        ];
        files.extend(log.map(|log| ("log-261213-100000.txt", log.as_bytes())));
        Folder::with(name, &files)
    }

    #[test]
    fn a_launch_says_what_the_player_waited_for() {
        let folder = session("loads", Some(LOG));
        let other = session("loads-no-log", None);
        let folders: [PathBuf; 2] = [folder.0.clone(), other.0.clone()];
        let mut out = Vec::new();
        run(&folders, &mut out).unwrap();
        let expected = format!(
            "\
{}
  start                   10.4 s to the menu, 2.5 of them for 677 pipelines
  load of eifel           1.10 s from 10:00:00, the world stood after 0.60 s
        659 ms  Streaming
        0.11 s  Commit meshes
  load of monza           from 10:00:07, never done
  pause                   at 10:00:02, the world went on 375 ms after the player, the driving screen was there after 250, the longest frame then 33 ms
  pause                   at 10:00:05, and the world never went on
{}
  the game's own log is not in the session
",
            folder.0.display(),
            other.0.display()
        );
        assert_eq!(String::from_utf8(out).unwrap(), expected);
    }

    #[test]
    fn a_launch_that_never_came_to_the_menu_says_so() {
        let folder = session("loads-no-menu", Some("[2026-12-13 10:00:00.000] a line\n"));
        let mut out = Vec::new();
        run(&[&folder.0], &mut out).unwrap();
        let text = String::from_utf8(out).unwrap();
        assert!(text.ends_with("  start                   the menu never stood\n"));
    }
}
