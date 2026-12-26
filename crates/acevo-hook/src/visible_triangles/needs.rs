//! How many commands each model asked for lately. Of a thousand draws most
//! show nothing and a few need hundreds of commands, and the room has to be
//! set aside before the card knows. So a draw gets what its model needed a
//! few frames ago and some more. Where that was too little the game draws it
//! whole, and a few frames on it has its room.

use std::sync::atomic::{AtomicU64, Ordering};

/// The places for models, as many as so many bits can name. A world draws
/// some 1,200 models.
const PLACE_BITS: u32 = 14;
const PLACES: usize = 1 << PLACE_BITS;

/// The commands kept for a model nothing is known of. What showed in the frame
/// before is what the guess draws, so a model that showed nothing needs next
/// to none, and what comes into view all at once is the second look's.
pub(super) const FEWEST_GUESS: u32 = 16;
pub(super) const FEWEST_LOOK: u32 = 48;

/// The most for any model.
const MOST: u32 = 4_096;

/// The part of a place that holds the need, under what is left of the model.
const NEED_BITS: u32 = 24;
const NEED: u64 = (1 << NEED_BITS) - 1;

/// What is known of each model, by where its indices lie. The game's threads
/// read it as they draw, and one thread at a time writes it.
#[derive(Debug)]
pub(super) struct Needs {
    /// The least any draw gets.
    fewest: u32,
    places: Box<[AtomicU64]>,
}

impl Needs {
    pub(super) fn new(fewest: u32) -> Needs {
        Needs {
            fewest,
            places: (0..PLACES).map(|_| AtomicU64::new(0)).collect(),
        }
    }

    /// The commands to set aside for a draw of this model.
    pub(super) fn share(&self, model: u64) -> u32 {
        let need = self.need(model).unwrap_or_default();
        (need + need / 2 + 16).clamp(self.fewest, MOST)
    }

    /// A draw of the model asked for this many commands. The need goes up at
    /// once and down slowly, since a camera that turns away turns back.
    ///
    /// Where other models hold both of its places it gets the one that needs
    /// less, once that is no more than its own. A model that is gone needs
    /// less with each frame.
    pub(super) fn learn(&self, model: u64, asked: u32) {
        let (name, [first, second]) = name(model);
        let (a, b) = (self.at(first), self.at(second));
        let (place, held) = if a.name == name || (b.name != name && a.need <= b.need) {
            (first, a)
        } else {
            (second, b)
        };
        let kept = held.need - held.need.div_ceil(64);
        let asked = asked.min(MOST);
        let held = if held.name == name {
            Held {
                name,
                need: asked.max(kept),
            }
        } else if asked >= held.need {
            Held { name, need: asked }
        } else {
            Held { need: kept, ..held }
        };
        if let Some(place) = self.places.get(place) {
            let word = (held.name << NEED_BITS) + u64::from(held.need);
            place.store(word, Ordering::Relaxed);
        }
    }

    fn need(&self, model: u64) -> Option<u32> {
        let (name, places) = name(model);
        let held = places.map(|place| self.at(place));
        let own = held.iter().find(|held| held.name == name)?;
        Some(own.need)
    }

    fn at(&self, place: usize) -> Held {
        let word = self
            .places
            .get(place)
            .map_or(0, |place| place.load(Ordering::Relaxed));
        Held {
            name: word >> NEED_BITS,
            need: u32::try_from(word & NEED).unwrap_or_default(),
        }
    }
}

/// What a place holds, a name of nought where it is free.
#[derive(Clone, Copy, Debug)]
struct Held {
    name: u64,
    need: u32,
}

/// What a place holds of a model's name, never nought, and the two places the
/// model may have.
fn name(model: u64) -> (u64, [usize; 2]) {
    let spread = spread(model);
    let first = usize::try_from(spread >> (u64::BITS - PLACE_BITS)).unwrap_or_default();
    let name = (spread << PLACE_BITS) >> NEED_BITS;
    (name.max(1), [first, first ^ 1])
}

