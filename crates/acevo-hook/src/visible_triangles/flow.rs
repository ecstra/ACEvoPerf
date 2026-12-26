//! Follows a frame from the first list its passes are recorded into until all
//! of its lists go to the card together, where the check's own go among them.
//!
//! Nothing is drawn from the check's lists before one frame was followed the
//! whole way. A frame whose lists went past the mod would draw what a frame
//! before left there.

/// How many ends of a frame one may see before its lists count as thrown
/// away.
const LONGEST: u32 = 3;

/// The passes of a frame the check has a part in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Part {
    /// The depth of what stands still, and of what moves.
    Still,
    Moving,
    Main,
}

impl Part {
    /// The pass of the game's own kind, if it is one of them.
    pub(super) fn of(kind: u32) -> Option<Part> {
        match kind {
            0 => Some(Part::Still),
            1 => Some(Part::Moving),
            10 => Some(Part::Main),
            _ => None,
        }
    }

    pub(super) fn is_depth(self) -> bool {
        match self {
            Part::Still | Part::Moving => true,
            Part::Main => false,
        }
    }
}

/// What all passes of one view of a frame draw into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Target {
    /// The number of the view.
    pub(super) view: usize,
    /// The texture its depth lies in, which other views may share.
    pub(super) texture: usize,
}

/// One view of a frame that is being recorded.
#[derive(Debug)]
struct Open<F> {
    target: Target,
    /// Each of its passes with the card's address of the pass's values, which
    /// no other pass that is on its way has.
    passes: Vec<(Part, u64)>,
    /// The lists of its depth passes and of its main one.
    depth: Vec<usize>,
    main: Vec<usize>,
    /// What the check keeps for it, or none where the game draws all of it.
    frame: Option<F>,
    ends: u32,
}

impl<F> Open<F> {
    fn has(&self, part: Part, values: u64) -> bool {
        self.passes.contains(&(part, values))
    }

    fn lacks(&self, part: Part) -> bool {
        self.passes.iter().all(|(own, _)| *own != part)
    }

    fn lists(&self) -> impl Iterator<Item = &usize> {
        self.depth.iter().chain(&self.main)
    }

    /// Where the frame's lists stand among the ones that go, or none where
    /// one of them is missing or the main pass goes before the depth.
    fn places(&self, lists: &[usize]) -> Option<Places> {
        let place = |own: &usize| lists.iter().position(|list| list == own);
        let all = |own: &[usize]| own.iter().map(place).collect::<Option<Vec<_>>>();
        let (depth, main) = (all(&self.depth)?, all(&self.main)?);
        let behind_depth = depth.iter().max().map(|last| last + 1);
        let main = main.into_iter().min().or(behind_depth)?;
        let behind_depth = behind_depth.unwrap_or(main);
        let first = depth.into_iter().min().unwrap_or(main);
        (behind_depth <= main).then_some(Places {
            first,
            behind_depth,
            main,
        })
    }
}

/// The frames on their way.
#[derive(Debug)]
pub(super) struct Flow<F> {
    open: Vec<Open<F>>,
    /// Whether all lists of a frame were seen going to the card.
    proven: bool,
}

/// Before which of the lists that go the check's own have a place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Places {
    /// The first list of the frame's.
    pub(super) first: usize,
    /// The one behind the last of its depth passes.
    pub(super) behind_depth: usize,
    /// The first one of its main pass.
    pub(super) main: usize,
}

/// A frame whose lists go to the card.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Going<F> {
    pub(super) frame: F,
    /// None where its lists do not all go at once and in order, which the
    /// check has no answer for.
    pub(super) places: Option<Places>,
}

impl<F> Flow<F> {
    pub(super) const fn new() -> Flow<F> {
        Flow {
            open: Vec::new(),
            proven: false,
        }
    }

