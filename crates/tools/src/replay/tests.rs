//! Two passes held against each other from their files, as a launch leaves
//! them.

use std::fmt::Write as _;

use super::*;

/// Counts of the performance counter a second, and its value and the time of
/// day as a launch starts.
const RATE: f64 = 10_000_000.0;
const START: i64 = 50_000_000;

/// A launch's session folder under the temporary folder, removed with it.
struct Session(PathBuf);

impl Drop for Session {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

/// How one pass went.
#[derive(Clone, Copy)]
struct Drive {
    /// How long the frames take, and the ones from second 20 to 22.
    ms: f64,
    slow_ms: f64,
    /// How far beside the old one the camera drives.
    aside: f64,
    /// The seconds whose picture shows a thing the others do not.
    odd_picture: Option<u32>,
}

const DRIVE: Drive = Drive {
    ms: 14.0,
    slow_ms: 14.0,
    aside: 0.0,
    odd_picture: None,
};

impl Session {
    fn new(name: &str) -> Session {
        let path = std::env::temp_dir().join(format!("acevo-replay-{name}-{}", std::process::id()));
        if path.exists() {
            fs::remove_dir_all(&path).unwrap();
        }
        fs::create_dir_all(&path).unwrap();
        Session(path)
    }

    /// Writes the files a launch writes every quarter second and the card's.
    fn with_files(self, tiles: u32, clock: u32) -> Session {
        let mut diag =
            "counter,time,video_used_mb,video_budget_mb,shared_used_mb,commit_mb,working_set_mb\n"
                .to_owned();
        let mut pools =
            "counter,time,tiles_used,tiles_total,tiles_peak,mesh_budget_mb,tile_waits\n".to_owned();
        let mut gpu = "timestamp, temperature.gpu, clocks.current.graphics [MHz], power.draw [W], clocks_event_reasons.sw_power_cap, clocks_event_reasons.hw_slowdown, clocks_event_reasons.sw_thermal_slowdown, clocks_event_reasons.hw_thermal_slowdown\n".to_owned();
        for second in 0..60_u32 {
            let counter = START + i64::from(second) * 10_000_000;
            let time = format!("10:00:{second:02}.000");
            writeln!(diag, "{counter},{time},4000,5000,100,9000,8000").unwrap();
            // the pool fills up by the half of the drive
            let used = tiles - 160 + (second * 16).min(160);
            writeln!(pools, "{counter},{time},{used},{tiles},{used},400,2").unwrap();
            writeln!(
                gpu,
                "2026/12/24 {time}, 7{}, {clock} MHz, 90.0 W, Not Active, Not Active, Not Active, Not Active",
                second % 5
            )
            .unwrap();
        }
        fs::write(self.0.join("acevo_diag.csv"), diag).unwrap();
        fs::write(self.0.join("acevo_pools.csv"), pools).unwrap();
        fs::write(self.0.join("gpu.csv"), gpu).unwrap();
        self
    }

    /// Writes a pass of 40 s with a picture every two seconds up to six.
    fn pass(&self, name: &str, drive: Drive) -> PathBuf {
        let folder = self.0.join(name);
        fs::create_dir_all(folder.join("pictures")).unwrap();
        let mut frames =
            "counter,frame_ms,replay_s,angle,x,y,z,ahead_x,ahead_y,ahead_z\n".to_owned();
        let mut at = 0.0;
        while at < 40.0 {
            let ms = if (20.0..22.0).contains(&at) {
                drive.slow_ms
            } else {
                drive.ms
            };
            at += ms / 1000.0;
            line(&mut frames, at, ms, drive.aside);
        }
        fs::write(folder.join("frames.csv"), frames).unwrap();
        let mut frames =
            "counter,frame_ms,replay_s,angle,x,y,z,ahead_x,ahead_y,ahead_z\n".to_owned();
        for step in 0..=420_u32 {
            line(&mut frames, f64::from(step) / 60.0, 16.0, drive.aside);
        }
        fs::write(folder.join("pictures.csv"), frames).unwrap();
        for second in [2, 4, 6] {
            let mut picture = Picture {
                width: 64,
                height: 32,
                texels: vec![100; 64 * 32 * 3],
            };
            if drive.odd_picture == Some(second) {
                // two of the eight squares
                for row in picture.texels.chunks_mut(64 * 3).take(16) {
                    row[..32 * 3].fill(200);
                }
            }
            fs::write(
                folder.join("pictures").join(format!("{second:04}000.bmp")),
                bmp::write(&picture).unwrap(),
            )
            .unwrap();
        }
        folder
    }
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "a test's whole counts, far below any limit"
)]
fn line(frames: &mut String, at: f64, ms: f64, aside: f64) {
    let counter = START + (at * RATE) as i64;
    writeln!(
        frames,
        "{counter},{ms},{at},60,{},0,{aside},1,0,0",
        at * 25.0
    )
    .unwrap();
}

