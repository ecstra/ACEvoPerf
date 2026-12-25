//! Follows a frame from the first list its main pass is recorded into until
//! those lists go to the card, where the check has to go right before them.
//!
//! Nothing is drawn from the check's lists before one frame was followed the
//! whole way. A frame whose lists went past the mod would draw what a frame
//! before left there.

/// How many ends of a frame one may see before its lists count as thrown
/// away. The game may record a frame while the one before still ends.
const LONGEST: u32 = 3;

/// A main pass that is being recorded.
#[derive(Debug)]
struct Open<F> {
    /// The card's address of the pass's values, which no other pass that is
    /// on its way has.
    pass: u64,
    /// The lists it is recorded into.
    lists: Vec<usize>,
    /// What the check keeps for it, or none where the game draws all of it.
    frame: Option<F>,
    ends: u32,
}

/// The passes on their way.
#[derive(Debug)]
pub(super) struct Flow<F> {
    open: Vec<Open<F>>,
    /// Whether the lists of a frame were seen going to the card.
    proven: bool,
}

/// A frame whose lists go to the card.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Going<F> {
    /// The first list of the main pass among those that go.
    pub(super) first: usize,
    pub(super) frame: Option<F>,
}

impl<F: Clone> Flow<F> {
    pub(super) const fn new() -> Flow<F> {
        Flow {
            open: Vec::new(),
            proven: false,
        }
    }

    /// A stretch of the pass is recorded into `list`. The first one has
    /// `start` make what the check keeps for the pass, and all of them get it.
    pub(super) fn stretch(
        &mut self,
        pass: u64,
        list: usize,
        start: impl FnOnce() -> Option<F>,
    ) -> Option<F> {
        // a list holds one recording, so an older pass that had it is gone
        for open in self.open.iter_mut().filter(|open| open.pass != pass) {
            open.lists.retain(|own| *own != list);
        }
        if let Some(open) = self.open.iter_mut().find(|open| open.pass == pass) {
            if !open.lists.contains(&list) {
                open.lists.push(list);
            }
            return open.frame.clone();
        }
        let frame = if self.proven { start() } else { None };
        self.open.push(Open {
            pass,
            lists: vec![list],
            frame: frame.clone(),
            ends: 0,
        });
        frame
    }

    /// Whether a pass of the frame that is being recorded draws from the
    /// check's lists. There is one set of them, and nothing says which of two
    /// passes would go first.
    pub(super) fn is_taken(&self) -> bool {
        self.open
            .iter()
            .any(|open| open.ends == 0 && open.frame.is_some())
    }

    /// These lists go to the card, in this order. Answers one pass of theirs
    /// at a time.
    pub(super) fn submit(&mut self, lists: &[usize]) -> Option<Going<F>> {
        let (first, number) = lists.iter().enumerate().find_map(|(first, list)| {
            let own = |open: &Open<F>| open.lists.contains(list);
            self.open.iter().position(own).map(|number| (first, number))
        })?;
        self.proven = true;
        let open = self.open.remove(number);
        Some(Going {
            first,
            frame: open.frame,
        })
    }

    /// A frame ends. Answers what was kept for passes that never went.
    pub(super) fn frame_ends(&mut self) -> Vec<F> {
        for open in &mut self.open {
            open.ends += 1;
        }
        self.open
            .extract_if(.., |open| open.ends >= LONGEST)
            .filter_map(|open| open.frame)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A flow that has seen one frame go.
    fn proven() -> Flow<&'static str> {
        let mut flow = Flow::new();
        flow.stretch(1, 10, || Some("never made"));
        flow.submit(&[10]);
        flow
    }

    #[test]
    fn the_first_frame_is_only_followed() {
        let mut flow = Flow::new();
        assert_eq!(flow.stretch(1, 10, || Some("first")), None);
        assert_eq!(flow.stretch(1, 11, || Some("first")), None);
        let going = flow.submit(&[8, 9, 10, 11]);
        let expected = Going {
            first: 2,
            frame: None,
        };
        assert_eq!(going, Some(expected));
        assert_eq!(flow.stretch(2, 10, || Some("second")), Some("second"));
    }

