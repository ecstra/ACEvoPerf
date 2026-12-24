//! How what is left of the card is shared between textures and models. The
//! game gives each two fifths of its remainder, and textures never more than
//! 1,433 MB on any card, so a good part of the card stays empty while
//! textures are blurry. Here models keep what they need and textures get the
//! rest, less a part that stays free. All sizes are in MB.

/// The most the game gives textures by itself, whatever the card.
const GAME_TEXTURE_LIMIT: i64 = 1433;

/// The least the game gives textures and models.
const LEAST_TEXTURES: i64 = 512;
const LEAST_MODELS: i64 = 256;

/// What models need where textures are short of room. Free roam used up to
/// 1,053 of 1,100.
const MODELS_NEED: i64 = 1200;

/// The part of the budget by which the pool that is there may differ from
/// the size there would be room for. The game's count of a renderer moves by
/// up to 170 MB between two changes at the same setting, of 5,226, and the
/// game used 92 percent at most where 95 were given out.
const CLOSE: i64 = 20;

/// Room for every texture free roam asks for at its finest. Past it more
/// goes to textures only once models have the game's own share.
const TEXTURES_FULL: i64 = 3072;

/// The largest texture pool the game knows a setting for.
pub(crate) const LARGEST_TEXTURES_MB: i32 = 6144;
const LARGEST_TEXTURES: i64 = LARGEST_TEXTURES_MB as i64;

/// What each gets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Shares {
    pub(crate) textures: i64,
    pub(crate) models: i64,
}

impl Shares {
    /// What the game gives by itself.
    pub(crate) fn of_the_game(remainder: i64) -> Shares {
        let own = two_fifths(remainder);
        Shares {
            textures: own.clamp(LEAST_TEXTURES, GAME_TEXTURE_LIMIT),
            models: own.max(LEAST_MODELS),
        }
    }

    /// What the card has room for, with `kept` percent of the budget free.
    pub(crate) fn of_the_card(remainder: i64, budget: i64, kept: i64) -> Shares {
        let game = Shares::of_the_game(remainder);
        let need = game.models.min(MODELS_NEED);
        let room = remainder.saturating_sub(budget.saturating_mul(kept) / 100);
        let short = room.saturating_sub(need).min(TEXTURES_FULL);
        let plenty = room.saturating_sub(game.models).min(LARGEST_TEXTURES);
        let textures = short.max(plenty).max(game.textures);
        Shares {
            textures,
            models: room.saturating_sub(textures).max(need),
        }
    }

    /// What each gets where `now` is what they have. A pool of another size
    /// has every texture load again, so one close to it stays as it is.
    pub(crate) fn or_keep(self, now: Shares, budget: i64) -> Shares {
        let close = budget / CLOSE;
        let more = self.textures.saturating_sub(now.textures);
        if more.abs() > close {
            return self;
        }
        let left = self.models.saturating_add(more);
        Shares {
            textures: now.textures,
            models: left
                .max(self.models.min(MODELS_NEED))
                .max(now.models.min(left.saturating_add(close))),
        }
    }

    /// The log's line for one sizing.
    pub(crate) fn line(self, budget: i64, game: Shares) -> String {
        format!(
            "of the {budget} MB the game may use on the card textures get {} and models {}, where the game by itself gives them {} and {}",
            self.textures, self.models, game.textures, game.models
        )
    }
}

/// The share the game takes of its remainder, twice.
fn two_fifths(remainder: i64) -> i64 {
    remainder.saturating_mul(2) / 5
}

/// The remainder that has the game come to this size, since it takes two
/// fifths of what it is answered.
pub(crate) fn answer(size: i64) -> i64 {
    size.saturating_mul(5).saturating_add(1) / 2
}

/// What the game asks the remainder for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ask {
    Models,
    Textures,
}

/// Which of the two asks of a sizing comes next.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Turn(Ask);

impl Turn {
    pub(crate) const fn new() -> Turn {
        Turn(Ask::Models)
    }

    /// A renderer is about to be built, and its sizing asks for models first.
    pub(crate) fn renderer_comes(&mut self) {
        self.0 = Ask::Models;
    }

