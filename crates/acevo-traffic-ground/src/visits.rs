//! Which traffic cars are near the camera, and whose ground was looked for
//! since they came.

use std::collections::HashMap;

/// How many passes over the traffic a near car may miss and still be on the
/// same visit. One that stands right at the edge of the 50 m misses some.
const MISSED: u64 = 2;

/// The passes after which a car that left is forgotten, half a minute or so.
const FORGOTTEN: u64 = 2_000;

/// The cars that are kept before any is forgotten, above the 80 the game
/// drives at once.
const KEPT: usize = 256;

/// A car's last visit.
#[derive(Clone, Copy, Debug)]
struct Visit {
    /// The pass that last saw it near.
    seen: u64,
    /// Whether the game has an answer from this visit.
    answered: bool,
    /// Whether the car was near before.
    again: bool,
}

/// The visits of the session, and what its summary says.
#[derive(Debug, Default)]
pub struct Visits {
    /// The passes so far.
    pass: u64,
    cars: HashMap<u64, Visit>,
    /// Cars that came near again.
    again: u64,
    /// Looks at an answer that was from an earlier visit.
    held_back: u64,
}

impl Visits {
    /// The game goes over its traffic once more.
    pub fn pass(&mut self) {
        self.pass = self.pass.saturating_add(1);
    }

    /// The game looks up the answer of a car that is near. Whether that is
    /// from this visit.
    pub fn counts(&mut self, car: u64) -> bool {
        let pass = self.pass;
        if self.cars.len() >= KEPT && !self.cars.contains_key(&car) {
            self.cars
                .retain(|_, visit| pass.saturating_sub(visit.seen) <= FORGOTTEN);
        }
        let visit = self.cars.entry(car).or_insert(Visit {
            seen: pass,
            answered: false,
            again: false,
        });
        if pass.saturating_sub(visit.seen) > MISSED + 1 {
            visit.answered = false;
            visit.again = true;
            self.again = self.again.saturating_add(1);
        }
        visit.seen = pass;
        if visit.again && !visit.answered {
            self.held_back = self.held_back.saturating_add(1);
        }
        visit.answered
    }

    /// The game has a new answer for a car.
    pub fn answered(&mut self, car: u64) {
        if let Some(visit) = self.cars.get_mut(&car) {
            visit.answered = true;
        }
    }

