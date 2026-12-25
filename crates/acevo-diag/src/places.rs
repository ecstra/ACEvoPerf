//! Follows where things are drawn from frame to frame and picks the ones
//! that jump, for `acevo_places.csv` and `acevo_frames.csv` (BUG-028).
//!
//! A thing has no number of its own, and cars of one model share a mesh. The
//! place the game gives for the last frame leads back to it instead.

use std::collections::{HashMap, HashSet};

use acevo_hook::drawn_things::{Instances, Thing, Upload};

pub const FRAMES: (&str, &str) = (
    "acevo_frames.csv",
    "frame,counter,things,moving,strange,jerked,upload_at_the_end,upload_at_the_next\n",
);
pub const PLACES: (&str, &str) = (
    "acevo_places.csv",
    "frame,counter,why,mesh,detail,wide,high,long,x,y,z,last_x,last_y,last_z,before_x,before_y,before_z\n",
);
pub const INSTANCES: (&str, &str) = ("acevo_instances.csv", "frame,counter,at,count,x,y,z\n");

/// How near a thing's last place has to be to one of the last frame to be
/// the same, in metres.
const SAME: f32 = 0.02;

/// The side of the cells places are looked up by, at least `SAME`.
const CELL: f32 = 0.05;

/// How much farther than in the frame before a thing may move, up or down
/// and to the side, in metres. A stop of 25 ms at 40 m/s gives 1 m.
const UP: f32 = 0.1;
const ASIDE: f32 = 1.0;

/// The odd things of a frame that get a line.
const LINES: usize = 64;

/// What is odd about a thing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// Nothing stood where the game says it was in the last frame.
    Strange,
    /// It moved another way than in the frame before.
    Jerked,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Odd {
    pub why: Why,
    pub thing: Thing,
    /// How far it moved in the frame before, none where that is not known.
    pub before: Option<[f32; 3]>,
}

/// One frame and what was odd in it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Frame {
    pub things: usize,
    pub moving: usize,
    pub strange: usize,
    pub jerked: usize,
    /// The first of the odd ones.
    pub odd: Vec<Odd>,
}

/// Where something stood in a frame, and how far it had moved.
#[derive(Clone, Copy, Debug)]
struct Stood {
    place: [f32; 3],
    /// None in the first frame it was seen in.
    step: Option<[f32; 3]>,
}

type Cell = [u32; 3];

/// The places of one frame.
#[derive(Debug, Default)]
struct Stands(HashMap<Cell, Vec<Stood>>);

impl Stands {
    fn add(&mut self, stood: Stood) {
        self.0.entry(cell(stood.place)).or_default().push(stood);
    }

    /// Who stood here, the nearest where there are more.
    fn at(&self, place: [f32; 3]) -> Option<Stood> {
        // most stand right where they are looked for, in their own cell
        self.nearest(cell(place), place).or_else(|| {
            // what is near enough lies in the cell of one of these corners,
            // since a cell is wider than the way from one to the next
            let [x, y, z] = place.map(|value| [value - SAME, value + SAME]);
            x.into_iter()
                .flat_map(|x| y.map(|y| z.map(|z| [x, y, z])))
                .flatten()
                .filter_map(|corner| self.nearest(cell(corner), place))
                .min_by(|one, other| apart(one.place, place).total_cmp(&apart(other.place, place)))
        })
    }

    /// The nearest of one cell, where it is near enough to be the same.
    fn nearest(&self, cell: Cell, place: [f32; 3]) -> Option<Stood> {
        self.0
            .get(&cell)?
            .iter()
            .filter(|stood| apart(stood.place, place) < SAME)
            .min_by(|one, other| apart(one.place, place).total_cmp(&apart(other.place, place)))
            .copied()
    }
}

fn apart(one: [f32; 3], other: [f32; 3]) -> f32 {
    let [x, y, z] = way(other, one);
    (x * x + y * y + z * z).sqrt()
}

/// The way from one place to another.
fn way(from: [f32; 3], to: [f32; 3]) -> [f32; 3] {
    [to[0] - from[0], to[1] - from[1], to[2] - from[2]]
}

/// Whether a thing that moved like this moved another way before.
fn is_jerk(step: [f32; 3], before: [f32; 3]) -> bool {
    let [x, up, z] = way(before, step);
    up.abs() > UP || x.hypot(z) > ASIDE
}

fn cell(place: [f32; 3]) -> Cell {
    bits(place.map(|value| (value / CELL).floor()))
}

