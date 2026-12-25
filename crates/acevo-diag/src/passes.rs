//! Counts what each kind of pass draws with a number the card works out, so
//! the check of single triangles knows the main pass and what its draws look
//! like (BUILD-043). Each of the game's threads counts for itself and adds
//! its count to the session's as it starts the next stretch.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};

use acevo_hook::pass_draws::{self, Draw, Listener, Pass};

use crate::LOG;

/// A pass by its kind and the size of its picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Kind {
    number: u32,
    wide: i32,
    high: i32,
}

impl Kind {
    fn of(pass: &Pass) -> Kind {
        let [left, top, right, bottom] = pass.picture;
        Kind {
            number: pass.kind,
            wide: right.saturating_sub(left),
            high: bottom.saturating_sub(top),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Counts {
    stretches: u64,
    draws: u64,
    /// The draws that hold several commands, and the most one held.
    merged: u64,
    most: u32,
    /// The draws with no list of things.
    alone: u64,
    /// The draws by the bytes of a corner, and by the format of an index.
    corners: BTreeMap<u32, u64>,
    indices: BTreeMap<u32, u64>,
}

impl Counts {
    fn draw(&mut self, draw: &Draw) {
        self.draws += 1;
        self.merged += u64::from(draw.most > 1);
        self.most = self.most.max(draw.most);
        self.alone += u64::from(draw.things.at == 0);
        *self.corners.entry(draw.model.stride).or_default() += 1;
        *self.indices.entry(draw.indices.format).or_default() += 1;
    }

    fn add(&mut self, other: &Counts) {
        self.stretches += other.stretches;
        self.draws += other.draws;
        self.merged += other.merged;
        self.most = self.most.max(other.most);
        self.alone += other.alone;
        for (own, others) in [
            (&mut self.corners, &other.corners),
            (&mut self.indices, &other.indices),
        ] {
            for (key, count) in others {
                *own.entry(*key).or_default() += count;
            }
        }
    }

    fn line(&self, kind: Kind) -> String {
        let by = |counts: &BTreeMap<u32, u64>| {
            let each: Vec<_> = counts
                .iter()
                .map(|(key, count)| format!("{count} of {key}"))
                .collect();
            each.join(", ")
        };
        format!(
            "a pass of kind {} into {} by {}, {} stretches, {} draws, {} of them of several commands and {} at most, {} with no list of things, by bytes of a corner {}, by format of an index {}",
            kind.number,
            kind.wide,
            kind.high,
            self.stretches,
            self.draws,
            self.merged,
            self.most,
            self.alone,
            by(&self.corners),
            by(&self.indices),
        )
    }
}

static TOTALS: Mutex<BTreeMap<Kind, Counts>> = Mutex::new(BTreeMap::new());

thread_local! {
    static OWN: RefCell<Option<(Kind, Counts)>> = const { RefCell::new(None) };
}

/// Starts the counting.
pub fn install() {
    let listener = Listener {
        stretch: on_stretch,
        draw: on_draw,
    };
    match pass_draws::install(listener) {
        Ok(()) => LOG.info("the draws of every pass are counted"),
        Err(error) => LOG.warning(&format!("{error}, so no pass's draws are counted")),
    }
}

fn on_stretch(pass: &Pass) {
    let own = Counts {
        stretches: 1,
        ..Counts::default()
    };
    let before = OWN.replace(Some((Kind::of(pass), own)));
    if let Some((kind, counts)) = before {
        let mut totals = TOTALS.lock().unwrap_or_else(PoisonError::into_inner);
        totals.entry(kind).or_default().add(&counts);
    }
}

fn on_draw(draw: &Draw) {
    OWN.with_borrow_mut(|own| {
        if let Some((_, counts)) = own {
            counts.draw(draw);
        }
    });
}

/// Writes one line for each kind of pass.
pub fn write_summary() {
    let totals = TOTALS.lock().unwrap_or_else(PoisonError::into_inner);
    for (kind, counts) in totals.iter() {
        LOG.info(&counts.line(*kind));
    }
}

#[cfg(test)]
mod tests {
    use acevo_hook::pass_draws::{Indices, Vertices};

    use super::*;

    fn draw(pass: Pass, stride: u32, most: u32, things: u64) -> Draw {
        Draw {
            pass,
            indices: Indices {
                at: 1,
                bytes: 6,
                format: 57,
            },
            model: Vertices {
                at: 2,
                bytes: 132,
                stride,
            },
            things: Vertices {
                at: things,
                bytes: 8,
                stride: 8,
            },
            at: 0,
            most,
        }
    }

    #[test]
    fn a_stretch_counts_once_the_thread_starts_the_next() {
        let pass = |kind, right| Pass {
            kind,
            picture: [10, 0, right, 812],
        };
        let (main, mirror) = (pass(2, 1453), pass(4, 778));
        on_stretch(&main);
        on_draw(&draw(main, 44, 1, 5));
        on_draw(&draw(main, 60, 3, 0));
        assert!(TOTALS.lock().unwrap().is_empty());
        on_stretch(&mirror);
        on_draw(&draw(mirror, 44, 1, 5));
        on_stretch(&main);
        on_draw(&draw(main, 44, 2, 5));
        on_stretch(&mirror);

        let totals = TOTALS.lock().unwrap();
        let lines: Vec<_> = totals
            .iter()
            .map(|(kind, counts)| counts.line(*kind))
            .collect();
        assert_eq!(
            lines,
            [
                "a pass of kind 2 into 1443 by 812, 2 stretches, 3 draws, 2 of them of several commands and 3 at most, 1 with no list of things, by bytes of a corner 2 of 44, 1 of 60, by format of an index 3 of 57",
                "a pass of kind 4 into 768 by 812, 1 stretches, 1 draws, 0 of them of several commands and 1 at most, 0 with no list of things, by bytes of a corner 1 of 44, by format of an index 1 of 57",
            ]
        );
    }
}