/// The last step of the `MurmurHash3` of 128 bits. Models lie at even steps,
/// and one multiplication alone leaves most of them on a few places.
fn spread(model: u64) -> u64 {
    let fold = |bits: u64| bits ^ (bits >> 33);
    let once = fold(model).wrapping_mul(0xFF51_AFD7_ED55_8CCD);
    fold(fold(once).wrapping_mul(0xC4CE_B9FE_1A85_EC53))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_model_gets_half_as_much_again_as_it_asked_for() {
        let needs = Needs::new(FEWEST_LOOK);
        assert_eq!(needs.share(0x1000), 48);
        needs.learn(0x1000, 400);
        assert_eq!(needs.share(0x1000), 616);
        // and what another one asked for is its own
        assert_eq!(needs.share(0x2000), 48);
        needs.learn(0x2000, 20);
        assert_eq!(needs.share(0x2000), 48);
        needs.learn(0x2000, 30);
        assert_eq!(needs.share(0x2000), 61);
    }

    #[test]
    fn a_model_nothing_is_known_of_gets_the_least_there_is() {
        let guess = Needs::new(FEWEST_GUESS);
        assert_eq!(guess.share(0x1000), 16);
        guess.learn(0x1000, 0);
        assert_eq!(guess.share(0x1000), 16);
        guess.learn(0x1000, 1);
        assert_eq!(guess.share(0x1000), 17);
    }

    #[test]
    fn a_model_s_name_and_places_are_parts_of_its_published_hash() {
        assert_eq!(spread(1), 0xB456_BCFC_34C2_CB2C);
        assert_eq!(spread(2), 0x3ABF_2A20_6506_83E7);
        // the upper 14 bits are the place, and the 40 below them the name
        assert_eq!(name(1), (0xAF_3F0D_30B2, [0x2D15, 0x2D14]));
        assert_eq!(name(2), (0xCA_8819_41A0, [0x0EAF, 0x0EAE]));
    }

    #[test]
    fn no_model_gets_more_than_a_draw_may_have() {
        let needs = Needs::new(FEWEST_LOOK);
        needs.learn(0x1000, u32::MAX);
        assert_eq!(needs.share(0x1000), 4_096);
        needs.learn(0x1000, u32::MAX);
        assert_eq!(needs.share(0x1000), 4_096);
    }

    #[test]
    fn a_need_goes_up_at_once_and_down_slowly() {
        let needs = Needs::new(FEWEST_LOOK);
        needs.learn(0x1000, 640);
        needs.learn(0x1000, 0);
        // a 64th less
        assert_eq!(needs.share(0x1000), 630 + 315 + 16);
        needs.learn(0x1000, 1_000);
        assert_eq!(needs.share(0x1000), 1_516);
        for _ in 0..600 {
            needs.learn(0x1000, 0);
        }
        assert_eq!(needs.share(0x1000), 48);
    }

    #[test]
    fn a_world_of_models_is_known_all_at_once_at_whatever_steps_they_lie() {
        for step in [6, 64, 1_000, 1_344, 4_096, 65_536] {
            let needs = Needs::new(FEWEST_LOOK);
            let models = (0..1_500_u64).map(|number| 0x2_F000_0000 + number * step);
            for model in models.clone() {
                needs.learn(model, 100);
            }
            let known = models.filter(|&model| needs.share(model) == 166).count();
            // three in a thousand find both of their places held
            assert!(known > 1_480, "{known} at steps of {step}");
        }
    }

    #[test]
    fn the_larger_of_two_needs_stays_where_three_models_share_two_places() {
        let needs = Needs::new(FEWEST_LOOK);
        let (_, places) = name(1);
        let mut same = (1..1_000_000).filter(|&model| name(model).1[0] & !1 == places[0] & !1);
        let [a, b, c] = [(); 3].map(|()| same.next().unwrap());
        needs.learn(a, 500);
        needs.learn(b, 300);
        needs.learn(c, 200);
        assert_eq!(needs.share(a), 766);
        // a 64th less than 300 and half as much again
        assert_eq!(needs.share(b), 295 + 147 + 16);
        assert_eq!(needs.share(c), 48);
        // once nothing draws the second any more the third gets its place
        for _ in 0..40 {
            needs.learn(a, 500);
            needs.learn(c, 200);
        }
        assert_eq!(needs.share(a), 766);
        assert_eq!(needs.share(b), 48);
        assert_eq!(needs.share(c), 316);
    }
}