fn bits(values: [f32; 3]) -> [u32; 3] {
    // a zero with a sign has other bits, which adding none takes away
    values.map(|value| (value + 0.0).to_bits())
}

/// The frames as they go by.
#[derive(Debug, Default)]
pub struct Places {
    last: Stands,
    now: Stands,
    /// The things already counted, since the mirror and the shadows draw
    /// them again.
    seen: HashSet<(usize, [u32; 3])>,
    frame: Frame,
}

impl Places {
    /// The things of one of the frame's lists.
    pub fn list(&mut self, things: &[Thing]) {
        for &thing in things {
            if self.seen.insert((thing.mesh, bits(thing.place))) {
                self.follow(thing);
            }
        }
    }

    fn follow(&mut self, thing: Thing) {
        let stood = self.last.at(thing.last);
        let step = way(thing.last, thing.place);
        let moves = bits(thing.last) != bits(thing.place);
        self.now.add(Stood {
            place: thing.place,
            step: stood.map(|_| step),
        });
        self.frame.things += 1;
        self.frame.moving += usize::from(moves);
        let before = stood.and_then(|stood| stood.step);
        let why = if stood.is_none() && moves && !self.last.0.is_empty() {
            self.frame.strange += 1;
            Why::Strange
        } else if before.is_some_and(|before| is_jerk(step, before)) {
            self.frame.jerked += 1;
            Why::Jerked
        } else {
            return;
        };
        if self.frame.odd.len() < LINES {
            self.frame.odd.push(Odd { why, thing, before });
        }
    }

    /// The frame is over.
    pub fn end(&mut self) -> Frame {
        self.last = std::mem::take(&mut self.now);
        self.seen.clear();
        std::mem::take(&mut self.frame)
    }
}

/// What the session had, for the summary.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Totals {
    pub frames: u64,
    pub strange: u64,
    pub jerked: u64,
    /// The frames after whose end more of the buffer was taken, and the most
    /// that was, in bytes.
    pub late: u64,
    pub most_late: u64,
    /// The frames whose upload did not read, and the lists that did not.
    pub no_upload: u64,
    pub no_list: u64,
}

impl Totals {
    pub fn add(&mut self, frame: &Frame, upload: Option<Upload>) {
        let count = |count: usize| u64::try_from(count).unwrap_or(u64::MAX);
        self.frames = self.frames.saturating_add(1);
        self.strange = self.strange.saturating_add(count(frame.strange));
        self.jerked = self.jerked.saturating_add(count(frame.jerked));
        match upload {
            Some(upload) => {
                let late = upload.at_the_next.saturating_sub(upload.at_the_end);
                self.late = self.late.saturating_add(u64::from(late > 0));
                self.most_late = self.most_late.max(late);
            }
            None => self.no_upload = self.no_upload.saturating_add(1),
        }
    }

    pub fn summary(&self) -> String {
        let Totals {
            frames,
            strange,
            jerked,
            late,
            most_late,
            no_upload,
            no_list,
        } = self;
        format!(
            "{frames} frames followed, {jerked} times a thing jerked and {strange} times its last place was none of the last frame's, after {late} frames more was written for the card, {most_late} bytes at most, {no_upload} uploads and {no_list} lists did not read"
        )
    }
}

pub fn frame_row(number: u64, counter: i64, frame: &Frame, upload: Option<Upload>) -> String {
    let Frame {
        things,
        moving,
        strange,
        jerked,
        ..
    } = frame;
    let upload = upload.map_or(",".to_owned(), |upload| {
        format!("{},{}", upload.at_the_end, upload.at_the_next)
    });
    format!("{number},{counter},{things},{moving},{strange},{jerked},{upload}\n")
}

/// Three columns, empty where there is nothing to say.
fn columns(values: Option<[f32; 3]>) -> String {
    values.map_or(",,".to_owned(), |[x, y, z]| format!("{x:.3},{y:.3},{z:.3}"))
}

/// A row for an odd thing, whose mesh's box has this `size`.
pub fn place_row(number: u64, counter: i64, odd: &Odd, size: Option<[f32; 3]>) -> String {
    let Odd { why, thing, before } = odd;
    let why = match why {
        Why::Strange => "strange",
        Why::Jerked => "jerked",
    };
    format!(
        "{number},{counter},{why},{:x},{},{},{},{},{}\n",
        thing.mesh,
        thing.detail,
        columns(size),
        columns(Some(thing.place)),
        columns(Some(thing.last)),
        columns(*before),
    )
}