    /// A stretch of the pass is recorded into `list`. The first one of a
    /// frame has `start` make what the check keeps for the frame, and all of
    /// them get it.
    ///
    /// Nothing says which frame a pass is of. The game ends each frame before
    /// it records the next, so a new pass is of the frame that has none of
    /// its kind yet and draws into the same target. Each view of a frame is
    /// followed as if it were a frame of its own.
    pub(super) fn stretch(
        &mut self,
        part: Part,
        (values, target): (u64, Target),
        list: usize,
        start: impl FnOnce() -> Option<F>,
    ) -> Option<&mut F> {
        // an address is used again some frames later, so one that has ended is no match
        let find = |joins: &dyn Fn(&Open<F>) -> bool| {
            let mut open = self.open.iter();
            open.position(|open| open.ends == 0 && joins(open))
        };
        let own = find(&|open| open.has(part, values))
            .or_else(|| find(&|open| open.lacks(part) && open.target == target));
        // a list holds one recording, so an older pass that had it is gone
        for (number, open) in self.open.iter_mut().enumerate() {
            if own != Some(number) {
                open.depth.retain(|own| *own != list);
                open.main.retain(|own| *own != list);
            }
        }
        let own = own.unwrap_or_else(|| {
            self.open.push(Open {
                target,
                passes: Vec::new(),
                depth: Vec::new(),
                main: Vec::new(),
                frame: if self.proven { start() } else { None },
                ends: 0,
            });
            self.open.len() - 1
        });
        let open = self.open.get_mut(own)?;
        if !open.has(part, values) {
            open.passes.push((part, values));
        }
        if !open.lists().any(|own| *own == list) {
            let lists = if part.is_depth() {
                &mut open.depth
            } else {
                &mut open.main
            };
            lists.push(list);
        }
        open.frame.as_mut()
    }

    /// Whether the frame that is being recorded draws from the check's lists
    /// for this view already. There is one set of them for each, and nothing
    /// says which of two pictures with the same number would go first.
    pub(super) fn is_taken(&self, view: usize) -> bool {
        self.open
            .iter()
            .any(|open| open.ends == 0 && open.target.view == view && open.frame.is_some())
    }

    /// These lists go to the card, in this order. Answers the frames of
    /// theirs that draw from the check's lists.
    pub(super) fn submit(&mut self, lists: &[usize]) -> Vec<Going<F>> {
        let goes = |open: &mut Open<F>| open.lists().any(|own| lists.contains(own));
        let gone: Vec<Open<F>> = self.open.extract_if(.., goes).collect();
        let mut going = Vec::new();
        for open in gone {
            let places = open.places(lists);
            let whole = !open.depth.is_empty() && !open.main.is_empty();
            self.proven |= whole && places.is_some();
            going.extend(open.frame.map(|frame| Going { frame, places }));
        }
        going
    }

    /// A frame ends. Answers what was kept for frames that never went.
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
    use super::Part::{Main, Moving, Still};
    use super::*;

    type Named = Flow<&'static str>;

