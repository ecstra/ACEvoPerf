//! One sizing of the game's pools after the other. The first gives each what
//! the card has room for. A later one, at a graphics change, only gives
//! another size where it differs by much, since a new texture pool has every
//! texture load again while the player waits.

use acevo_core::log::Level;

use crate::rule::{self, Change, Count, Sizing};
use crate::shares::{self, Ask, Shares, Turn};

/// What a sizing goes by beside the game's own remainder, in MB.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Card {
    /// What the game sets aside for the world, where it could be read.
    pub(crate) reserve: Option<i64>,
    /// What Windows lets the game use, where it could be read.
    pub(crate) budget: Option<i64>,
    /// The percent of it that stays free.
    pub(crate) kept: i64,
}

/// What the game hears at one of its asks.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Answer {
    /// The remainder to size from.
    pub(crate) remainder: i64,
    /// Whether it is the texture pool that is sized to a share of the mod's.
    pub(crate) sizes_textures: bool,
    /// What the log should say of the sizing.
    pub(crate) lines: Vec<(Level, String)>,
}

/// What the sizings so far have shown, and what they gave.
#[derive(Debug)]
pub(crate) struct Sizer {
    count: Count,
    turn: Turn,
    /// The remainder before the newest renderer was built.
    before: i64,
    given: Option<Shares>,
}

impl Sizer {
    pub(crate) const fn new() -> Sizer {
        Sizer {
            count: Count::new(),
            turn: Turn::new(),
            before: 0,
            given: None,
        }
    }

    /// The game is about to build a renderer, with this remainder.
    pub(crate) fn renderer_comes(&mut self, remainder: i64) {
        self.count.renderer_comes(remainder);
        self.turn.renderer_comes();
        self.before = remainder;
    }

    /// The game asks what is left for its models, and then the same for its
    /// textures. Both hear of one decision, made at the first.
    pub(crate) fn asked(&mut self, own: i64, card: Card) -> Answer {
        let ask = self.turn.next();
        let sizing = self.count.sized(own, card.reserve);
        let mut lines = Vec::new();
        if ask == Ask::Models {
            self.given = self.decide(own, sizing, card, &mut lines);
        }
        Answer {
            remainder: self.given.map_or(sizing.remainder, |given| match ask {
                Ask::Models => shares::answer(given.models),
                Ask::Textures => shares::answer(given.textures),
            }),
            sizes_textures: ask == Ask::Textures && self.given.is_some(),
            lines,
        }
    }

    /// What each gets from now on, or nothing where the game shares the card
    /// out by itself.
    fn decide(
        &self,
        own: i64,
        sizing: Sizing,
        card: Card,
        lines: &mut Vec<(Level, String)>,
    ) -> Option<Shares> {
        let planned = self
            .left(own, sizing)
            .zip(card.budget)
            .map(|(left, budget)| (Shares::of_the_card(left, budget, card.kept), left, budget))
            // at 0 there may be less than that, so it is no reason for more
            .filter(|(planned, ..)| {
                own > 0 || self.given.is_none_or(|now| planned.textures < now.textures)
            });
        let Some((planned, left, budget)) = planned else {
            lines.push((Level::Warning, self.unread_line()));
            return self.given;
        };
        if let Some(change) = sizing.change {
            let line = match (change, self.given) {
                (Change::LeftAlone, Some(_)) => {
                    "not all that is in use could be read at this graphics change, so what the card has left is held against the startup's".to_owned()
                }
                (Change::LeftAlone, None) | (Change::Corrected(_), _) => {
                    rule::change_line(own, sizing.remainder, change)
                }
            };
            lines.push((Level::Info, line));
        }
        lines.push((Level::Info, planned.line(budget, Shares::of_the_game(left))));
        let given = self
            .given
            .map_or(planned, |now| planned.or_keep(now, budget));
        if given.textures != planned.textures {
            lines.push((
                Level::Info,
                format!(
                    "the texture pool stays at {} MB, since the {} MB there would be room for now are close to it",
                    given.textures, planned.textures
                ),
            ));
        }
        Some(given)
    }

    /// The remainder to plan by, where enough could be read for one.
    fn left(&self, own: i64, sizing: Sizing) -> Option<i64> {
        let read = match sizing.change {
            None => None,
            Some(Change::Corrected(_)) => Some(sizing.remainder),
            // the game stops at 0 where the new renderer takes all there was and more
            Some(Change::LeftAlone) if own == 0 => self.count.left_beside(self.before),
            Some(Change::LeftAlone) => self.count.left_beside_the_newest(),
        };
        // with nothing given yet, the game's own is all there is to go by
        read.or_else(|| (self.given.is_none() && own > 0).then_some(own))
    }

    fn unread_line(&self) -> String {
        match self.given {
            Some(now) => format!(
                "what the card has left could not be read at this graphics change, so textures keep their {} MB and models their {}",
                now.textures, now.models
            ),
            None => "the card's memory could not be read, so the game shares it out by itself"
                .to_owned(),
        }
    }
}

#[cfg(test)]
#[expect(
    clippy::similar_names,
    reason = "a sizer gives sizes, and both names say what they are"
)]
mod tests {
    use super::*;

    /// The reference laptop's card, as the game reads it at startup.
    const CARD: Card = Card {
        reserve: Some(800),
        budget: Some(5_226),
        kept: 3,
    };

    /// The remainder before a renderer is built and the one the pools are
    /// sized from, as the game counts them. The first three are session
    /// `pool-fit-1-20261224`, at startup and at the changes to DLSS Quality
    /// and back, where the game then made its pool anew.
    const STARTUP: (i64, i64) = (4_016, 3_060);
    const QUALITY: (i64, i64) = (2_335, 1_686);
    const AND_BACK: (i64, i64) = (2_467, 1_689);