    #[test]
    fn lists_that_go_past_the_mod_keep_the_check_off() {
        let mut flow = Flow::new();
        for pass in 1..20 {
            assert_eq!(flow.stretch(pass, 10, || Some("made")), None);
            assert_eq!(flow.submit(&[77, 78]), None);
            flow.frame_ends();
        }
    }

    #[test]
    fn all_stretches_of_a_pass_share_what_the_first_one_made() {
        let mut flow = proven();
        assert_eq!(flow.stretch(5, 20, || Some("made")), Some("made"));
        let again = flow.stretch(5, 21, || panic!("made twice"));
        assert_eq!(again, Some("made"));
        flow.stretch(5, 21, || None);
        // whichever of its lists goes first, the check goes before it
        let going = flow.submit(&[3, 21, 20]).unwrap();
        assert_eq!((going.first, going.frame), (1, Some("made")));
        // and once is enough
        assert_eq!(flow.submit(&[20]), None);
    }

    #[test]
    fn a_pass_with_no_place_stays_the_game_s_own() {
        let mut flow = proven();
        assert_eq!(flow.stretch(5, 20, || None), None);
        assert_eq!(flow.stretch(5, 21, || Some("too late")), None);
        assert_eq!(flow.submit(&[20, 21]).unwrap().frame, None);
    }

    #[test]
    fn two_passes_of_one_frame_go_each_with_its_own() {
        let mut flow = proven();
        flow.stretch(5, 20, || Some("left"));
        flow.stretch(6, 30, || Some("right"));
        let going = flow.submit(&[30, 31]).unwrap();
        assert_eq!((going.first, going.frame), (0, Some("right")));
        let going = flow.submit(&[2, 20]).unwrap();
        assert_eq!((going.first, going.frame), (1, Some("left")));
    }

    #[test]
    fn the_check_s_lists_are_taken_until_their_pass_goes_or_its_frame_ends() {
        let mut flow = proven();
        flow.stretch(5, 20, || None);
        assert!(!flow.is_taken());
        flow.stretch(6, 30, || Some("made"));
        assert!(flow.is_taken());
        flow.submit(&[30]);
        assert!(!flow.is_taken());
        flow.stretch(7, 30, || Some("made"));
        flow.frame_ends();
        assert!(!flow.is_taken());
    }

    #[test]
    fn two_passes_whose_lists_go_together_are_answered_one_by_one() {
        let mut flow = proven();
        flow.stretch(5, 20, || None);
        flow.stretch(6, 30, || Some("made"));
        let going = flow.submit(&[20, 30]).unwrap();
        assert_eq!((going.first, going.frame), (0, None));
        let going = flow.submit(&[20, 30]).unwrap();
        assert_eq!((going.first, going.frame), (1, Some("made")));
        assert_eq!(flow.submit(&[20, 30]), None);
    }

    #[test]
    fn a_list_recorded_again_is_no_longer_the_older_pass_s() {
        let mut flow = proven();
        flow.stretch(5, 20, || Some("lost"));
        flow.stretch(5, 21, || None);
        flow.frame_ends();
        flow.stretch(6, 20, || None);
        flow.stretch(6, 21, || None);
        assert_eq!(flow.submit(&[20, 21]).unwrap().frame, None);
        assert_eq!(flow.submit(&[20, 21]), None);
    }

    #[test]
    fn a_pass_that_never_goes_is_given_back_after_three_ends() {
        let mut flow = proven();
        flow.stretch(5, 20, || Some("lost"));
        assert_eq!(flow.frame_ends(), [] as [&str; 0]);
        flow.stretch(6, 20, || Some("next"));
        assert_eq!(flow.frame_ends(), [] as [&str; 0]);
        // the list both were recorded into holds the newer one
        assert_eq!(flow.submit(&[20]).unwrap().frame, Some("next"));
        assert_eq!(flow.frame_ends(), ["lost"]);
        assert_eq!(flow.submit(&[20]), None);
    }
}
