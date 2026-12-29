//! Every frame of the game's own thread with the steps it spent its time in,
//! from `acevo_steps.csv`, and the moment of the physics each frame shows,
//! from `acevo_clocks.csv`. A step goes by its place in the exe, and the names
//! here are those of 0.10.2.

use super::{Clock, SessionError, column, number, parse, required};

pub(super) const STEPS: &str = "acevo_steps.csv";
pub(super) const CLOCKS: &str = "acevo_clocks.csv";
pub(super) const GROUND: &str = "acevo_ground_steps.csv";

/// The steps in which the thread waits for the graphics card, the whole start
/// of a frame in a recording from before 2026-12-28, and since then Reflex
/// holding it back, the screen's queue and the card itself.
const WAITS: [u32; 4] = [0x79_E02D, 0x1F1_C0FD, 0x1F1_C144, 0x1F1_C285];

/// The steps somebody has read, with what they do.
const NAMES: [(u32, &str); 13] = [
    (0x79_E02D, "waiting for the graphics card"),
    (0x1F1_C0FD, "held back by Reflex until the card is ready"),
    (0x1F1_C144, "waiting for the screen"),
    (0x1F1_C285, "waiting for the graphics card"),
    (0x79_E4E1, "taking the cars from the physics"),
    (0x8F_D7F9, "waiting for a page of the menu"),
    (0x8F_D814, "handing the picture over"),
    (0x9D_7839, "waiting for the ground"),
    (0x9E_5E6C, "waiting for the world"),
    (0x1FB_7CE5, "waiting for the look at what shows"),
    (0x1FB_99DF, "waiting for the look at what shows"),
    (0x1FB_A5F1, "waiting for the look at what shows"),
    (0x1FC_18C4, "waiting for the passes"),
];

/// One frame of the game's own thread.
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    /// The performance counter as it started.
    pub counter: i64,
    /// The same as seconds since midnight.
    pub at: f64,
    pub ms: f64,
    /// Each step's place in the exe and its milliseconds.
    pub steps: Vec<(u32, f64)>,
}

impl Frame {
    /// How long it waited for the graphics card.
    pub fn waits(&self) -> f64 {
        let waits = self.steps.iter().filter(|(place, _)| is_wait(*place));
        waits.map(|(_, ms)| ms).sum()
    }
}

/// Whether the thread waits for the graphics card in this step.
pub fn is_wait(place: u32) -> bool {
    WAITS.contains(&place)
}

/// What a step does, or what part of a frame it is in where nobody has read
/// it, with its place in the exe.
pub fn step_name(place: u32) -> String {
    let mut names = NAMES.iter();
    if let Some((_, name)) = names.find(|(named, _)| *named == place) {
        return (*name).to_owned();
    }
    let part = match place {
        0x71_2000..0x71_4000 => "the player's part",
        0x79_D000..0x7A_0000 => "the frame loop",
        0x9D_7000..0x9E_0000 | 0xBE_0000..0xBE_1000 => "between the world and the drawing",
        0x1F1_C000..0x1F1_D000 => "the start of a frame",
        0x9C_E000..0x9D_6000 | 0x9E_4000..0x9E_7000 => "the world",
        0x8F_D000..0x8F_E000 | 0x1FB_0000..0x1FD_0000 => "the drawing",
        _ => "a step",
    };
    format!("{part} at {place:X}")
}

/// Reads the frames of `acevo_steps.csv`, or the ground's work out of
/// `acevo_ground_steps.csv`, which is laid out alike.
pub(super) fn read(
    file: &'static str,
    text: &str,
    clock: &Clock,
) -> Result<Vec<Frame>, SessionError> {
    let csv = parse(file, text)?;
    let counter = column(&csv, file, "counter")?;
    let took = column(&csv, file, "frame_us")?;
    let steps = column(&csv, file, "steps")?;
    let mut frames = Vec::new();
    for row in csv.rows() {
        let counter = required(file, &row, counter)?;
        let micros: f64 = required(file, &row, took)?;
        let mut spent = Vec::new();
        for step in row.at(steps).unwrap_or_default().split_whitespace() {
            let refused = || SessionError::Number {
                file,
                line: row.line(),
                value: step.to_owned(),
            };
            let (place, micros) = step.split_once(':').ok_or_else(refused)?;
            let place = u32::from_str_radix(place, 16).ok().ok_or_else(refused)?;
            let micros: f64 = number(file, &row, micros)?;
            spent.push((place, micros / 1000.0));
        }
        frames.push(Frame {
            counter,
            at: clock.seconds(counter),
            ms: micros / 1000.0,
            steps: spent,
        });
    }
    Ok(frames)
}

