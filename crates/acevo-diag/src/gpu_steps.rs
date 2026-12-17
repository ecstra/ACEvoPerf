//! What the GPU timer's measurements become: each step's label, its row in
//! `gpu_steps.csv`, the log's line every 10 s and the session's summary at
//! exit. The timer's thread in `gpu_timing` feeds it.

use std::collections::{BTreeMap, BTreeSet};

/// The first line of `gpu_steps.csv`.
pub const CSV_HEADER: &str = "start_counter,end_counter,gpu_ms,queue,step\n";

/// How many steps the line every 10 s names.
const STEPS_PER_LINE: usize = 5;

/// A queue's label, its own name where it has one, else its kind and its
/// number among the queues the timer saw, counted from 1.
pub fn queue_label(kind: &str, ordinal: usize, name: Option<&str>) -> String {
    match name {
        Some(name) => name.to_owned(),
        None => format!("{kind} queue {}", ordinal.saturating_add(1)),
    }
}

/// A step's label, its command list's name where it has one, else its place
/// in its submission, counted from 1.
pub fn step_label(list: Option<&str>, index: usize) -> String {
    match list {
        Some(name) => name.to_owned(),
        None => format!("unnamed list {}", index.saturating_add(1)),
    }
}

/// One row of `gpu_steps.csv`, a label quoted where it holds a comma, a
/// quote or a line break.
pub fn csv_row(start: i64, end: i64, gpu_ms: f64, queue: &str, step: &str) -> String {
    format!(
        "{start},{end},{gpu_ms:.3},{},{}\n",
        csv_field(queue),
        csv_field(step)
    )
}

fn csv_field(text: &str) -> String {
    if text.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text.to_owned()
    }
}

/// The steps by their GPU time, most first, ties by queue and step.
fn ranked(milliseconds: &BTreeMap<(String, String), f64>) -> Vec<(&str, &str, f64)> {
    let mut steps: Vec<(&str, &str, f64)> = milliseconds
        .iter()
        .map(|((queue, step), &ms)| (queue.as_str(), step.as_str(), ms))
        .collect();
    steps.sort_by(|a, b| b.2.total_cmp(&a.2));
    steps
}

fn add_to(
    milliseconds: &mut BTreeMap<(String, String), f64>,
    queue: &str,
    step: &str,
    gpu_ms: f64,
) {
    *milliseconds
        .entry((queue.to_owned(), step.to_owned()))
        .or_default() += gpu_ms;
}

/// The GPU time of each step over the log's last 10 s.
#[derive(Debug, Default)]
pub struct Window {
    milliseconds: BTreeMap<(String, String), f64>,
}

impl Window {
    pub fn add(&mut self, queue: &str, step: &str, gpu_ms: f64) {
        add_to(&mut self.milliseconds, queue, step, gpu_ms);
    }

    /// The line naming the steps with the most GPU time over the window,
    /// as milliseconds of GPU time a second over its `seconds`, and the
    /// window starts again. None where nothing was timed.
    pub fn take_line(&mut self, seconds: f64) -> Option<String> {
        let milliseconds = std::mem::take(&mut self.milliseconds);
        if milliseconds.is_empty() {
            return None;
        }
        let steps: Vec<String> = ranked(&milliseconds)
            .into_iter()
            .take(STEPS_PER_LINE)
            .map(|(queue, step, ms)| format!("{step} on {queue} {:.1}", ms / seconds))
            .collect();
        Some(format!(
            "the five costliest GPU steps over the last 10 s, in ms of GPU time a second: {}",
            steps.join(", ")
        ))
    }
}

/// How many submissions and lists the timer passed on untimed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Untimed {
    pub submissions: u64,
    pub untimed_submissions: u64,
    pub untimed_lists: u64,
}

/// The GPU time of each step over the whole session, and how many of the
/// timed lists had names.
#[derive(Debug, Default)]
pub struct Totals {
    milliseconds: BTreeMap<(String, String), f64>,
    names: BTreeSet<String>,
    timed_lists: u64,
    unnamed_lists: u64,
}

impl Totals {
    /// Adds one timed list, `name` its own name where it had one.
    pub fn add(&mut self, queue: &str, step: &str, name: Option<&str>, gpu_ms: f64) {
        add_to(&mut self.milliseconds, queue, step, gpu_ms);
        self.timed_lists = self.timed_lists.saturating_add(1);
        match name {
            Some(name) => {
                if !self.names.contains(name) {
                    self.names.insert(name.to_owned());
                }
            }
            None => self.unnamed_lists = self.unnamed_lists.saturating_add(1),
        }
    }

