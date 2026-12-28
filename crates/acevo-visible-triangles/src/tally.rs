//! What the check did in a session, and what it says about it in the log.

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

use acevo_hook::visible_triangles::{Rest, Totals, View};

/// The counts of a session, which the game's own threads add to. Each view of
/// a frame, an eye's or a screen's, counts as a frame of its own.
#[derive(Debug, Default)]
pub struct Tally {
    /// The ways a view was drawn so far, a bit each.
    ways: AtomicU64,
    frames: AtomicU64,
    looked_at: AtomicU64,
    guessed: AtomicU64,
    added: AtomicU64,
    /// The frames of which some draws went back to the game for want of room,
    /// how many draws did, and the most words of corners and of notes and the
    /// most commands a frame asked for.
    short: AtomicU64,
    sent_back: AtomicU64,
    most_words: AtomicU32,
    most_masks: AtomicU32,
    most_commands: AtomicU32,
    /// The draws of the main pass that found none before them to go by.
    alone: AtomicU64,
    /// The draws of things that stand once, and the most in a frame.
    once: AtomicU64,
    most_once: AtomicU32,
    /// All draws of the depth passes, and the ones whose triangles have boxes.
    draws: AtomicU64,
    boxed: AtomicU64,
    /// The frames the check rested for, by why.
    other_kind: AtomicU64,
    outside: AtomicU64,
    /// The depth passes it had no part in, since they had no list of their
    /// own.
    shared_list: AtomicU64,
}

impl Tally {
    /// Takes note of a view the check has a part in. Answers a line for the
    /// log the first time one is drawn this way.
    pub fn draws(&self, view: &View) -> Option<String> {
        let kind = view.samples.checked_ilog2()? * 2 + u32::from(view.both_eyes);
        let number = u32::try_from(view.number).ok()?;
        let way = 1_u64.checked_shl(kind * 4 + number)?;
        if self.ways.fetch_or(way, Ordering::Relaxed) & way != 0 {
            return None;
        }
        let [wide, high] = view.size;
        let samples = match view.samples {
            1 => String::new(),
            several => format!(" and {several} samples a pixel"),
        };
        let eyes = if view.both_eyes {
            ", which are both eyes at once"
        } else {
            ""
        };
        Some(format!(
            "view {} of a frame is drawn without its hidden triangles, with {wide} by {high} pixels{samples}{eyes}",
            number + 1
        ))
    }

    /// Counts a frame the check had a part in.
    pub fn add(&self, totals: &Totals) {
        let add = |count: &AtomicU64, more: u32| {
            count.fetch_add(u64::from(more), Ordering::Relaxed);
        };
        add(&self.frames, 1);
        add(&self.looked_at, totals.looked_at);
        add(&self.guessed, totals.guessed);
        add(&self.added, totals.added);
        add(&self.short, u32::from(totals.sent_back > 0));
        add(&self.sent_back, totals.sent_back);
        add(&self.alone, totals.alone);
        add(&self.once, totals.once);
        add(&self.draws, totals.draws);
        add(&self.boxed, totals.boxed);
        self.most_once.fetch_max(totals.once, Ordering::Relaxed);
        self.most_words.fetch_max(totals.words, Ordering::Relaxed);
        self.most_masks.fetch_max(totals.masks, Ordering::Relaxed);
        self.most_commands
            .fetch_max(totals.commands, Ordering::Relaxed);
    }