/// What one frame shows of the physics.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
    /// Seconds since midnight.
    pub at: f64,
    /// The moment the frame stands for, by the game's clock, in
    /// milliseconds.
    pub now_ms: f64,
    /// When the step of the physics ended whose cars it shows, by the same.
    pub step_end_ms: f64,
}

pub(super) fn read_shown(text: &str, clock: &Clock) -> Result<Vec<Shown>, SessionError> {
    let csv = parse(CLOCKS, text)?;
    let counter = column(&csv, CLOCKS, "frame_counter")?;
    let now = column(&csv, CLOCKS, "frame_ms")?;
    let end = column(&csv, CLOCKS, "step_end_ms")?;
    csv.rows()
        .map(|row| {
            Ok(Shown {
                at: clock.seconds(required(CLOCKS, &row, counter)?),
                now_ms: required(CLOCKS, &row, now)?,
                step_end_ms: required(CLOCKS, &row, end)?,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::tests::clock;

    #[test]
    fn a_frame_has_its_time_its_length_and_its_steps() {
        let text = "counter,frame_us,all,steps\n\
                    105000000,12500,1,0:500 1F1C0FD:2000 1F1C285:250 9D7839:4000\n\
                    105125000,9000,0,\n";
        let frames = read(STEPS, text, &clock()).unwrap();
        assert_eq!(frames.len(), 2);
        assert!((frames[0].at - 36_001.5).abs() < 1e-9);
        assert!((frames[0].ms - 12.5).abs() < 1e-9);
        assert!((frames[0].waits() - 2.25).abs() < 1e-9);
        assert_eq!(frames[0].steps[3], (0x9D_7839, 4.0));
        assert_eq!(frames[1].steps, []);
        assert!(frames[1].waits().abs() < 1e-9);
    }

    #[test]
    fn a_step_that_does_not_read_names_its_line() {
        for step in ["zz:5", "12", "12:x"] {
            let text = format!("counter,frame_us,all,steps\n1,2,1,0:1\n1,2,1,{step}\n");
            let error = read(STEPS, &text, &clock()).unwrap_err().to_string();
            assert!(error.starts_with("acevo_steps.csv line 3: "), "{error}");
        }
    }

    #[test]
    fn a_step_goes_by_what_it_does_or_the_part_it_is_in() {
        for (place, name) in [
            (0x9D_7839, "waiting for the ground"),
            (0x71_2D89, "the player's part at 712D89"),
            (0x9E_434C, "the world at 9E434C"),
            (0x9D_4042, "the world at 9D4042"),
            (0x1FB_BABC, "the drawing at 1FBBABC"),
            (0x9D_8F00, "between the world and the drawing at 9D8F00"),
            (0x79_E06A, "the frame loop at 79E06A"),
            (0x1F1_C291, "the start of a frame at 1F1C291"),
            (0x7E_7380, "a step at 7E7380"),
        ] {
            assert_eq!(step_name(place), name);
        }
        assert!(is_wait(0x1F1_C285) && !is_wait(0x1FC_18C4));
    }

    #[test]
    fn a_frame_shows_a_step_of_the_physics() {
        let text = "frame_counter,frame_ms,took_s,taken_counter,step_end_ms\n\
                    105000000,2005.5,0.0125,105000100,2001.0\n";
        let shown = read_shown(text, &clock()).unwrap();
        let expected = Shown {
            at: 36_001.5,
            now_ms: 2005.5,
            step_end_ms: 2001.0,
        };
        assert_eq!(shown, [expected]);
    }
}