    /// The game asks.
    pub(crate) fn next(&mut self) -> Ask {
        std::mem::replace(&mut self.0, Ask::Textures)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn shares(textures: i64, models: i64) -> Shares {
        Shares { textures, models }
    }

    /// The game's own arithmetic on an answered remainder.
    #[expect(clippy::cast_precision_loss, reason = "sizes far below 2^52")]
    #[expect(clippy::cast_possible_truncation, reason = "the game truncates")]
    fn of(remainder: i64) -> i64 {
        (remainder as f64 * 0.8 * 0.5) as i64
    }

    #[test]
    fn the_game_gives_two_fifths_and_stops_textures_at_1433() {
        for (remainder, expected) in [
            // startup of the reference laptop on 2026-12-24
            (3_060, shares(1_224, 1_224)),
            (3_582, shares(1_432, 1_432)),
            (3_585, shares(1_433, 1_434)),
            (19_500, shares(1_433, 7_800)),
            (1_000, shares(512, 400)),
            (100, shares(512, 256)),
        ] {
            assert_eq!(Shares::of_the_game(remainder), expected, "{remainder}");
        }
    }

    #[test]
    fn textures_take_what_the_card_has_left() {
        for (card, (remainder, budget, kept), expected) in [
            (
                "6 GB at 1080p, measured",
                (3_060, 5_226, 3),
                shares(1_704, 1_200),
            ),
            ("6 GB at 1440p", (2_676, 5_226, 3), shares(1_450, 1_070)),
            ("6 GB at 4K", (1_726, 5_226, 3), shares(880, 690)),
            // all of the game's textures fit, so models get the rest
            ("8 GB at 1440p", (4_750, 7_300, 3), shares(3_072, 1_459)),
            ("8 GB at 4K", (3_800, 7_300, 3), shares(2_381, 1_200)),
            // models have the game's own share and textures still more
            ("12 GB at 1440p", (8_650, 11_200, 3), shares(4_854, 3_460)),
            ("16 GB at 4K", (11_700, 15_200, 3), shares(6_144, 5_100)),
            ("24 GB at 4K", (19_500, 23_000, 3), shares(6_144, 12_666)),
            (
                "6 GB under Proton",
                (3_978, 6_144, 15),
                shares(1_857, 1_200),
            ),
        ] {
            let found = Shares::of_the_card(remainder, budget, kept);
            assert_eq!(found, expected, "{card}");
        }
    }

    #[test]
    fn a_card_with_nothing_to_spare_keeps_the_game_s_own() {
        for remainder in [1, 300, 640, 1_000, 1_300] {
            assert_eq!(
                Shares::of_the_card(remainder, 5_226, 5),
                Shares::of_the_game(remainder),
                "{remainder}"
            );
        }
    }

    #[test]
    fn nobody_gets_less_than_from_the_game_but_models_past_their_need() {
        for budget in (3_000..=24_000).step_by(250) {
            for remainder in (0..budget).step_by(130) {
                for kept in [3, 5, 15] {
                    let card = Shares::of_the_card(remainder, budget, kept);
                    let game = Shares::of_the_game(remainder);
                    let which = format!("{remainder} of {budget}, {kept} kept");
                    assert!(card.textures >= game.textures, "{which}");
                    assert!(card.models >= game.models.min(1_200), "{which}");
                    assert!(card.textures <= 6_144, "{which}");
                    // more than the game takes only from what is really there
                    let left = remainder - budget * kept / 100;
                    let taken = card.textures + card.models;
                    let own = game.textures + game.models.min(1_200);
                    assert!(taken <= left.max(own), "{which}");
                }
            }
        }
    }

    #[test]
    fn a_size_close_to_the_pool_that_is_there_leaves_it_as_it_is() {
        const SIX: i64 = 5_226;
        const FOUR: i64 = 3_300;
        for (what, (budget, now, card), expected) in [
            (
                "the same setting again, 129 MB apart, measured",
                (SIX, shares(1_704, 1_200), shares(1_575, 1_200)),
                shares(1_704, 1_200),
            ),
            (
                "a twentieth of the budget less",
                (SIX, shares(1_704, 1_200), shares(1_443, 1_200)),
                shares(1_704, 1_200),
            ),
            (
                "one more than that",
                (SIX, shares(1_704, 1_200), shares(1_442, 1_200)),
                shares(1_442, 1_200),
            ),
            (
                "a twentieth more, which models get",
                (SIX, shares(1_443, 1_200), shares(1_704, 1_200)),
                shares(1_443, 1_461),
            ),
            (
                "one more than that too",
                (SIX, shares(1_442, 1_200), shares(1_704, 1_200)),
                shares(1_704, 1_200),
            ),
            (
                "models past their need give way first",
                (SIX, shares(1_704, 1_200), shares(1_604, 1_250)),
                shares(1_704, 1_200),
            ),
            (
                "models short of it keep what they got",
                (SIX, shares(980, 690), shares(880, 690)),
                shares(980, 690),
            ),
            (
                "a small card has less to spare",
                (FOUR, shares(800, 600), shares(635, 600)),
                shares(800, 600),
            ),
            (
                "one more than that there",
                (FOUR, shares(800, 600), shares(634, 600)),
                shares(634, 600),
            ),
        ] {
            assert_eq!(card.or_keep(now, budget), expected, "{what}");
        }
    }

    #[test]
    fn a_pool_that_is_kept_never_takes_more_than_a_twentieth_beyond_the_plan() {
        for budget in (3_000..=24_000).step_by(700) {
            for remainder in (0..budget).step_by(170) {
                let card = Shares::of_the_card(remainder, budget, 3);
                for pool in (512..=6_144).step_by(90) {
                    let kept = card.or_keep(shares(pool, 1_200), budget);
                    let which = format!("{pool} there, {remainder} of {budget}");
                    let planned = card.textures + card.models;
                    let taken = kept.textures + kept.models;
                    assert!(taken <= planned + budget / 20, "{which}");
                    assert!(kept.models >= card.models.min(1_200), "{which}");
                    assert!([pool, card.textures].contains(&kept.textures), "{which}");
                }
            }
        }
    }

    #[test]
    fn the_game_comes_to_exactly_the_size_it_is_answered_for() {
        for size in 0..=20_000 {
            assert_eq!(of(answer(size)), size);
        }
    }

    #[test]
    fn each_sizing_asks_for_models_and_then_for_textures() {
        let mut turn = Turn::new();
        for _ in 0..3 {
            turn.renderer_comes();
            assert_eq!(turn.next(), Ask::Models);
            assert_eq!(turn.next(), Ask::Textures);
        }
        // a sizing whose textures were never asked for
        turn.renderer_comes();
        assert_eq!(turn.next(), Ask::Models);
        turn.renderer_comes();
        assert_eq!(turn.next(), Ask::Models);
    }

    #[test]
    fn the_line_names_the_budget_and_both_shares_beside_the_game_s() {
        assert_eq!(
            shares(1_699, 1_100).line(5_226, shares(1_224, 1_224)),
            "of the 5226 MB the game may use on the card textures get 1699 and models 1100, where the game by itself gives them 1224 and 1224"
        );
    }
}
