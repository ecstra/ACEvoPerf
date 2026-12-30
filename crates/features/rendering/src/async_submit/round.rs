//! The number of the picture that is drawn next. A swap chain has a few and
//! goes round through them, and only once one is shown does it tell the
//! number of the next. While a picture still waits to be shown the number is
//! said ahead, but nobody promises that a chain goes round. So that is done
//! only once it was right for a while, and each number is held against the
//! real one as soon as there is one.

use std::time::Duration;

use engine::orders::Shown;

/// How many pictures in a row have to come out right before a number is said
/// ahead, a second at 60 a second. Every one that comes out wrong later
/// doubles it.
const ENOUGH: u32 = 60;

/// Longer than showing a picture takes a slow processor. Where it takes
/// longer it waits for the screen, and the game is to wait with it, or its
/// pictures get older on their way.
const PACED: Duration = Duration::from_millis(3);

/// What the next frame does about its number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    /// Every picture is shown, so the chain knows.
    Ask,
    /// This is the one.
    Is(u32),
    /// The picture before has to be shown first.
    Wait,
}

/// What a picture that was shown had to tell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum News {
    Nothing,
    /// From now on numbers are said ahead.
    Trusted,
    /// The chain did not go round, after so many that were right.
    Wrong,
}

/// How a swap chain goes round.
#[derive(Clone, Copy, Debug)]
pub struct Round {
    /// How many pictures the chain has, and the number it told last, which is
    /// that of the first picture that waits, or of the one being drawn.
    pictures: u32,
    told: Option<u32>,
    /// How many pictures are still to be shown.
    waiting: u32,
    /// How many in a row came out right, and how many have to.
    right: u32,
    enough: u32,
    paced: bool,
}

impl Round {
    pub(super) const fn new() -> Round {
        Round {
            pictures: 0,
            told: None,
            waiting: 0,
            right: 0,
            enough: ENOUGH,
            paced: false,
        }
    }

    /// Another chain takes the place of the one before, whose pictures are
    /// all shown, and nobody knows yet how it goes round.
    pub fn begin(&mut self) {
        *self = Round {
            told: self.told,
            ..Round::new()
        };
    }

    pub fn next(&self) -> Next {
        match self.waiting {
            0 => Next::Ask,
            1 if self.trusted() && !self.paced => self.behind().map_or(Next::Wait, Next::Is),
            _ => Next::Wait,
        }
    }

    /// The chain itself told the number of the picture that is drawn now.
    pub fn asked(&mut self, number: u32) {
        if self.waiting == 0 {
            self.told = Some(number);
        }
    }

    /// A picture is on its way to be shown.
    pub fn handed(&mut self) {
        self.waiting = self.waiting.saturating_add(1);
    }

    /// The first picture that waited was shown.
    pub fn shown(&mut self, shown: &Shown) -> News {
        let was_trusted = self.trusted();
        let same_chain = self.pictures == shown.pictures;
        let as_said = same_chain && self.behind() == Some(shown.next);
        self.waiting = self.waiting.saturating_sub(1);
        self.paced = shown.took > PACED;
        self.pictures = shown.pictures;
        self.told = Some(shown.next);
        self.right = if as_said {
            self.right.saturating_add(1)
        } else {
            0
        };
        if was_trusted && same_chain && !as_said {
            self.enough = self.enough.saturating_mul(2);
            News::Wrong
        } else if self.trusted() && !was_trusted {
            News::Trusted
        } else {
            News::Nothing
        }
    }

    fn trusted(&self) -> bool {
        self.right >= self.enough
    }