pub fn instances_row(number: u64, counter: i64, instances: &Instances) -> String {
    let Instances { at, count, first } = instances;
    format!(
        "{number},{counter},{at},{count},{}\n",
        columns(Some(*first))
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const CAR: usize = 0xCA0;
    const TREE: usize = 0x7EE;

    fn thing(mesh: usize, place: [f32; 3], last: [f32; 3]) -> Thing {
        Thing {
            mesh,
            detail: 1,
            place,
            last,
        }
    }

    /// Plays one thing through these places, each frame's last place being
    /// the one before, and answers what each frame found.
    fn drive(places: &[[f32; 3]]) -> Vec<Frame> {
        let mut watch = Places::default();
        let mut last = places[0];
        places
            .iter()
            .map(|&place| {
                watch.list(&[thing(CAR, place, last)]);
                last = place;
                watch.end()
            })
            .collect()
    }

    fn jerked(frames: &[Frame]) -> Vec<usize> {
        frames.iter().map(|frame| frame.jerked).collect()
    }

    #[test]
    fn a_car_that_drives_on_is_never_odd() {
        // 30 m/s at 60 frames a second, up a hill, past the middle of the world
        let places: Vec<[f32; 3]> = (0_u8..20)
            .map(|frame| {
                let frame = f32::from(frame);
                [-5.0 + frame * 0.5, 571.0 + frame * 0.05, 4_791.0]
            })
            .collect();
        for (number, frame) in drive(&places).into_iter().enumerate() {
            assert_eq!(frame.things, 1);
            assert_eq!(frame.moving, usize::from(number > 0));
            assert_eq!((frame.strange, frame.jerked), (0, 0), "frame {number}");
            assert_eq!(frame.odd, []);
        }
    }

    #[test]
    fn a_car_that_leaves_for_a_frame_and_comes_back_is_jerked() {
        let on = |frame: f32| [frame * 0.5, 0.0, 0.0];
        let up = |frame: f32| [frame * 0.5, 0.4, 0.0];
        let frames = drive(&[
            on(0.0),
            on(1.0),
            on(2.0),
            up(3.0),
            on(4.0),
            on(5.0),
            on(6.0),
        ]);
        // away, back, and the step after coming back differs from the way back
        assert_eq!(jerked(&frames), [0, 0, 0, 1, 1, 1, 0]);
        let odd = frames[3].odd[0];
        assert_eq!(odd.why, Why::Jerked);
        assert_eq!(odd.thing.place, up(3.0));
        assert_eq!(odd.before, Some([0.5, 0.0, 0.0]));
    }

    #[test]
    fn how_far_is_odd_differs_for_up_and_aside() {
        let second = |step: [f32; 3]| {
            let from = [10.0, 20.0, 30.0];
            let to = [10.0 + step[0], 20.0 + step[1], 30.0 + step[2]];
            jerked(&drive(&[from, from, to]))[2]
        };
        for (step, odd) in [
            ([0.0, 0.09, 0.0], 0),
            ([0.0, 0.11, 0.0], 1),
            ([0.0, -0.11, 0.0], 1),
            ([0.9, 0.0, 0.0], 0),
            ([1.1, 0.0, 0.0], 1),
            ([0.0, 0.0, -1.1], 1),
            // 0.8 each way is more than 1 m aslant
            ([0.8, 0.0, 0.8], 1),
            ([0.6, 0.0, 0.6], 0),
        ] {
            assert_eq!(second(step), odd, "{step:?}");
        }
    }

    #[test]
    fn right_at_the_limits_nothing_is_odd_and_nothing_the_same() {
        for step in [[0.0, UP, 0.0], [0.0, -UP, 0.0], [ASIDE, 0.0, 0.0]] {
            assert!(!is_jerk(step, [0.0; 3]), "{step:?}");
        }
        let mut stands = Stands::default();
        stands.add(Stood {
            place: [0.0; 3],
            step: None,
        });
        assert!(stands.at([SAME * 0.99, 0.0, 0.0]).is_some());
        assert!(stands.at([SAME, 0.0, 0.0]).is_none());
    }

    #[test]
    fn places_are_kept_by_cells_and_a_zero_has_no_sign() {
        let within = |x: f32| cell([CELL * x, 0.0, CELL * -0.5]);
        assert_eq!(within(1.2), within(1.8));
        assert_ne!(within(1.2), within(2.2));
        assert_eq!(within(1.2), bits([1.0, 0.0, -1.0]));
        assert_eq!(bits([-0.0; 3]), bits([0.0; 3]));
    }

    #[test]
    fn a_last_place_where_nothing_stood_is_strange() {
        let mut watch = Places::default();
        let tree = thing(TREE, [50.0, 0.0, 0.0], [50.0, 0.0, 0.0]);
        watch.list(&[thing(CAR, [1.0, 0.0, 0.0], [1.0, 0.0, 0.0]), tree]);
        assert_eq!(watch.end().strange, 0);

        // the game says the car was where nothing was
        let lost = thing(CAR, [1.5, 0.0, 0.0], [1.0, 3.0, 0.0]);
        watch.list(&[lost, tree]);
        let frame = watch.end();
        assert_eq!((frame.strange, frame.jerked), (1, 0));
        assert_eq!(
            frame.odd,
            [Odd {
                why: Why::Strange,
                thing: lost,
                before: None
            }]
        );
        // a hair off counts as the same, on either side of a cell's edge
        for off in [0.015, -0.015] {
            watch.list(&[thing(CAR, [1.5 + off, 0.0, 0.0], [1.5 + off, 0.0, 0.0])]);
            watch.end();
            watch.list(&[thing(CAR, [1.6, 0.0, 0.0], [1.5, 0.0, 0.0])]);
            assert_eq!(watch.end().strange, 0, "off by {off}");
            watch.list(&[thing(CAR, [1.5, 0.0, 0.0], [1.6, 0.0, 0.0])]);
            watch.end();
        }
    }

    #[test]
    fn a_last_place_a_hair_off_in_any_direction_is_the_same() {
        // the corner of eight cells, so each way leads into another
        let corner = [1.0, 2.0, 3.0];
        for x in [-1.0, 0.0, 1.0] {
            for y in [-1.0, 0.0, 1.0] {
                for z in [-1.0, 0.0, 1.0] {
                    let off = |by: f32| [1.0 + x * by, 2.0 + y * by, 3.0 + z * by];
                    let strange = |last: [f32; 3]| {
                        let mut watch = Places::default();
                        watch.list(&[thing(CAR, corner, corner)]);
                        watch.end();
                        watch.list(&[thing(CAR, [9.0; 3], last)]);
                        watch.end().strange
                    };
                    assert_eq!(strange(off(0.01)), 0, "{x} {y} {z}");
                    if x.hypot(y).hypot(z) > 0.0 {
                        assert_eq!(strange(off(0.03)), 1, "{x} {y} {z}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_nearest_of_two_that_stood_there_is_the_one() {
        let mut watch = Places::default();
        // a lift that rises by 0.3 m a frame, past one that stands
        let lift = |frame: f32| [1.0, frame * 0.3, 0.0];
        let stands = thing(TREE, [1.012, 0.3, 0.0], [1.012, 0.3, 0.0]);
        watch.list(&[stands, thing(CAR, lift(0.0), lift(0.0))]);
        watch.end();
        watch.list(&[stands, thing(CAR, lift(1.0), lift(0.0))]);
        watch.end();
        // the standing one was 12 mm away and the lift right there
        watch.list(&[thing(CAR, lift(2.0), lift(1.0))]);
        let frame = watch.end();
        assert_eq!(frame.jerked, 0);
        // and as it stops at once, that is odd
        watch.list(&[thing(CAR, lift(2.0), lift(2.0))]);
        assert_eq!(watch.end().jerked, 1);
    }

    #[test]
    fn one_that_comes_into_view_and_stands_is_not_odd() {
        let mut watch = Places::default();
        watch.list(&[]);
        watch.end();
        watch.list(&[thing(TREE, [9.0, 0.0, 0.0], [9.0, 0.0, 0.0])]);
        let frame = watch.end();
        assert_eq!((frame.things, frame.moving), (1, 0));
        assert_eq!((frame.strange, frame.jerked), (0, 0));
        // and as it sets off, its first step is held against standing
        watch.list(&[thing(TREE, [9.1, 0.0, 0.0], [9.0, 0.0, 0.0])]);
        assert_eq!(watch.end().jerked, 0);
    }

    #[test]
    fn a_thing_in_two_lists_of_a_frame_counts_once() {
        let mut watch = Places::default();
        let car = thing(CAR, [0.5, 0.0, 0.0], [7.0, 0.0, 0.0]);
        let part = Thing { mesh: 0xCA1, ..car };
        watch.list(&[car, part]);
        watch.list(&[car]);
        let frame = watch.end();
        // before the first frame nothing stood anywhere, which is not odd
        assert_eq!((frame.things, frame.strange), (2, 0));
        let next = thing(CAR, [0.6, 0.0, 0.0], [7.0, 0.0, 0.0]);
        watch.list(&[next]);
        watch.list(&[next]);
        assert_eq!(watch.end().strange, 1);
    }

    #[test]
    fn only_the_first_odd_things_of_a_frame_are_kept() {
        let mut watch = Places::default();
        watch.list(&[thing(TREE, [0.0; 3], [0.0; 3])]);
        watch.end();
        let lost: Vec<Thing> = (0_u8..100)
            .map(|number| {
                let x = f32::from(number);
                thing(CAR, [x, 0.0, 0.0], [x, 9.0, 0.0])
            })
            .collect();
        watch.list(&lost);
        let frame = watch.end();
        assert_eq!((frame.strange, frame.odd.len()), (100, LINES));
    }

    #[test]
    fn the_totals_add_up_the_frames() {
        let upload = |at_the_end, at_the_next| {
            Some(Upload {
                at_the_end,
                at_the_next,
            })
        };
        let mut totals = Totals::default();
        let odd = Frame {
            strange: 2,
            jerked: 1,
            ..Frame::default()
        };
        totals.add(&odd, upload(100, 100));
        totals.add(&odd, upload(100, 612));
        totals.add(&Frame::default(), upload(100, 356));
        // emptied in between, which no late write does
        totals.add(&Frame::default(), upload(100, 0));
        totals.add(&Frame::default(), None);
        totals.no_list = 3;
        assert_eq!(
            totals,
            Totals {
                frames: 5,
                strange: 4,
                jerked: 2,
                late: 2,
                most_late: 512,
                no_upload: 1,
                no_list: 3,
            }
        );
        assert_eq!(
            totals.summary(),
            "5 frames followed, 2 times a thing jerked and 4 times its last place was none of the last frame's, after 2 frames more was written for the card, 512 bytes at most, 1 uploads and 3 lists did not read"
        );
    }

    #[test]
    fn only_a_frame_with_more_written_after_it_is_late() {
        for (at_the_next, late) in [(100, 0), (101, 1), (99, 0)] {
            let mut totals = Totals::default();
            let upload = Upload {
                at_the_end: 100,
                at_the_next,
            };
            totals.add(&Frame::default(), Some(upload));
            assert_eq!((totals.late, totals.most_late), (late, late));
        }
    }

    #[test]
    fn each_row_has_a_value_for_every_column_in_its_order() {
        let columns = |row: &str, header: &str| {
            assert!(row.ends_with('\n'));
            assert_eq!(row.split(',').count(), header.split(',').count());
        };
        let frame = Frame {
            things: 812,
            moving: 95,
            strange: 3,
            jerked: 2,
            odd: Vec::new(),
        };
        let upload = Upload {
            at_the_end: 4_096,
            at_the_next: 4_352,
        };
        let row = frame_row(17, 99, &frame, Some(upload));
        assert_eq!(row, "17,99,812,95,3,2,4096,4352\n");
        columns(&row, FRAMES.1);
        let row = frame_row(17, 99, &frame, None);
        assert_eq!(row, "17,99,812,95,3,2,,\n");
        columns(&row, FRAMES.1);

        let odd = Odd {
            why: Why::Jerked,
            thing: thing(0xCA0, [1.0, 2.5, 3.0], [1.0, 2.0, 3.25]),
            before: Some([0.0, 0.125, -0.5]),
        };
        let row = place_row(17, 99, &odd, Some([2.0, 1.5, 4.5]));
        assert_eq!(
            row,
            "17,99,jerked,ca0,1,2.000,1.500,4.500,1.000,2.500,3.000,1.000,2.000,3.250,0.000,0.125,-0.500\n"
        );
        columns(&row, PLACES.1);
        let odd = Odd {
            why: Why::Strange,
            before: None,
            ..odd
        };
        let row = place_row(17, 99, &odd, None);
        assert_eq!(
            row,
            "17,99,strange,ca0,1,,,,1.000,2.500,3.000,1.000,2.000,3.250,,,\n"
        );
        columns(&row, PLACES.1);

        let instances = Instances {
            at: 65_536,
            count: 40,
            first: [7.0, 8.0, 9.5],
        };
        let row = instances_row(17, 99, &instances);
        assert_eq!(row, "17,99,65536,40,7.000,8.000,9.500\n");
        columns(&row, INSTANCES.1);
    }
}