    /// The exit summary's lines: every step's share of the timed GPU time,
    /// whether the game names its command lists, and what went untimed.
    pub fn summary(&self, untimed: Untimed) -> Vec<String> {
        let mut lines = Vec::new();
        let total: f64 = self.milliseconds.values().sum();
        if self.timed_lists == 0 {
            lines.push("no GPU work was timed this session".to_owned());
        } else {
            lines.push(
                "GPU steps over the session, each one's share of the timed GPU time, \
                 which counts compute work beside graphics work, so the shares are of the sum and not of the frame"
                    .to_owned(),
            );
            for (queue, step, ms) in ranked(&self.milliseconds) {
                lines.push(format!(
                    "  {step} on {queue} {:.1} percent, {ms:.0} ms in all",
                    100.0 * ms / total
                ));
            }
            lines.push(if self.names.is_empty() {
                "the game names none of its command lists, so each step goes by its place in its submission"
                    .to_owned()
            } else {
                format!(
                    "the game names {} different command lists, and {} of the {} timed lists had no name",
                    self.names.len(),
                    self.unnamed_lists,
                    self.timed_lists
                )
            });
        }
        lines.push(format!(
            "{} of {} submissions went untimed, and {} lists past the timer's room",
            untimed.untimed_submissions, untimed.submissions, untimed.untimed_lists
        ));
        lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_named_queue_goes_by_its_name() {
        assert_eq!(queue_label("direct", 0, Some("Main queue")), "Main queue");
    }

    #[test]
    fn an_unnamed_queue_goes_by_its_kind_and_number() {
        assert_eq!(queue_label("direct", 0, None), "direct queue 1");
        assert_eq!(queue_label("compute", 2, None), "compute queue 3");
    }

    #[test]
    fn a_named_list_goes_by_its_name() {
        assert_eq!(step_label(Some("csmWrite"), 4), "csmWrite");
    }

    #[test]
    fn an_unnamed_list_goes_by_its_place_in_the_submission() {
        assert_eq!(step_label(None, 0), "unnamed list 1");
        assert_eq!(step_label(None, 6), "unnamed list 7");
    }

    #[test]
    fn a_row_holds_the_counters_the_milliseconds_and_the_labels() {
        assert_eq!(
            csv_row(100, 250, 0.25, "direct queue 1", "csmWrite"),
            "100,250,0.250,direct queue 1,csmWrite\n"
        );
    }

    #[test]
    fn a_label_with_a_comma_or_a_quote_is_quoted() {
        assert_eq!(
            csv_row(1, 2, 1.0, "a,b", "say \"hi\""),
            "1,2,1.000,\"a,b\",\"say \"\"hi\"\"\"\n"
        );
        assert_eq!(
            csv_row(1, 2, 1.0, "q", "two\nlines"),
            "1,2,1.000,q,\"two\nlines\"\n"
        );
    }

    #[test]
    fn the_window_line_names_the_five_costliest_steps_per_second() {
        let mut window = Window::default();
        for (step, ms) in [
            ("AO", 30.0),
            ("csmWrite", 100.0),
            ("ZPrepass static", 50.0),
            ("volumetrics", 40.0),
            ("LBuffer Opaque", 60.0),
            ("virtualMirror", 10.0),
        ] {
            window.add("direct queue 1", step, ms);
        }
        window.add("direct queue 1", "csmWrite", 100.0);
        assert_eq!(
            window.take_line(10.0).as_deref(),
            Some(
                "the five costliest GPU steps over the last 10 s, in ms of GPU time a second: \
                 csmWrite on direct queue 1 20.0, LBuffer Opaque on direct queue 1 6.0, \
                 ZPrepass static on direct queue 1 5.0, volumetrics on direct queue 1 4.0, \
                 AO on direct queue 1 3.0"
            )
        );
    }

    #[test]
    fn the_window_starts_again_after_its_line() {
        let mut window = Window::default();
        assert_eq!(window.take_line(10.0), None);
        window.add("compute queue 1", "AO", 5.0);
        assert!(window.take_line(10.0).is_some());
        assert_eq!(window.take_line(10.0), None);
    }

    #[test]
    fn the_same_step_on_two_queues_counts_apart() {
        let mut window = Window::default();
        window.add("direct queue 1", "AO", 20.0);
        window.add("compute queue 1", "AO", 10.0);
        assert_eq!(
            window.take_line(10.0).as_deref(),
            Some(
                "the five costliest GPU steps over the last 10 s, in ms of GPU time a second: \
                 AO on direct queue 1 2.0, AO on compute queue 1 1.0"
            )
        );
    }

    #[test]
    fn the_summary_gives_each_step_its_share_and_names_the_lists() {
        let mut totals = Totals::default();
        totals.add("direct queue 1", "csmWrite", Some("csmWrite"), 300.0);
        totals.add("direct queue 1", "csmWrite", Some("csmWrite"), 300.0);
        totals.add("direct queue 1", "AO", Some("AO"), 300.0);
        totals.add("compute queue 1", "unnamed list 2", None, 100.0);
        let untimed = Untimed {
            submissions: 400,
            untimed_submissions: 3,
            untimed_lists: 12,
        };
        assert_eq!(
            totals.summary(untimed),
            [
                "GPU steps over the session, each one's share of the timed GPU time, \
                 which counts compute work beside graphics work, so the shares are of the sum and not of the frame"
                    .to_owned(),
                "  csmWrite on direct queue 1 60.0 percent, 600 ms in all".to_owned(),
                "  AO on direct queue 1 30.0 percent, 300 ms in all".to_owned(),
                "  unnamed list 2 on compute queue 1 10.0 percent, 100 ms in all".to_owned(),
                "the game names 2 different command lists, and 1 of the 4 timed lists had no name"
                    .to_owned(),
                "3 of 400 submissions went untimed, and 12 lists past the timer's room".to_owned(),
            ]
        );
    }

    #[test]
    fn the_summary_says_when_the_game_names_no_lists() {
        let mut totals = Totals::default();
        totals.add("direct queue 1", "unnamed list 1", None, 2.0);
        let lines = totals.summary(Untimed::default());
        assert!(lines.contains(
            &"the game names none of its command lists, so each step goes by its place in its submission"
                .to_owned()
        ));
    }

    #[test]
    fn a_session_with_nothing_timed_says_so() {
        let untimed = Untimed {
            submissions: 9,
            untimed_submissions: 9,
            untimed_lists: 0,
        };
        assert_eq!(
            Totals::default().summary(untimed),
            [
                "no GPU work was timed this session".to_owned(),
                "9 of 9 submissions went untimed, and 0 lists past the timer's room".to_owned(),
            ]
        );
    }
}