    /// Counts a frame the check stays out of. Answers a line for the log the
    /// first time for each reason.
    pub fn rests(&self, rest: Rest) -> Option<&'static str> {
        let (count, why) = match rest {
            Rest::OtherKind => (
                &self.other_kind,
                "the game's depth is of a kind the check cannot read, so it draws hidden triangles too",
            ),
            Rest::Outside => (
                &self.outside,
                "a view of the game's does not lie in its depth, so it draws hidden triangles too",
            ),
            Rest::SharedList => (
                &self.shared_list,
                "a depth pass of the game's has no list of its own, so it draws hidden triangles too",
            ),
        };
        (count.fetch_add(1, Ordering::Relaxed) == 0).then_some(why)
    }

    /// The line on houses and all else that stands once, for the end of the
    /// log, or none where no frame was checked.
    pub fn summary_of_houses(&self) -> Option<String> {
        let of = |count: &AtomicU64| count.load(Ordering::Relaxed);
        let each = of(&self.once).checked_div(of(&self.frames))?;
        Some(format!(
            "{each} parts of houses and other things that stand once were checked in a frame, {} at most",
            self.most_once.load(Ordering::Relaxed),
        ))
    }

    /// The line on the draws whose triangles have boxes, for the end of the
    /// log, or none where no frame was checked.
    pub fn summary_of_boxes(&self) -> Option<String> {
        let each = |count: &AtomicU64| {
            let frames = self.frames.load(Ordering::Relaxed);
            count.load(Ordering::Relaxed).checked_div(frames)
        };
        Some(format!(
            "{} of {} draws checked in a frame had boxes around their triangles",
            each(&self.boxed)?,
            each(&self.draws)?,
        ))
    }

    /// The line for the end of the log.
    pub fn summary(&self) -> String {
        let of = |count: &AtomicU64| count.load(Ordering::Relaxed);
        let frames = of(&self.frames);
        let rested = format!(
            "the check rested for {}, and {} depth passes had no list of their own",
            of(&self.other_kind) + of(&self.outside),
            of(&self.shared_list),
        );
        if frames == 0 {
            return format!("no frame was checked, {rested}");
        }
        let looked_at = of(&self.looked_at);
        let in_100 = |count: u64| (count * 100).checked_div(looked_at).unwrap_or_default();
        let (guessed, added) = (of(&self.guessed), of(&self.added));
        let left_out = looked_at.saturating_sub(guessed + added);
        format!(
            "in {frames} frames the card looked at {} triangles each, of which the guess drew {} in 100, the second look added {} and {} were never drawn, {} draws in {} frames had no room and were drawn whole, {} of the main pass had none before them to go by, a frame asked for {} words of corners, {} of notes and {} commands at most, {rested}",
            looked_at / frames,
            in_100(guessed),
            in_100(added),
            in_100(left_out),
            of(&self.sent_back),
            of(&self.short),
            of(&self.alone),
            self.most_words.load(Ordering::Relaxed),
            self.most_masks.load(Ordering::Relaxed),
            self.most_commands.load(Ordering::Relaxed),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: Totals = Totals {
        looked_at: 1_000,
        guessed: 250,
        added: 50,
        sent_back: 0,
        alone: 0,
        words: 400,
        masks: 32,
        commands: 192,
        draws: 300,
        once: 40,
        boxed: 280,
        undone: false,
    };

    #[test]
    fn the_draws_with_boxes_are_told_against_all_of_a_frame() {
        let tally = Tally::default();
        assert_eq!(tally.summary_of_boxes(), None);
        tally.add(&FRAME);
        let none = Totals { boxed: 0, ..FRAME };
        tally.add(&none);
        let more = Totals {
            draws: 900,
            boxed: 800,
            ..FRAME
        };
        tally.add(&more);
        assert_eq!(
            tally.summary_of_boxes().unwrap(),
            "360 of 500 draws checked in a frame had boxes around their triangles"
        );
    }

    #[test]
    fn the_houses_of_a_frame_are_told_by_themselves() {
        let tally = Tally::default();
        assert_eq!(tally.summary_of_houses(), None);
        tally.add(&FRAME);
        let city = Totals { once: 161, ..FRAME };
        tally.add(&city);
        tally.add(&FRAME);
        assert_eq!(
            tally.summary_of_houses().unwrap(),
            "80 parts of houses and other things that stand once were checked in a frame, 161 at most"
        );
    }

    #[test]
    fn each_way_a_view_is_drawn_is_told_once() {
        let tally = Tally::default();
        let screen = View {
            size: [1443, 812],
            fills: true,
            samples: 1,
            ..View::default()
        };
        let eyes = View {
            number: 2,
            size: [4000, 2000],
            samples: 4,
            both_eyes: true,
            ..screen
        };
        assert_eq!(
            tally.draws(&screen).unwrap(),
            "view 1 of a frame is drawn without its hidden triangles, with 1443 by 812 pixels"
        );
        assert_eq!(
            tally.draws(&eyes).unwrap(),
            "view 3 of a frame is drawn without its hidden triangles, with 4000 by 2000 pixels and 4 samples a pixel, which are both eyes at once"
        );
        // another size is no other way
        let larger = View {
            size: [2560, 1440],
            ..screen
        };
        for view in [screen, eyes, larger] {
            assert_eq!(tally.draws(&view), None);
        }
        // and every other way is one of its own
        let mut told = 2;
        for number in 0..4 {
            for samples in [1, 2, 4, 8] {
                for both_eyes in [false, true] {
                    let view = View {
                        number,
                        samples,
                        both_eyes,
                        ..screen
                    };
                    told += usize::from(tally.draws(&view).is_some());
                    assert_eq!(tally.draws(&view), None);
                }
            }
        }
        assert_eq!(told, 32);
    }

    #[test]
    fn the_summary_says_what_was_drawn_and_what_had_no_room() {
        let tally = Tally::default();
        tally.add(&FRAME);
        let large = Totals {
            looked_at: 3_000,
            guessed: 750,
            added: 150,
            sent_back: 5,
            alone: 7,
            words: 900,
            masks: 96,
            commands: 384,
            ..FRAME
        };
        tally.add(&large);
        tally.add(&FRAME);
        assert_eq!(
            tally.summary(),
            "in 3 frames the card looked at 1666 triangles each, of which the guess drew 25 in 100, the second look added 5 and 70 were never drawn, 5 draws in 1 frames had no room and were drawn whole, 7 of the main pass had none before them to go by, a frame asked for 900 words of corners, 96 of notes and 384 commands at most, the check rested for 0, and 0 depth passes had no list of their own"
        );
    }

    #[test]
    fn a_rest_is_told_once_for_each_reason_and_counts_no_triangles() {
        let tally = Tally::default();
        let reasons = [
            (Rest::OtherKind, "cannot read", 2),
            (Rest::Outside, "does not lie in", 5),
            (Rest::SharedList, "no list of its own", 3),
        ];
        for (reason, words, again) in reasons {
            let told = tally.rests(reason).unwrap();
            assert!(told.contains(words), "{told}");
            for _ in 0..again {
                assert_eq!(tally.rests(reason), None);
            }
        }
        assert_eq!(
            tally.summary(),
            "no frame was checked, the check rested for 9, and 4 depth passes had no list of their own"
        );
        tally.add(&FRAME);
        let summary = tally.summary();
        assert!(summary.starts_with("in 1 frames the card looked at 1000 triangles each"));
        assert!(
            summary.ends_with("rested for 9, and 4 depth passes had no list of their own"),
            "{summary}"
        );
    }

    #[test]
    fn a_frame_with_nothing_to_look_at_is_no_division_by_nought() {
        let tally = Tally::default();
        tally.add(&Totals::default());
        assert!(tally.summary().contains("the guess drew 0 in 100"));
    }
}
