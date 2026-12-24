//! One pass of a replay as the testbench wrote it, where the replay stood
//! and where the camera was for each frame.

use std::str::FromStr;

use crate::csv::{Csv, CsvError, Row};

/// The farthest two frames may lie apart for a view between them, in seconds.
const APART: f64 = 1.0;

/// Where the camera is, the way it looks and how wide.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub place: [f64; 3],
    pub ahead: [f64; 3],
    /// The field of view as the game holds it, in degrees.
    pub angle: f64,
}

/// One frame of a pass.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    /// The performance counter as the frame after it began.
    pub counter: i64,
    /// How long the frame took, none for the first.
    pub ms: Option<f64>,
    /// The second of the replay it shows.
    pub at: f64,
    pub view: Option<View>,
}

/// Why a pass does not read.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum PassError {
    #[error(transparent)]
    Csv(#[from] CsvError),
    #[error("there is no {0} column")]
    Column(&'static str),
    #[error("line {line}: {value:?} is not a number")]
    Number { line: usize, value: String },
}

/// Reads a pass's frames.
pub fn read(text: &str) -> Result<Vec<Frame>, PassError> {
    let csv = Csv::parse(text)?;
    let column = |name| csv.column(name).ok_or(PassError::Column(name));
    let counter = column("counter")?;
    let ms = column("frame_ms")?;
    let at = column("replay_s")?;
    let angle = column("angle")?;
    let place = [column("x")?, column("y")?, column("z")?];
    let ahead = [column("ahead_x")?, column("ahead_y")?, column("ahead_z")?];
    csv.rows()
        .map(|row| {
            let view = match maybe(&row, angle)? {
                Some(angle) => Some(View {
                    place: three(&row, place)?,
                    ahead: three(&row, ahead)?,
                    angle,
                }),
                None => None,
            };
            Ok(Frame {
                counter: number(&row, counter)?,
                ms: maybe(&row, ms)?,
                at: number(&row, at)?,
                view,
            })
        })
        .collect()
}

fn number<T: FromStr>(row: &Row<'_>, column: usize) -> Result<T, PassError> {
    let value = row.at(column).unwrap_or_default();
    value.parse().ok().ok_or_else(|| PassError::Number {
        line: row.line(),
        value: value.to_owned(),
    })
}

/// A number the testbench leaves out where it had none.
fn maybe(row: &Row<'_>, column: usize) -> Result<Option<f64>, PassError> {
    match row.at(column) {
        None | Some("") => Ok(None),
        Some(_) => number(row, column).map(Some),
    }
}

fn three(row: &Row<'_>, columns: [usize; 3]) -> Result<[f64; 3], PassError> {
    let [x, y, z] = columns;
    Ok([number(row, x)?, number(row, y)?, number(row, z)?])
}

impl View {
    /// Whether this is the same view but for `metres` of the way and
    /// `degrees` of the turn or the width.
    pub fn is_near(&self, other: &View, metres: f64, degrees: f64) -> bool {
        let apart = length(between(self.place, other.place, |one, other| one - other));
        // the angle between two arrows of length 1 from how far their tips lie apart
        let tips = length(between(self.ahead, other.ahead, |one, other| one - other));
        let turned = 2.0 * (tips / 2.0).min(1.0).asin().to_degrees();
        apart <= metres && turned <= degrees && (self.angle - other.angle).abs() <= degrees
    }
}

fn between(one: [f64; 3], other: [f64; 3], mix: impl Fn(f64, f64) -> f64) -> [f64; 3] {
    let mut mixed = one;
    for (one, other) in mixed.iter_mut().zip(other) {
        *one = mix(*one, other);
    }
    mixed
}

fn length(arrow: [f64; 3]) -> f64 {
    arrow.iter().map(|part| part * part).sum::<f64>().sqrt()
}

/// The view at a second of the replay, between the two frames around it.
pub fn view_at(frames: &[Frame], at: f64) -> Option<View> {
    let next = frames.partition_point(|frame| frame.at < at);
    let after = frames.get(next)?;
    if after.at <= at {
        return after.view;
    }
    let before = frames.get(next.checked_sub(1)?)?;
    let apart = after.at - before.at;
    if apart > APART {
        return None;
    }
    let share = (at - before.at) / apart;
    let mix = |one: f64, other: f64| one + (other - one) * share;
    let (one, other) = (before.view?, after.view?);
    Some(View {
        place: between(one.place, other.place, mix),
        ahead: between(one.ahead, other.ahead, mix),
        angle: mix(one.angle, other.angle),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEADER: &str = "counter,frame_ms,replay_s,angle,x,y,z,ahead_x,ahead_y,ahead_z\n";

    fn view(x: f64) -> View {
        View {
            place: [x, 2.0, 3.0],
            ahead: [0.0, 0.0, 1.0],
            angle: 60.0,
        }
    }

    fn frame(at: f64, x: f64) -> Frame {
        Frame {
            counter: 0,
            ms: None,
            at,
            view: Some(view(x)),
        }
    }

    #[test]
    fn a_pass_reads_with_what_it_leaves_open() {
        let text = format!(
            "{HEADER}100,,0.0166,60,1,2,3,0,0,1\n200,14.25,0.0333,55.5,-1.5,2,3,0.6,0,0.8\n300,15,0.05,,,,,,,\n"
        );
        assert_eq!(
            read(&text),
            Ok(vec![
                Frame {
                    counter: 100,
                    ms: None,
                    at: 0.0166,
                    view: Some(view(1.0)),
                },
                Frame {
                    counter: 200,
                    ms: Some(14.25),
                    at: 0.0333,
                    view: Some(View {
                        place: [-1.5, 2.0, 3.0],
                        ahead: [0.6, 0.0, 0.8],
                        angle: 55.5,
                    }),
                },
                Frame {
                    counter: 300,
                    ms: Some(15.0),
                    at: 0.05,
                    view: None,
                },
            ])
        );
    }

    #[test]
    fn a_pass_that_does_not_read_says_where() {
        assert_eq!(
            read("counter,frame_ms\n1,2\n"),
            Err(PassError::Column("replay_s"))
        );
        assert_eq!(
            read(&format!(
                "{HEADER}100,,0.1,60,1,2,3,0,0,1\n200,x,0.2,60,1,2,3,0,0,1\n"
            )),
            Err(PassError::Number {
                line: 3,
                value: "x".to_owned()
            })
        );
        assert_eq!(
            read(&format!("{HEADER}100,,,60,1,2,3,0,0,1\n")),
            Err(PassError::Number {
                line: 2,
                value: String::new()
            })
        );
    }

    #[test]
    fn a_view_is_near_within_the_way_the_turn_and_the_width() {
        let here = view(1.0);
        assert!(here.is_near(&here, 0.0, 0.0));
        assert!(here.is_near(&view(1.4), 0.5, 1.0));
        assert!(!here.is_near(&view(1.6), 0.5, 1.0));
        // three metres along each way are more than three metres
        let mut far = here;
        far.place = [4.0, 5.0, 6.0];
        assert!(!here.is_near(&far, 5.0, 1.0));
        assert!(here.is_near(&far, 5.2, 1.0));
        // a turn by two degrees
        let turned = |degrees: f64| View {
            ahead: [degrees.to_radians().sin(), 0.0, degrees.to_radians().cos()],
            ..here
        };
        assert!(here.is_near(&turned(2.0), 0.1, 2.1));
        assert!(!here.is_near(&turned(2.0), 0.1, 1.9));
        assert!(!here.is_near(&turned(180.0), 0.1, 90.0));
        let wider = View {
            angle: 63.0,
            ..here
        };
        assert!(!here.is_near(&wider, 0.1, 2.0));
        assert!(here.is_near(&wider, 0.1, 3.5));
    }

    #[test]
    fn a_view_between_two_frames_lies_between_theirs() {
        let frames = [frame(1.0, 10.0), frame(1.5, 20.0), frame(1.6, 30.0)];
        assert_eq!(view_at(&frames, 1.0), Some(view(10.0)));
        assert_eq!(view_at(&frames, 1.25), Some(view(15.0)));
        assert_eq!(view_at(&frames, 1.5), Some(view(20.0)));
        assert_eq!(view_at(&frames, 1.6), Some(view(30.0)));
    }

    #[test]
    fn a_gap_of_a_second_still_has_a_view_and_a_longer_one_has_none() {
        assert_eq!(
            view_at(&[frame(1.0, 10.0), frame(2.0, 20.0)], 1.5),
            Some(view(15.0))
        );
        assert_eq!(view_at(&[frame(1.0, 10.0), frame(2.25, 20.0)], 1.5), None);
    }

    #[test]
    fn there_is_no_view_outside_the_frames_or_in_a_gap() {
        let mut blind = frame(5.5, 50.0);
        blind.view = None;
        let frames = [
            frame(1.0, 10.0),
            frame(1.5, 20.0),
            frame(5.0, 30.0),
            blind,
            frame(6.0, 60.0),
        ];
        for at in [0.9, 3.0, 5.2, 5.5, 5.8, 6.1] {
            assert_eq!(view_at(&frames, at), None, "at {at}");
        }
        assert_eq!(view_at(&[], 1.0), None);
    }
}