    /// What the game sizes its models and its textures to, by its own
    /// arithmetic on what it hears, and the log's lines.
    fn sized(sizer: &mut Sizer, (before, own): (i64, i64), card: Card) -> ((i64, i64), String) {
        sizer.renderer_comes(before);
        let models = sizer.asked(own, card);
        let textures = sizer.asked(own, card);
        assert!(!models.sizes_textures);
        assert_eq!(textures.lines, []);
        let told: Vec<String> = models.lines.into_iter().map(|(_, line)| line).collect();
        let of = |remainder: i64| remainder * 2 / 5;
        (
            (of(textures.remainder), of(models.remainder)),
            told.join("\n"),
        )
    }

    fn started() -> Sizer {
        let mut sizer = Sizer::new();
        assert_eq!(sized(&mut sizer, STARTUP, CARD).0, (1_704, 1_200));
        sizer
    }

    #[test]
    fn changing_a_setting_and_back_leaves_both_pools_alone() {
        let mut sizer = started();
        for change in [QUALITY, AND_BACK, QUALITY, AND_BACK] {
            let (sizes, told) = sized(&mut sizer, change, CARD);
            assert_eq!(sizes, (1_704, 1_200), "{change:?}");
            assert!(told.contains("graphics change"), "{told}");
        }
    }

    #[test]
    fn a_pool_that_stays_says_what_there_would_be_room_for() {
        let mut sizer = started();
        sized(&mut sizer, QUALITY, CARD);
        // a renderer of 824 MB in place of 649
        let told = sized(&mut sizer, (2_467, 1_643), CARD).1;
        assert!(
            told.ends_with(
                "the texture pool stays at 1704 MB, since the 1575 MB there would be room for now are close to it"
            ),
            "{told}"
        );
    }

    #[test]
    fn a_much_larger_picture_takes_from_the_pool_and_a_smaller_one_gives_back() {
        let mut sizer = started();
        sized(&mut sizer, QUALITY, CARD);
        // a renderer of 1,549 MB in place of 649
        let (sizes, _) = sized(&mut sizer, (2_335, 786), CARD);
        assert_eq!(sizes, (1_140, 864));
        // and back, with the large one still in use
        let (sizes, _) = sized(&mut sizer, (1_435, 786), CARD);
        assert_eq!(sizes, (1_704, 1_200));
    }

    #[test]
    fn a_change_that_cannot_be_read_keeps_what_each_has() {
        // the game answers -1 without a budget, and 0 where two large renderers are more than fits
        for unread in [(2_335, -1), (-1, 1_686), (900, 0), (0, 0)] {
            let mut sizer = started();
            let (sizes, told) = sized(&mut sizer, unread, CARD);
            assert_eq!(sizes, (1_704, 1_200), "{unread:?}");
            assert_eq!(
                told,
                "what the card has left could not be read at this graphics change, so textures keep their 1704 MB and models their 1200"
            );
        }
        let mut sizer = started();
        let lost = Card {
            budget: None,
            ..CARD
        };
        assert_eq!(sized(&mut sizer, QUALITY, lost).0, (1_704, 1_200));
    }

    #[test]
    fn a_picture_too_large_beside_the_old_one_still_shrinks_the_pool() {
        // 1440p on the same card, with a renderer of 1,024 MB
        let mut sizer = Sizer::new();
        let startup = (3_700, 2_676);
        assert_eq!(sized(&mut sizer, startup, CARD).0, (1_450, 1_070));
        // one of 1,983 MB for 4K, where 1,951 were left beside the old one
        let (sizes, told) = sized(&mut sizer, (1_951, 0), CARD);
        assert_eq!(sizes, (894, 699));
        assert!(told.starts_with("not all that is in use"), "{told}");
        // another setting at 4K, which tells nothing new
        assert_eq!(sized(&mut sizer, (992, 0), CARD).0, (894, 699));
        // and back to 1440p
        assert_eq!(sized(&mut sizer, (1_101, 77), CARD).0, (1_450, 1_070));
    }

    #[test]
    fn a_startup_that_cannot_be_read_is_the_game_s_own() {
        let mut sizer = Sizer::new();
        sizer.renderer_comes(-1);
        for _ in 0..2 {
            let answer = sizer.asked(-1, CARD);
            assert_eq!(answer.remainder, -1);
            assert!(!answer.sizes_textures);
        }
        let mut sizer = Sizer::new();
        let lost = Card {
            budget: None,
            ..CARD
        };
        sizer.renderer_comes(4_016);
        let answer = sizer.asked(3_060, lost);
        assert_eq!(answer.remainder, 3_060);
        assert_eq!(
            answer.lines,
            [(
                Level::Warning,
                "the card's memory could not be read, so the game shares it out by itself"
                    .to_owned()
            )]
        );
    }

    #[test]
    fn after_a_startup_that_was_lost_the_next_change_shares_the_card_out() {
        let mut sizer = Sizer::new();
        sized(&mut sizer, (-1, -1), CARD);
        // nothing to hold it against, so the game's own remainder is all there is
        let (sizes, _) = sized(&mut sizer, (4_016, 3_060), CARD);
        assert_eq!(sizes, (1_704, 1_200));
    }

    #[test]
    fn only_the_textures_ask_sizes_the_pool() {
        let mut sizer = Sizer::new();
        sizer.renderer_comes(4_016);
        assert!(!sizer.asked(3_060, CARD).sizes_textures);
        assert!(sizer.asked(3_060, CARD).sizes_textures);
    }
}