fn compared(old: &Path, again: Option<&Path>, new: &Path) -> Result<String, ReplayError> {
    let mut out = Vec::new();
    let beside = new.join("compared");
    run(old, again, new, &beside, &mut out)?;
    Ok(String::from_utf8(out).unwrap())
}

/// The numbers of the line that starts with `name`.
fn numbers(text: &str, name: &str) -> Vec<String> {
    let line = text
        .lines()
        .find_map(|line| line.strip_prefix(name))
        .unwrap_or_else(|| panic!("no {name} in {text}"));
    line.split_whitespace().map(str::to_owned).collect()
}

#[test]
fn a_slow_place_and_a_changed_picture_planted_on_purpose_are_found() {
    let session = Session::new("planted").with_files(16_384, 1_700);
    let old = session.pass("replay-1", DRIVE);
    let again = session.pass("replay-2", DRIVE);
    let new = session.pass(
        "replay-3",
        Drive {
            slow_ms: 20.0,
            odd_picture: Some(4),
            ..DRIVE
        },
    );
    let text = compared(&old, Some(&again), &new).unwrap();
    assert!(
        text.contains("20 places of 2 s compared, 0 left out"),
        "{text}"
    );
    assert!(
        text.contains("slower at 1 place\n  0:20, 14.0 ms, now 20.0 ms\n"),
        "{text}"
    );
    assert!(text.contains("faster at 0 places\n"), "{text}");
    assert!(text.contains("3 pictures compared, 0 left out"), "{text}");
    assert!(
        text.contains("changed in 1 picture\n  0:04, 25.0 %, "),
        "{text}"
    );
    let beside = new.join("compared").join("0004000.bmp");
    assert!(text.contains(&beside.display().to_string()), "{text}");
    let picture = bmp::read(&fs::read(&beside).unwrap()).unwrap();
    assert_eq!((picture.width, picture.height), (192, 32));
    assert!(!new.join("compared").join("0002000.bmp").exists());
}

#[test]
fn a_pass_against_one_of_the_same_version_changes_nothing() {
    let session = Session::new("same").with_files(16_384, 1_700);
    let old = session.pass("replay-1", DRIVE);
    let new = session.pass("replay-2", DRIVE);
    let text = compared(&old, Some(&old), &new).unwrap();
    assert!(
        text.contains("slower at 0 places\nfaster at 0 places\n"),
        "{text}"
    );
    assert!(text.contains("changed in 0 pictures\n"), "{text}");
    assert_eq!(numbers(&text, "frames a second"), ["71.4", "71.4", "71.4"]);
    assert_eq!(numbers(&text, "1 percent low"), ["71.4", "71.4", "71.4"]);
    assert_eq!(
        numbers(&text, "frames under 80 a second, %"),
        ["100", "100", "100"]
    );
    assert_eq!(numbers(&text, "longest frame, ms"), ["14", "14", "14"]);
    assert_eq!(
        numbers(&text, "texture memory in use, MB"),
        ["1024", "1024", "1024"]
    );
    assert_eq!(
        numbers(&text, "texture memory there is, MB"),
        ["1024", "1024", "1024"]
    );
    // the pass ends at second 40, whose own row still counts, at two waits each
    assert_eq!(
        numbers(&text, "waits for texture memory"),
        ["82", "82", "82"]
    );
    assert_eq!(numbers(&text, "card clock, MHz"), ["1700", "1700", "1700"]);
    assert_eq!(numbers(&text, "card heat, C"), ["74", "74", "74"]);
    assert!(!text.contains("not held fairly"), "{text}");
}