    /// Records a frame with its passes' values and lists, and answers what
    /// the last stretch got.
    fn record(
        flow: &mut Named,
        name: &'static str,
        stretches: &[(Part, u64, usize)],
    ) -> Option<&'static str> {
        let mut got = None;
        for &(part, values, list) in stretches {
            let pass = (values, TEXTURE);
            got = flow.stretch(part, pass, list, || Some(name)).copied();
        }
        got
    }

    /// What is drawn into, where nothing else is said.
    const TEXTURE: Target = Target {
        view: 0,
        texture: 0x700,
    };

    /// A flow that has seen one frame go.
    fn proven() -> Named {
        let mut flow = Flow::new();
        record(&mut flow, "never made", &[(Still, 1, 10), (Main, 2, 11)]);
        assert_eq!(flow.submit(&[10, 11]), []);
        flow
    }

    fn going(
        frame: &'static str,
        first: usize,
        behind_depth: usize,
        main: usize,
    ) -> Going<&'static str> {
        let places = Some(Places {
            first,
            behind_depth,
            main,
        });
        Going { frame, places }
    }

    #[test]
    fn the_passes_the_check_has_a_part_in() {
        let own = [0, 1, 2, 3, 4, 6, 7, 9, 10, 11, 17].map(Part::of);
        let none = None;
        let expected = [
            Some(Still),
            Some(Moving),
            none,
            none,
            none,
            none,
            none,
            none,
            Some(Main),
            none,
            none,
        ];
        assert_eq!(own, expected);
        assert_eq!(
            [Still, Moving, Main].map(Part::is_depth),
            [true, true, false]
        );
    }

    #[test]
    fn the_first_frame_is_only_followed() {
        let mut flow = Flow::new();
        let stretches = [(Still, 1, 20), (Moving, 2, 21), (Main, 3, 22)];
        assert_eq!(record(&mut flow, "first", &stretches), None);
        assert_eq!(flow.submit(&[8, 20, 9, 21, 22]), []);
        assert_eq!(
            record(&mut flow, "second", &[(Still, 4, 20)]),
            Some("second")
        );
    }

    #[test]
    fn lists_that_go_past_the_mod_or_apart_keep_the_check_off() {
        for calls in [&[&[77][..]][..], &[&[20], &[21]], &[&[21, 20]], &[&[20]]] {
            let mut flow = Flow::new();
            for pass in 1..20 {
                let stretches = [(Still, pass, 20), (Main, 100 + pass, 21)];
                assert_eq!(record(&mut flow, "made", &stretches), None, "{calls:?}");
                for lists in calls {
                    assert_eq!(flow.submit(lists), []);
                }
                flow.frame_ends();
            }
        }
    }

    #[test]
    fn a_frame_with_one_kind_of_pass_proves_nothing() {
        for part in [Still, Moving, Main] {
            let mut flow = Flow::new();
            record(&mut flow, "made", &[(part, 1, 20)]);
            assert_eq!(flow.submit(&[20]), []);
            assert_eq!(record(&mut flow, "made", &[(part, 2, 20)]), None);
        }
    }

    #[test]
    fn all_stretches_of_a_frame_share_what_the_first_one_made() {
        let mut flow = proven();
        assert_eq!(record(&mut flow, "made", &[(Main, 5, 30)]), Some("made"));
        for (part, values, list) in [
            (Still, 6, 20),
            (Still, 6, 21),
            (Moving, 7, 22),
            (Main, 5, 31),
        ] {
            let pass = (values, TEXTURE);
            let again = flow.stretch(part, pass, list, || panic!("made twice"));
            assert_eq!(again.copied(), Some("made"));
        }
        // whichever of its lists stands first or last, the check's have their place
        let lists = [3, 21, 4, 20, 22, 5, 31, 30, 6];
        assert_eq!(flow.submit(&lists), [going("made", 1, 5, 6)]);
        // and once is enough
        assert_eq!(flow.submit(&lists), []);
    }

    #[test]
    fn what_is_kept_for_a_frame_can_be_changed_by_a_later_pass() {
        let mut flow = proven();
        record(&mut flow, "still", &[(Still, 5, 20)]);
        let moving = flow.stretch(Moving, (6, TEXTURE), 21, || None);
        *moving.unwrap() = "moving";
        record(&mut flow, "main", &[(Main, 7, 22)]);
        let lists = [20, 21, 22];
        assert_eq!(flow.submit(&lists), [going("moving", 0, 2, 2)]);
    }

    #[test]
    fn a_frame_without_one_of_its_passes_has_its_places_still() {
        let mut flow = proven();
        record(&mut flow, "no main", &[(Still, 5, 20), (Moving, 6, 21)]);
        assert_eq!(flow.submit(&[1, 20, 21, 2]), [going("no main", 1, 3, 3)]);
        record(&mut flow, "no depth", &[(Main, 7, 22)]);
        assert_eq!(flow.submit(&[1, 2, 22]), [going("no depth", 2, 2, 2)]);
    }

    #[test]
    fn a_frame_whose_lists_go_apart_or_out_of_order_has_no_places() {
        for lists in [&[20, 21][..], &[22], &[22, 20, 21], &[20, 22, 21]] {
            let mut flow = proven();
            let stretches = [(Still, 5, 20), (Moving, 6, 21), (Main, 7, 22)];
            record(&mut flow, "torn", &stretches);
            let torn = Going {
                frame: "torn",
                places: None,
            };
            assert_eq!(flow.submit(lists), [torn], "{lists:?}");
        }
    }

    #[test]
    fn a_frame_with_nothing_kept_stays_the_game_s_own() {
        let mut flow = proven();
        let own = flow.stretch(Still, (5, TEXTURE), 20, || None);
        assert!(own.is_none());
        assert_eq!(record(&mut flow, "too late", &[(Main, 6, 21)]), None);
        assert_eq!(flow.submit(&[20, 21]), []);
    }

    #[test]
    fn a_second_view_in_a_frame_is_another_one() {
        let mut flow = proven();
        record(&mut flow, "left", &[(Still, 5, 20), (Main, 6, 21)]);
        record(&mut flow, "right", &[(Still, 7, 30), (Main, 8, 31)]);
        let both = flow.submit(&[20, 21, 30, 31]);
        assert_eq!(both, [going("left", 0, 1, 1), going("right", 2, 3, 3)]);
    }

    #[test]
    fn the_views_of_a_frame_share_a_texture_and_nothing_else() {
        let mut flow = proven();
        let of = |view| Target { view, ..TEXTURE };
        // the depth of all views comes before the first main pass
        for (view, name) in [(0, "left"), (1, "right")] {
            for (part, values, list) in [(Still, 10, 20), (Moving, 12, 22)] {
                assert!(!flow.is_taken(view) || part == Moving);
                let pass = (values + view as u64, of(view));
                let own = flow.stretch(part, pass, list + view, || Some(name));
                assert_eq!(own.copied(), Some(name));
            }
            assert!(flow.is_taken(view));
        }
        assert!(!flow.is_taken(2));
        for (view, name) in [(1, "right"), (0, "left")] {
            let pass = (14 + view as u64, of(view));
            let own = flow.stretch(Main, pass, 24 + view, || panic!("made twice"));
            assert_eq!(own.copied(), Some(name));
        }
        let both = flow.submit(&[20, 22, 1, 21, 23, 2, 24, 25]);
        assert_eq!(both, [going("left", 0, 2, 6), going("right", 3, 5, 7)]);
        assert!(!flow.is_taken(0) && !flow.is_taken(1));
    }

    #[test]
    fn a_pass_with_a_depth_of_its_own_is_of_no_other_frame() {
        let mut flow = proven();
        let elsewhere = Target {
            texture: 0x900,
            ..TEXTURE
        };
        let other = flow.stretch(Moving, (5, elsewhere), 20, || Some("other"));
        assert_eq!(other.copied(), Some("other"));
        let own = [(Still, 6, 21), (Moving, 7, 22), (Main, 8, 23)];
        assert_eq!(record(&mut flow, "own", &own), Some("own"));
        let both = flow.submit(&[20, 21, 22, 23]);
        assert_eq!(both, [going("other", 0, 1, 1), going("own", 1, 3, 3)]);
    }

    #[test]
    fn a_pass_of_the_next_frame_never_joins_one_that_has_ended() {
        let mut flow = proven();
        record(&mut flow, "ended", &[(Still, 5, 20)]);
        flow.frame_ends();
        let next = record(&mut flow, "next", &[(Main, 6, 21)]);
        assert_eq!(next, Some("next"));
        // even where a pass has its values at the same address again
        assert_eq!(record(&mut flow, "new", &[(Still, 5, 22)]), Some("next"));
    }

    #[test]
    fn a_stretch_goes_to_the_view_that_has_its_pass_before_one_that_has_none() {
        let mut flow = proven();
        record(&mut flow, "left", &[(Still, 5, 20)]);
        record(&mut flow, "right", &[(Still, 7, 30)]);
        // which of the two a new pass is of nobody can say, so the first takes it
        assert_eq!(record(&mut flow, "", &[(Moving, 8, 31)]), Some("left"));
        assert_eq!(record(&mut flow, "", &[(Moving, 9, 32)]), Some("right"));
        assert_eq!(record(&mut flow, "", &[(Main, 10, 33)]), Some("left"));
        assert_eq!(record(&mut flow, "", &[(Main, 11, 34)]), Some("right"));
        assert_eq!(record(&mut flow, "", &[(Main, 11, 35)]), Some("right"));
        record(&mut flow, "third", &[(Main, 12, 36)]);
        assert_eq!(record(&mut flow, "", &[(Main, 11, 37)]), Some("right"));
    }

    #[test]
    fn the_check_s_lists_are_taken_until_their_frame_goes_or_ends() {
        let mut flow = proven();
        flow.stretch(Still, (5, TEXTURE), 20, || None);
        assert!(!flow.is_taken(0));
        record(&mut flow, "made", &[(Still, 6, 30)]);
        assert!(flow.is_taken(0));
        flow.submit(&[30]);
        assert!(!flow.is_taken(0));
        record(&mut flow, "made", &[(Still, 7, 30)]);
        flow.frame_ends();
        assert!(!flow.is_taken(0));
    }

    #[test]
    fn a_list_recorded_again_is_no_longer_the_older_frame_s() {
        let mut flow = proven();
        record(&mut flow, "lost", &[(Still, 5, 20), (Main, 6, 21)]);
        flow.frame_ends();
        record(&mut flow, "next", &[(Still, 7, 21), (Main, 8, 20)]);
        assert_eq!(flow.submit(&[21, 20]), [going("next", 0, 1, 1)]);
        assert_eq!(flow.submit(&[20, 21]), []);

        // and the lists nobody recorded again are still the older one's
        let older = [(Still, 5, 20), (Still, 5, 25), (Main, 6, 21), (Main, 6, 26)];
        record(&mut flow, "older", &older);
        flow.frame_ends();
        record(&mut flow, "newer", &[(Still, 7, 20), (Main, 8, 21)]);
        assert_eq!(flow.submit(&[20, 21]), [going("newer", 0, 1, 1)]);
        assert_eq!(flow.submit(&[25, 3, 26]), [going("older", 0, 1, 2)]);
    }

    #[test]
    fn a_frame_that_never_goes_is_given_back_after_three_ends() {
        let mut flow = proven();
        record(&mut flow, "lost", &[(Still, 5, 20)]);
        assert_eq!(flow.frame_ends(), [] as [&str; 0]);
        assert_eq!(flow.frame_ends(), [] as [&str; 0]);
        assert_eq!(flow.frame_ends(), ["lost"]);
        assert_eq!(flow.submit(&[20]), []);
    }
}
