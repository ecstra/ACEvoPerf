//! What a piece of a shadow picture's pass tells its list besides the game's
//! own draws. What stands still goes into the mod's picture, what moves into
//! the game's, and behind the last draw both are put together.

/// Where the list draws into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Into {
    /// The game has not said it yet.
    Nowhere,
    Game,
    Own,
}

/// What the mod tells the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    /// The mod's picture is written from here on, and starts empty.
    Open,
    /// The next draws go into the mod's picture, or into the game's.
    IntoOwn,
    IntoGame,
    /// The mod's picture is no longer written, and what is nearer to the sun
    /// in it goes into the game's.
    Close,
    /// The same with a picture that was not written in this frame.
    Together,
}

/// What becomes of a draw whose number the card works out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Counted {
    /// The kept picture has it.
    LeftOut,
    /// The game draws it, after this step where there is one.
    Drawn(Option<Step>),
}

/// A piece of a pass on its way into a list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Part {
    /// Whether the picture is drawn anew in this frame.
    anew: bool,
    first: bool,
    last: bool,
    into: Into,
}

impl Part {
    pub(crate) fn new(anew: bool, first: bool, last: bool) -> Part {
        Part {
            anew,
            first,
            last,
            into: Into::Nowhere,
        }
    }

    /// The game has told the list to draw into its own picture.
    pub(crate) fn targets(&mut self) -> Option<Step> {
        self.into = Into::Game;
        (self.anew && self.first).then_some(Step::Open)
    }

    /// A draw of something that stands still comes.
    pub(crate) fn counted(&mut self) -> Counted {
        match (self.into, self.anew) {
            (Into::Nowhere, _) | (Into::Own, true) => Counted::Drawn(None),
            (Into::Game | Into::Own, false) => Counted::LeftOut,
            (Into::Game, true) => {
                self.into = Into::Own;
                Counted::Drawn(Some(Step::IntoOwn))
            }
        }
    }

    /// A draw of something that moves comes.
    pub(crate) fn single(&mut self) -> Option<Step> {
        if self.into != Into::Own {
            return None;
        }
        self.into = Into::Game;
        Some(Step::IntoGame)
    }

    /// Every draw of the piece is in the list.
    pub(crate) fn ends(&mut self) -> Option<Step> {
        let step = if self.anew {
            Step::Close
        } else {
            Step::Together
        };
        let told = self.last && self.into != Into::Nowhere;
        self.into = Into::Nowhere;
        told.then_some(step)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_drawn_anew_goes_into_the_mod_s_but_for_what_moves() {
        let mut part = Part::new(true, true, true);
        assert_eq!(part.targets(), Some(Step::Open));
        assert_eq!(part.single(), None);
        assert_eq!(part.counted(), Counted::Drawn(Some(Step::IntoOwn)));
        assert_eq!(part.counted(), Counted::Drawn(None));
        assert_eq!(part.single(), Some(Step::IntoGame));
        assert_eq!(part.single(), None);
        assert_eq!(part.counted(), Counted::Drawn(Some(Step::IntoOwn)));
        assert_eq!(part.ends(), Some(Step::Close));
        // the list may be told its end twice
        assert_eq!(part.ends(), None);
    }

    #[test]
    fn a_kept_picture_leaves_out_what_stands_still() {
        let mut part = Part::new(false, true, true);
        assert_eq!(part.targets(), None);
        assert_eq!(part.counted(), Counted::LeftOut);
        assert_eq!(part.single(), None);
        assert_eq!(part.counted(), Counted::LeftOut);
        assert_eq!(part.ends(), Some(Step::Together));
    }

    #[test]
    fn only_the_first_piece_empties_the_picture_and_the_last_puts_it_together() {
        // of a pass in three pieces, each in a list of its own
        for (anew, end) in [(true, Step::Close), (false, Step::Together)] {
            let open = anew.then_some(Step::Open);
            for (first, last) in [(true, false), (false, false), (false, true)] {
                let mut part = Part::new(anew, first, last);
                assert_eq!(part.targets(), open.filter(|_| first));
                assert_eq!(part.ends(), last.then_some(end));
            }
        }
    }

    #[test]
    fn a_list_that_was_told_no_targets_is_the_game_s() {
        for anew in [false, true] {
            let mut part = Part::new(anew, true, true);
            assert_eq!(part.counted(), Counted::Drawn(None));
            assert_eq!(part.single(), None);
            assert_eq!(part.ends(), None);
        }
    }
}