#[test]
fn what_differs_by_itself_is_said_and_is_no_change() {
    let session = Session::new("allowance").with_files(16_384, 1_700);
    let odd = Drive {
        slow_ms: 20.0,
        odd_picture: Some(4),
        ..DRIVE
    };
    let old = session.pass("replay-1", DRIVE);
    let again = session.pass("replay-2", odd);
    let new = session.pass("replay-3", odd);
    let text = compared(&old, Some(&again), &new).unwrap();
    assert!(text.contains("slower at 0 places\n"), "{text}");
    assert!(text.contains("changed in 0 pictures\n"), "{text}");
}

#[test]
fn without_a_second_pass_of_the_old_version_it_says_what_is_missing() {
    let session = Session::new("alone").with_files(16_384, 1_700);
    let old = session.pass("replay-1", DRIVE);
    let new = session.pass(
        "replay-2",
        Drive {
            slow_ms: 20.0,
            ..DRIVE
        },
    );
    let text = compared(&old, None, &new).unwrap();
    assert!(
        text.contains(
            "no second pass of the old version, so nothing says how much differs by itself"
        ),
        "{text}"
    );
    assert!(text.contains("slower at 1 place\n"), "{text}");
    assert_eq!(numbers(&text, "frames a second").len(), 2);
}

#[test]
fn passes_seen_from_other_places_are_not_compared() {
    let session = Session::new("camera").with_files(16_384, 1_700);
    let old = session.pass("replay-1", DRIVE);
    let new = session.pass(
        "replay-2",
        Drive {
            slow_ms: 20.0,
            aside: 4.0,
            odd_picture: Some(4),
            ..DRIVE
        },
    );
    let text = compared(&old, None, &new).unwrap();
    assert!(
        text.contains("0 places of 2 s compared, 20 left out"),
        "{text}"
    );
    assert!(text.contains("0 pictures compared, 3 left out"), "{text}");
    assert!(text.contains("slower at 0 places\n"), "{text}");
    assert!(text.contains("changed in 0 pictures\n"), "{text}");
}

#[test]
fn a_picture_from_a_hand_s_breadth_beside_is_left_out_and_the_speed_is_not() {
    let session = Session::new("breadth").with_files(16_384, 1_700);
    let old = session.pass("replay-1", DRIVE);
    let new = session.pass(
        "replay-2",
        Drive {
            aside: 0.1,
            ..DRIVE
        },
    );
    let text = compared(&old, None, &new).unwrap();
    assert!(
        text.contains("20 places of 2 s compared, 0 left out"),
        "{text}"
    );
    assert!(text.contains("0 pictures compared, 3 left out"), "{text}");
}

#[test]
fn another_pool_and_other_clocks_are_said_beside_the_result() {
    let one = Session::new("pool-one").with_files(16_384, 1_700);
    let two = Session::new("pool-two").with_files(32_768, 1_500);
    let old = one.pass("replay-1", DRIVE);
    let new = two.pass("replay-1", DRIVE);
    let text = compared(&old, None, &new).unwrap();
    assert!(
        text.contains(
            "the passes are not held fairly, the game gave them 1024 and 2048 MB of texture memory"
        ),
        "{text}"
    );
    assert!(
        text.contains("the passes are not held fairly, the card ran at 1700 and 1500 MHz"),
        "{text}"
    );
}

#[test]
fn clocks_a_hundredth_apart_are_held_fairly() {
    let one = Session::new("clock-one").with_files(16_384, 1_700);
    let two = Session::new("clock-two").with_files(16_384, 1_690);
    let old = one.pass("replay-1", DRIVE);
    let new = two.pass("replay-1", DRIVE);
    let text = compared(&old, None, &new).unwrap();
    assert!(!text.contains("not held fairly"), "{text}");
}