    /// The line for the end of the log.
    pub fn summary(&self) -> String {
        if self.again == 0 {
            return "no traffic car came near again".to_owned();
        }
        format!(
            "traffic cars came near again {} times, and the ground of an earlier visit was held back {} times",
            self.again, self.held_back
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One pass in which these cars are near, with whose answers count. The
    /// physics answers for each before the next.
    fn pass(visits: &mut Visits, near: &[u64]) -> Vec<bool> {
        visits.pass();
        let counts = near.iter().map(|&car| visits.counts(car)).collect();
        for &car in near {
            visits.answered(car);
        }
        counts
    }

    fn passes(visits: &mut Visits, count: u64) {
        for _ in 0..count {
            visits.pass();
        }
    }

    #[test]
    fn a_car_that_stays_near_goes_by_each_answer_from_the_second_pass_on() {
        let mut visits = Visits::default();
        assert_eq!(pass(&mut visits, &[7]), [false]);
        for _ in 0..500 {
            assert_eq!(pass(&mut visits, &[7]), [true]);
        }
    }

    #[test]
    fn a_car_that_comes_again_waits_for_a_new_answer() {
        let mut visits = Visits::default();
        pass(&mut visits, &[7]);
        assert_eq!(pass(&mut visits, &[7]), [true]);
        passes(&mut visits, 300);
        assert_eq!(pass(&mut visits, &[7]), [false]);
        assert_eq!(pass(&mut visits, &[7]), [true]);
    }

    #[test]
    fn a_late_answer_is_waited_for() {
        let mut visits = Visits::default();
        pass(&mut visits, &[7]);
        passes(&mut visits, 300);
        for _ in 0..4 {
            visits.pass();
            assert!(!visits.counts(7));
        }
        visits.answered(7);
        assert_eq!(pass(&mut visits, &[7]), [true]);
    }

    #[test]
    fn an_answer_that_comes_after_the_car_left_is_no_answer_for_the_next_visit() {
        let mut visits = Visits::default();
        visits.pass();
        visits.counts(7);
        passes(&mut visits, 5);
        visits.answered(7);
        passes(&mut visits, 5);
        assert_eq!(pass(&mut visits, &[7]), [false]);
    }

    #[test]
    fn a_car_at_the_very_edge_stays_on_its_visit() {
        // it misses two passes at most, and three make a new visit
        for (missed, counts) in [(0, true), (1, true), (2, true), (3, false)] {
            let mut visits = Visits::default();
            pass(&mut visits, &[7]);
            passes(&mut visits, missed);
            assert_eq!(pass(&mut visits, &[7]), [counts], "{missed} missed");
        }
    }

    #[test]
    fn each_car_has_a_visit_of_its_own() {
        let mut visits = Visits::default();
        pass(&mut visits, &[7, 8]);
        for _ in 0..50 {
            assert_eq!(pass(&mut visits, &[8]), [true]);
        }
        assert_eq!(pass(&mut visits, &[7, 8, 9]), [false, true, false]);
        assert_eq!(pass(&mut visits, &[7, 8, 9]), [true, true, true]);
    }

    #[test]
    #[expect(
        clippy::manual_assert_eq,
        reason = "an assertion stays as it was first written"
    )]
    fn an_answer_for_a_car_never_seen_near_changes_nothing() {
        let mut visits = Visits::default();
        visits.answered(7);
        assert_eq!(pass(&mut visits, &[7]), [false]);
        assert!(visits.cars.len() == 1);
    }

    #[test]
    fn cars_long_gone_are_forgotten_once_there_are_many() {
        let mut visits = Visits::default();
        for car in 0..256 {
            pass(&mut visits, &[car]);
        }
        passes(&mut visits, 3_000);
        assert_eq!(visits.cars.len(), 256);
        // one more, and only those seen within the last passes stay
        pass(&mut visits, &[1_000]);
        assert_eq!(visits.cars.len(), 1);
        // a car seen lately stays, however many there are
        for car in 0..400 {
            pass(&mut visits, &[car, 1_000]);
        }
        assert_eq!(visits.cars.len(), 401);
        assert_eq!(pass(&mut visits, &[1_000]), [true]);
    }

    #[test]
    fn with_few_cars_none_is_forgotten_however_long_it_was_gone() {
        let mut visits = Visits::default();
        pass(&mut visits, &[7]);
        passes(&mut visits, 5_000);
        pass(&mut visits, &[8]);
        assert_eq!(pass(&mut visits, &[7]), [false]);
        assert!(visits.summary().contains("came near again 1 times"));
    }

    #[test]
    fn a_car_is_kept_for_two_thousand_passes() {
        for (gone, kept) in [(2_000, 257), (2_001, 256)] {
            let mut visits = Visits::default();
            pass(&mut visits, &[0]);
            passes(&mut visits, gone - 2);
            visits.pass();
            for car in 1..256 {
                visits.counts(car);
            }
            pass(&mut visits, &[1_000]);
            assert_eq!(visits.cars.len(), kept, "gone for {gone} passes");
        }
    }

    #[test]
    fn the_summary_counts_the_cars_that_came_again() {
        let mut visits = Visits::default();
        assert_eq!(visits.summary(), "no traffic car came near again");
        pass(&mut visits, &[7, 8]);
        passes(&mut visits, 100);
        // the first of them has to wait one pass longer
        visits.pass();
        assert!(!visits.counts(7));
        assert_eq!(pass(&mut visits, &[7, 8]), [false, false]);
        assert_eq!(pass(&mut visits, &[7, 8]), [true, true]);
        assert_eq!(
            visits.summary(),
            "traffic cars came near again 2 times, and the ground of an earlier visit was held back 3 times"
        );
    }
}
