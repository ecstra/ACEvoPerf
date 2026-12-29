//! Where the mod has written over the game's code. Each place is written
//! once. A second write there would undo the first one's work without anyone
//! hearing of it, so it is refused.

use std::ops::Range;
use std::sync::{Mutex, PoisonError};

/// The addresses written over so far.
#[derive(Debug, Default)]
pub(super) struct Register(Mutex<Vec<Range<usize>>>);

impl Register {
    pub(super) const fn new() -> Register {
        Register(Mutex::new(Vec::new()))
    }

    /// Notes a place that is about to be written over. Answers whether nobody
    /// had written there before.
    pub(super) fn note(&self, place: Range<usize>) -> bool {
        let mut places = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let is_free = !places.iter().any(|taken| overlap(taken, &place));
        if is_free {
            places.push(place);
        }
        is_free
    }

    /// Whether any byte of `place` has been written over.
    pub(super) fn holds(&self, place: &Range<usize>) -> bool {
        let places = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        places.iter().any(|taken| overlap(taken, place))
    }
}

fn overlap(one: &Range<usize>, other: &Range<usize>) -> bool {
    one.start < other.end && other.start < one.end
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_is_written_over_once() {
        let register = Register::new();
        assert!(register.note(100..105));
        // the same, one byte at either end, inside it and around it
        for again in [100..105, 96..101, 104..108, 102..103, 90..110] {
            assert!(register.holds(&again), "{again:?}");
            assert!(!register.note(again.clone()), "{again:?}");
        }
    }

    #[test]
    fn places_side_by_side_are_two() {
        let register = Register::new();
        for place in [100..105, 105..110, 95..100] {
            assert!(!register.holds(&place), "{place:?}");
            assert!(register.note(place.clone()), "{place:?}");
        }
    }

    #[test]
    fn a_refused_place_is_not_noted() {
        let register = Register::new();
        assert!(register.note(100..105));
        assert!(!register.note(104..120));
        assert!(!register.holds(&(105..120)));
    }
}