#[test]
fn every_figure_stands_under_the_name_of_its_pass() {
    let session = Session::new("names").with_files(16_384, 1_700);
    let old = session.pass("replay-1", DRIVE);
    let new = session.pass("replay-2", DRIVE);
    for (again, names) in [
        (None, "old        new"),
        (Some(old.as_path()), "old  old again        new"),
    ] {
        let text = compared(&old, again, &new).unwrap();
        let first = text.lines().next().unwrap();
        assert_eq!(first.trim_start(), names);
        // the last name ends where the last figure does
        assert_eq!(first.len(), text.lines().nth(1).unwrap().len());
    }
}

#[test]
fn a_pass_counts_what_happened_from_its_first_frame_on() {
    let session = Session::new("later").with_files(16_384, 1_700);
    let old = session.pass("replay-1", DRIVE);
    // the same pass, begun ten seconds into the launch, its first frame of 14 ms among them
    let text = fs::read_to_string(old.join("frames.csv")).unwrap();
    let (header, frames) = text.split_once('\n').unwrap();
    let mut later = format!("{header}\n");
    for frame in frames.lines() {
        let (counter, rest) = frame.split_once(',').unwrap();
        let counter = counter.parse::<i64>().unwrap() + 100_000_000;
        writeln!(later, "{counter},{rest}").unwrap();
    }
    let new = session.pass("replay-2", DRIVE);
    fs::write(new.join("frames.csv"), later).unwrap();
    let text = compared(&old, None, &new).unwrap();
    // seconds 10 to 50, both among them, at two waits each
    assert_eq!(numbers(&text, "waits for texture memory"), ["82", "82"]);
}

#[test]
fn a_session_without_the_card_s_file_and_a_pass_without_pictures_still_compare() {
    let session = Session::new("bare");
    let old = session.pass("replay-1", DRIVE);
    let new = session.pass("replay-2", DRIVE);
    fs::remove_file(new.join("pictures.csv")).unwrap();
    let text = compared(&old, None, &new).unwrap();
    assert_eq!(numbers(&text, "card clock, MHz"), ["-", "-"]);
    assert_eq!(numbers(&text, "texture memory in use, MB"), ["-", "-"]);
    assert!(text.contains("0 pictures compared, 0 left out"), "{text}");
}

#[test]
fn more_than_ten_places_and_pictures_are_counted_and_the_ten_worst_named() {
    let session = Session::new("many").with_files(16_384, 1_700);
    let old = session.pass("replay-1", DRIVE);
    let new = session.pass(
        "replay-2",
        Drive {
            ms: 16.0,
            slow_ms: 30.0,
            ..DRIVE
        },
    );
    let text = compared(&old, None, &new).unwrap();
    let after = text.split("slower at 20 places\n").nth(1).unwrap();
    let named: Vec<&str> = after
        .lines()
        .take_while(|line| line.starts_with("  "))
        .collect();
    assert_eq!(named.len(), 10);
    assert_eq!(named[0], "  0:20, 14.0 ms, now 30.0 ms");
}

#[test]
fn a_file_of_the_pictures_that_cannot_be_read_is_an_error() {
    let session = Session::new("unreadable");
    let old = session.pass("replay-1", DRIVE);
    let file = old.join("pictures.csv");
    fs::remove_file(&file).unwrap();
    fs::create_dir(&file).unwrap();
    let error = compared(&old, None, &old).unwrap_err();
    assert!(matches!(error, ReplayError::Read { path, .. } if path == file));
}

#[test]
fn a_folder_that_is_no_pass_is_named() {
    let session = Session::new("none");
    let old = session.pass("replay-1", DRIVE);
    let missing = session.0.join("replay-9");
    let error = compared(&old, None, &missing).unwrap_err();
    assert!(matches!(error, ReplayError::Read { path, .. } if path == missing.join("frames.csv")));
    fs::write(
        old.join("frames.csv"),
        "counter,frame_ms,replay_s,angle,x,y,z,ahead_x,ahead_y,ahead_z\n",
    )
    .unwrap();
    let error = compared(&old, None, &old).unwrap_err();
    assert!(matches!(error, ReplayError::Empty(path) if path == old));
}