    /// The number behind the one the chain told last. With one picture alone
    /// it would be the one still to be shown.
    fn behind(&self) -> Option<u32> {
        let told = self.told.filter(|&told| told < self.pictures)?;
        let behind = told.checked_add(1)?.checked_rem(self.pictures)?;
        (self.pictures > 1).then_some(behind)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const QUICK: Duration = Duration::from_micros(600);

    /// A chain and the game that draws into it.
    struct Chain {
        round: Round,
        pictures: u32,
        now: u32,
    }

    impl Chain {
        fn new(pictures: u32) -> Chain {
            Chain {
                round: Round::new(),
                pictures,
                now: 0,
            }
        }

        /// The number a frame gets as it starts, as the game asks for it.
        fn start(&mut self) -> u32 {
            match self.round.next() {
                Next::Is(number) => number,
                Next::Ask => {
                    self.round.asked(self.now);
                    self.now
                }
                Next::Wait => panic!("nobody shows a picture here"),
            }
        }

        fn show(&mut self, took: Duration) -> News {
            self.show_and_go_to((self.now + 1) % self.pictures, took)
        }

        fn show_and_go_to(&mut self, next: u32, took: Duration) -> News {
            self.now = next;
            self.round.shown(&Shown {
                took,
                next,
                pictures: self.pictures,
            })
        }

        /// So many whole frames, each shown before the next one starts.
        /// Answers what came of the last.
        fn frames(&mut self, many: u32) -> News {
            let mut news = News::Nothing;
            for _ in 0..many {
                assert_eq!(self.start(), self.now);
                self.round.handed();
                news = self.show(QUICK);
            }
            news
        }

        /// One that went round for a while. The first frame only tells how
        /// many pictures there are.
        fn trusted(pictures: u32) -> Chain {
            let mut chain = Chain::new(pictures);
            assert_eq!(chain.frames(1), News::Nothing);
            assert_eq!(chain.frames(ENOUGH - 1), News::Nothing);
            assert_eq!(chain.frames(1), News::Trusted);
            chain
        }
    }

    #[test]
    fn a_number_is_said_ahead_once_sixty_were_right() {
        let mut chain = Chain::new(3);
        chain.frames(ENOUGH);
        chain.round.handed();
        assert_eq!(chain.round.next(), Next::Wait);
        assert_eq!(chain.show(QUICK), News::Trusted);
        for _ in 0..7 {
            let next = (chain.now + 1) % 3;
            chain.round.handed();
            assert_eq!(chain.round.next(), Next::Is(next));
            // it is the same however often the game asks, before and after the picture is shown
            assert_eq!(chain.start(), next);
            assert_eq!(chain.show(QUICK), News::Nothing);
            assert_eq!(chain.round.next(), Next::Ask);
            assert_eq!(chain.start(), next);
        }
    }

    #[test]
    fn no_more_than_one_picture_is_ever_ahead() {
        let mut chain = Chain::trusted(3);
        chain.round.handed();
        chain.round.handed();
        assert_eq!(chain.round.next(), Next::Wait);
        chain.show(QUICK);
        assert_eq!(chain.round.next(), Next::Is((chain.now + 1) % 3));
    }

    #[test]
    fn a_wrong_one_has_twice_as_many_to_make_up_for_it() {
        let mut chain = Chain::trusted(2);
        for enough in [2 * ENOUGH, 4 * ENOUGH] {
            chain.round.handed();
            let again = chain.now;
            assert_eq!(chain.show_and_go_to(again, QUICK), News::Wrong);
            chain.round.handed();
            assert_eq!(chain.round.next(), Next::Wait);
            chain.show(QUICK);
            assert_eq!(chain.frames(enough - 2), News::Nothing);
            assert_eq!(chain.frames(1), News::Trusted);
        }
    }

    #[test]
    fn a_wrong_one_before_that_only_begins_the_count_anew() {
        let mut chain = Chain::new(2);
        chain.frames(ENOUGH);
        chain.round.handed();
        let again = chain.now;
        assert_eq!(chain.show_and_go_to(again, QUICK), News::Nothing);
        assert_eq!(chain.frames(ENOUGH - 1), News::Nothing);
        assert_eq!(chain.frames(1), News::Trusted);
    }

    #[test]
    fn a_frame_waits_where_the_screen_paces_the_game() {
        let mut chain = Chain::trusted(3);
        chain.round.handed();
        assert_eq!(chain.show(PACED + Duration::from_nanos(1)), News::Nothing);
        chain.round.handed();
        assert_eq!(chain.round.next(), Next::Wait);
        chain.show(PACED);
        chain.round.handed();
        assert_eq!(chain.round.next(), Next::Is((chain.now + 1) % 3));
    }

    #[test]
    fn a_chain_that_begins_anew_is_asked_where_it_stands() {
        // the resolution changes between two frames, with every picture shown
        let mut chain = Chain::trusted(3);
        chain.frames(1);
        assert_ne!(chain.now, 0);
        chain.now = 0;
        assert_eq!(chain.start(), 0);
        chain.round.handed();
        assert_eq!(chain.round.next(), Next::Is(1));
        assert_eq!(chain.show(QUICK), News::Nothing);
        assert_eq!(chain.start(), 1);
        // a number it told while a picture waits is of no use
        chain.round.handed();
        chain.round.asked(0);
        assert_eq!(chain.round.next(), Next::Is(2));
    }

    #[test]
    fn another_number_of_pictures_is_learned_anew() {
        let mut chain = Chain::trusted(2);
        chain.pictures = 3;
        assert_eq!(chain.start(), chain.now);
        chain.round.handed();
        assert_eq!(chain.show(QUICK), News::Nothing);
        chain.round.handed();
        assert_eq!(chain.round.next(), Next::Wait);
        chain.show(QUICK);
        assert_eq!(chain.frames(ENOUGH - 2), News::Nothing);
        assert_eq!(chain.frames(1), News::Trusted);
    }

    #[test]
    fn another_chain_has_to_go_round_for_a_while_too() {
        let mut chain = Chain::trusted(3);
        // it was asked for its first number before the end of its first frame
        chain.now = 0;
        assert_eq!(chain.start(), 0);
        chain.round.begin();
        chain.round.handed();
        assert_eq!(chain.round.next(), Next::Wait);
        assert_eq!(chain.show(QUICK), News::Nothing);
        assert_eq!(chain.frames(ENOUGH - 1), News::Nothing);
        assert_eq!(chain.frames(1), News::Trusted);
    }

    #[test]
    fn a_chain_with_one_picture_or_none_is_never_said_ahead() {
        for pictures in [1, 0] {
            let mut round = Round::new();
            round.asked(0);
            for _ in 0..2 * ENOUGH {
                round.handed();
                assert_eq!(round.next(), Next::Wait);
                let shown = Shown {
                    took: QUICK,
                    next: 0,
                    pictures,
                };
                assert_eq!(round.shown(&shown), News::Nothing);
            }
        }
    }
}
