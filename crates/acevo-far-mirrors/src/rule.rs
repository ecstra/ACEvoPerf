//! How often the mirrors are drawn, and what came of it.

use acevo_hook::mirrors::Look;

/// From here on a mirror is far, in metres. The driver's own are within an
/// arm's length and a half, and the view from behind the car is past it.
const FAR: f32 = 3.0;

/// Beyond this the places make no sense.
const STRANGE: f32 = 100.0;

/// How often a second far mirrors are drawn.
const OFTEN: f32 = 20.0;

/// The distance of the nearest mirror, where it is far.
fn far(look: &Look) -> Option<f32> {
    look.distance
        .filter(|distance| (FAR..STRANGE).contains(distance))
}

/// How often a second the mirrors are drawn, never more often than the game
/// has them.
pub fn rate(look: &Look) -> f32 {
    if look.rests || far(look).is_none() {
        look.rate
    } else {
        look.rate.min(OFTEN)
    }
}

/// The frames of a session.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tally {
    /// Those with far mirrors, how many of them drew any, and the least and
    /// the most they were away.
    pub far: u64,
    pub drawn: u64,
    pub from: f32,
    pub to: f32,
    /// Those the game's own number stood in.
    pub near: u64,
}

impl Tally {
    pub const fn new() -> Tally {
        Tally {
            far: 0,
            drawn: 0,
            from: 0.0,
            to: 0.0,
            near: 0,
        }
    }

    /// Counts a frame that drew `drawn` mirrors, and answers the distance
    /// where they are far for the first time.
    pub fn frame(&mut self, look: &Look, drawn: i32) -> Option<f32> {
        let Some(distance) = far(look).filter(|_| !look.rests) else {
            self.near += 1;
            return None;
        };
        let first = self.far == 0;
        self.far += 1;
        self.drawn += u64::from(drawn > 0);
        self.from = if first {
            distance
        } else {
            self.from.min(distance)
        };
        self.to = self.to.max(distance);
        first.then_some(distance)
    }

    /// The line for the end of the log, or nothing where there were no
    /// mirrors.
    pub fn summary(&self) -> Option<String> {
        let Tally {
            far,
            drawn,
            from,
            to,
            near,
        } = self;
        if *far == 0 && *near == 0 {
            return None;
        }
        if *far == 0 {
            return Some(format!(
                "the mirrors were never far, so they were drawn as the game has them in all {near} frames"
            ));
        }
        Some(format!(
            "the mirrors were {from:.1} to {to:.1} m away in {far} frames and drawn in {drawn} of them, and as the game has them in {near} more"
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look(distance: Option<f32>, rate: f32) -> Look {
        Look {
            distance,
            rate,
            rests: false,
        }
    }

    #[test]
    fn far_mirrors_are_drawn_twenty_times_a_second() {
        for (distance, own, wanted) in [
            // the driver's seat and beside the car
            (Some(0.6), 60.0, 60.0),
            (Some(2.99), 60.0, 60.0),
            // from behind the car on
            (Some(3.0), 60.0, 20.0),
            (Some(5.5), 60.0, 20.0),
            (Some(99.9), 60.0, 20.0),
            // four mirrors share the game's number, and theirs is lower already
            (Some(5.5), 15.0, 15.0),
            // places that make no sense, and no mirror at all
            (Some(100.0), 60.0, 60.0),
            (Some(f32::NAN), 60.0, 60.0),
            (Some(f32::INFINITY), 60.0, 60.0),
            (None, 60.0, 60.0),
        ] {
            let is = rate(&look(distance, own));
            assert!((is - wanted).abs() < f32::EPSILON, "{distance:?} {own}");
        }
        // a test holds the game's own against it
        let resting = Look {
            rests: true,
            ..look(Some(5.5), 60.0)
        };
        assert!((rate(&resting) - 60.0).abs() < f32::EPSILON);
    }

    #[test]
    fn the_summary_says_how_often_far_mirrors_were_drawn() {
        let mut tally = Tally::new();
        assert_eq!(tally, Tally::default());
        assert_eq!(tally.summary(), None);
        assert_eq!(tally.frame(&look(Some(0.6), 60.0), 1), None);
        assert_eq!(tally.frame(&look(None, 60.0), 0), None);
        assert_eq!(
            tally.summary().unwrap(),
            "the mirrors were never far, so they were drawn as the game has them in all 2 frames"
        );
        assert_eq!(tally.frame(&look(Some(5.5), 60.0), 1), Some(5.5));
        assert_eq!(tally.frame(&look(Some(7.26), 60.0), 0), None);
        assert_eq!(tally.frame(&look(Some(4.0), 60.0), 0), None);
        assert_eq!(tally.frame(&look(Some(6.0), 60.0), 2), None);
        let resting = Look {
            rests: true,
            ..look(Some(50.0), 60.0)
        };
        assert_eq!(tally.frame(&resting, 1), None);
        assert_eq!(
            tally.summary().unwrap(),
            "the mirrors were 4.0 to 7.3 m away in 4 frames and drawn in 2 of them, and as the game has them in 3 more"
        );
    }

    #[test]
    fn a_session_with_far_mirrors_alone_has_a_summary_too() {
        let mut tally = Tally::new();
        tally.frame(&look(Some(5.0), 60.0), 1);
        assert_eq!(
            tally.summary().unwrap(),
            "the mirrors were 5.0 to 5.0 m away in 1 frames and drawn in 1 of them, and as the game has them in 0 more"
        );
    }
}
