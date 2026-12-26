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

/// What a session's log says once, with the distance.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum News {
    Far(f32),
    Strange(f32),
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
    /// Those the game's own number stood in, by why. A mirror was near, the
    /// distance made no sense, there was none, or a test asked for it.
    pub near: u64,
    pub strange: u64,
    pub without: u64,
    pub rested: u64,
}

impl Tally {
    pub const fn new() -> Tally {
        Tally {
            far: 0,
            drawn: 0,
            from: 0.0,
            to: 0.0,
            near: 0,
            strange: 0,
            without: 0,
            rested: 0,
        }
    }

    /// Counts a frame that drew `drawn` mirrors, and answers what there is
    /// to say of it.
    pub fn frame(&mut self, look: &Look, drawn: i32) -> Option<News> {
        if look.rests {
            self.rested += 1;
            return None;
        }
        let Some(distance) = look.distance else {
            self.without += 1;
            return None;
        };
        if distance < FAR {
            self.near += 1;
            return None;
        }
        if far(look).is_none() {
            self.strange += 1;
            return (self.strange == 1).then_some(News::Strange(distance));
        }
        let first = self.far == 0;
        self.far += 1;
        self.drawn += u64::from(drawn > 0);
        self.from = if first {
            distance
        } else {
            self.from.min(distance)
        };
        self.to = self.to.max(distance);
        first.then_some(News::Far(distance))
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
            strange,
            without,
            rested,
        } = self;
        if *self == Tally::new() {
            return None;
        }
        Some(format!(
            "far mirrors were drawn in {drawn} of {far} frames, {from:.1} to {to:.1} m away, and the game had its own way in {near} frames with one near, {strange} with a distance that makes no sense, {without} with none in use and {rested} of a test"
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
        let far = |distance| Some(News::Far(distance));
        assert_eq!(tally.frame(&look(Some(5.5), 60.0), 1), far(5.5));
        // it is said once
        assert_eq!(tally.frame(&look(Some(7.26), 60.0), 0), None);
        // 3 m away is far already
        assert_eq!(tally.frame(&look(Some(3.0), 60.0), 1), None);
        assert_eq!(tally.frame(&look(Some(4.0), 60.0), 0), None);
        assert_eq!(tally.frame(&look(Some(6.0), 60.0), 2), None);
        assert_eq!(
            tally.summary().unwrap(),
            "far mirrors were drawn in 3 of 5 frames, 3.0 to 7.3 m away, and the game had its own way in 0 frames with one near, 0 with a distance that makes no sense, 0 with none in use and 0 of a test"
        );
    }

    #[test]
    fn the_summary_says_why_the_game_had_its_own_way() {
        let resting = |distance| Look {
            rests: true,
            ..look(distance, 60.0)
        };
        let mut tally = Tally::new();
        for (look, news) in [
            // a test counts as one wherever the mirrors are
            (resting(Some(50.0)), None),
            (resting(Some(0.6)), None),
            (resting(Some(5_000.0)), None),
            (resting(None), None),
            (look(Some(0.6), 60.0), None),
            (look(Some(2.99), 60.0), None),
            (look(Some(0.4), 60.0), None),
            (look(None, 60.0), None),
            // and what makes no sense is said once
            (look(Some(5_183.2), 60.0), Some(News::Strange(5_183.2))),
            (look(Some(100.0), 60.0), None),
        ] {
            assert_eq!(tally.frame(&look, 1), news, "{look:?}");
        }
        assert_eq!(
            tally.summary().unwrap(),
            "far mirrors were drawn in 0 of 0 frames, 0.0 to 0.0 m away, and the game had its own way in 3 frames with one near, 2 with a distance that makes no sense, 1 with none in use and 4 of a test"
        );
    }
}
