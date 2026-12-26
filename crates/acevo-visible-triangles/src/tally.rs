//! What the check did in a session, and what it says about it in the log.

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

use acevo_hook::visible_triangles::{Rest, Totals};

/// The counts of a session, which the game's own threads add to.
#[derive(Debug, Default)]
pub struct Tally {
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
    /// The frames the check rested for, by why.
    samples: AtomicU64,
    two_eyes: AtomicU64,
    other_picture: AtomicU64,
}

impl Tally {
    /// Counts a frame the check had a part in. Answers a line for the log the
    /// first time it rests for a reason.
    pub fn add(&self, totals: &Totals) -> Option<&'static str> {
        if let Some(rest) = totals.rest {
            return self.rests(rest);
        }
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
        self.most_words.fetch_max(totals.words, Ordering::Relaxed);
        self.most_masks.fetch_max(totals.masks, Ordering::Relaxed);
        self.most_commands
            .fetch_max(totals.commands, Ordering::Relaxed);
        None
    }

    /// Counts a frame the check stays out of. Answers a line for the log the
    /// first time for each reason.
    pub fn rests(&self, rest: Rest) -> Option<&'static str> {
        let (count, why) = match rest {
            Rest::Samples => (
                &self.samples,
                "the game smooths edges with several samples a pixel, so it draws hidden triangles until that is off",
            ),
            Rest::TwoEyes => (
                &self.two_eyes,
                "the game draws for a headset, so it draws hidden triangles too",
            ),
            Rest::OtherPicture => (
                &self.other_picture,
                "the game's depth is not of its picture's size and kind, so it draws hidden triangles too",
            ),
        };
        (count.fetch_add(1, Ordering::Relaxed) == 0).then_some(why)
    }

    /// The line for the end of the log.
    pub fn summary(&self) -> String {
        let of = |count: &AtomicU64| count.load(Ordering::Relaxed);
        let frames = of(&self.frames);
        let rested = of(&self.samples) + of(&self.two_eyes) + of(&self.other_picture);
        if frames == 0 {
            return format!("no frame was checked, and the check rested for {rested}");
        }
        let looked_at = of(&self.looked_at);
        let in_100 = |count: u64| (count * 100).checked_div(looked_at).unwrap_or_default();
        let (guessed, added) = (of(&self.guessed), of(&self.added));
        let left_out = looked_at.saturating_sub(guessed + added);
        format!(
            "in {frames} frames the card looked at {} triangles each, of which the guess drew {} in 100, the second look added {} and {} were never drawn, {} draws in {} frames had no room and were drawn whole, {} of the main pass had none before them to go by, a frame asked for {} words of corners, {} of notes and {} commands at most, and the check rested for {rested}",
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
        undone: false,
        rest: None,
    };

    #[test]
    fn the_summary_says_what_was_drawn_and_what_had_no_room() {
        let tally = Tally::default();
        assert_eq!(tally.add(&FRAME), None);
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
        assert_eq!(tally.add(&large), None);
        assert_eq!(tally.add(&FRAME), None);
        assert_eq!(
            tally.summary(),
            "in 3 frames the card looked at 1666 triangles each, of which the guess drew 25 in 100, the second look added 5 and 70 were never drawn, 5 draws in 1 frames had no room and were drawn whole, 7 of the main pass had none before them to go by, a frame asked for 900 words of corners, 96 of notes and 384 commands at most, and the check rested for 0"
        );
    }

    #[test]
    fn a_rest_is_told_once_for_each_reason_and_counts_no_triangles() {
        let tally = Tally::default();
        let rest = |rest| Totals {
            rest: Some(rest),
            ..FRAME
        };
        let reasons = [
            (Rest::Samples, "samples"),
            (Rest::TwoEyes, "headset"),
            (Rest::OtherPicture, "size and kind"),
        ];
        for (reason, word) in reasons {
            let told = tally.add(&rest(reason)).unwrap();
            assert!(told.contains(word), "{told}");
            assert_eq!(tally.add(&rest(reason)), None);
            // whether a frame was begun or not
            assert_eq!(tally.rests(reason), None);
        }
        assert_eq!(
            tally.summary(),
            "no frame was checked, and the check rested for 9"
        );
        tally.add(&FRAME);
        let summary = tally.summary();
        assert!(summary.starts_with("in 1 frames the card looked at 1000 triangles each"));
        assert!(summary.ends_with("rested for 9"), "{summary}");
    }

    #[test]
    fn the_rests_for_all_reasons_are_added_up() {
        let tally = Tally::default();
        for (reason, times) in [
            (Rest::Samples, 3),
            (Rest::TwoEyes, 5),
            (Rest::OtherPicture, 7),
        ] {
            for _ in 0..times {
                tally.rests(reason);
            }
        }
        assert_eq!(
            tally.summary(),
            "no frame was checked, and the check rested for 15"
        );
    }

    #[test]
    fn a_frame_with_nothing_to_look_at_is_no_division_by_nought() {
        let tally = Tally::default();
        tally.add(&Totals::default());
        assert!(tally.summary().contains("the guess drew 0 in 100"));
    }
}
