//! What the check did in a session, and what it says about it in the log.

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

use acevo_hook::visible_triangles::{Rest, Totals};

/// The counts of a session, which the game's own threads add to.
#[derive(Debug, Default)]
pub struct Tally {
    frames: AtomicU64,
    looked_at: AtomicU64,
    kept: AtomicU64,
    /// The frames of which some draws went back to the game for want of room,
    /// how many draws did, and the most words of corners a frame asked for.
    short: AtomicU64,
    sent_back: AtomicU64,
    most_words: AtomicU32,
    /// The frames the check rested for, by why.
    samples: AtomicU64,
    two_eyes: AtomicU64,
    other_picture: AtomicU64,
}

impl Tally {
    /// Counts a frame. Answers a line for the log the first time the check
    /// rests for a reason.
    pub fn add(&self, totals: &Totals) -> Option<&'static str> {
        let add = |count: &AtomicU64, more: u32| {
            count.fetch_add(u64::from(more), Ordering::Relaxed);
        };
        if let Some(rest) = totals.rest {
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
                    "the game's depth has another size than its picture, so it draws hidden triangles too",
                ),
            };
            return (count.fetch_add(1, Ordering::Relaxed) == 0).then_some(why);
        }
        add(&self.frames, 1);
        add(&self.looked_at, totals.looked_at);
        add(&self.kept, totals.kept);
        add(&self.short, u32::from(totals.sent_back > 0));
        add(&self.sent_back, totals.sent_back);
        self.most_words.fetch_max(totals.words, Ordering::Relaxed);
        None
    }

    /// The line for the end of the log.
    pub fn summary(&self) -> String {
        let of = |count: &AtomicU64| count.load(Ordering::Relaxed);
        let frames = of(&self.frames);
        let rested = of(&self.samples) + of(&self.two_eyes) + of(&self.other_picture);
        if frames == 0 {
            return format!("no frame was checked, and the check rested for {rested}");
        }
        let (looked_at, kept) = (of(&self.looked_at), of(&self.kept));
        let left_out = looked_at.saturating_sub(kept);
        format!(
            "in {frames} frames the card looked at {} triangles each and left out {} in 100, {} draws in {} frames had no room and were drawn whole, a frame asked for {} words of corners at most, and the check rested for {rested}",
            looked_at / frames,
            (left_out * 100).checked_div(looked_at).unwrap_or_default(),
            of(&self.sent_back),
            of(&self.short),
            self.most_words.load(Ordering::Relaxed),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: Totals = Totals {
        looked_at: 1_000,
        kept: 250,
        sent_back: 0,
        words: 400,
        undone: false,
        rest: None,
    };

    #[test]
    fn the_summary_says_what_was_left_out_and_what_had_no_room() {
        let tally = Tally::default();
        assert_eq!(tally.add(&FRAME), None);
        let large = Totals {
            looked_at: 3_000,
            kept: 750,
            sent_back: 5,
            words: 900,
            ..FRAME
        };
        assert_eq!(tally.add(&large), None);
        assert_eq!(tally.add(&FRAME), None);
        assert_eq!(
            tally.summary(),
            "in 3 frames the card looked at 1666 triangles each and left out 75 in 100, 5 draws in 1 frames had no room and were drawn whole, a frame asked for 900 words of corners at most, and the check rested for 0"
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
            (Rest::OtherPicture, "another size"),
        ];
        for (reason, word) in reasons {
            let told = tally.add(&rest(reason)).unwrap();
            assert!(told.contains(word), "{told}");
            assert_eq!(tally.add(&rest(reason)), None);
        }
        assert_eq!(
            tally.summary(),
            "no frame was checked, and the check rested for 6"
        );
        tally.add(&FRAME);
        let summary = tally.summary();
        assert!(summary.starts_with("in 1 frames the card looked at 1000 triangles each"));
        assert!(summary.ends_with("rested for 6"), "{summary}");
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
                tally.add(&Totals {
                    rest: Some(reason),
                    ..FRAME
                });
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
        tally.add(&Totals {
            looked_at: 0,
            kept: 0,
            ..FRAME
        });
        assert!(tally.summary().contains("left out 0 in 100"));
    }
}
