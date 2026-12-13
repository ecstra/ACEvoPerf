//! What one memory sample holds, how it is written to the CSV, and the
//! summary line the log gets every ten seconds.

use acevo_core::log::WallClock;

/// The CSV's first line, naming each column of [`csv_row`].
pub const CSV_HEADER: &str =
    "counter,time,video_used_mb,video_budget_mb,shared_used_mb,commit_mb,working_set_mb\n";

/// The video memory the process uses on its GPU and the budget Windows
/// gives it there, in MB.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VideoMemory {
    pub used_mb: u64,
    pub budget_mb: u64,
}

/// One sample. A value that could not be read is `None`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sample {
    /// The performance counter, the clock PresentMon stamps frames with.
    pub counter: i64,
    pub at: WallClock,
    pub video: Option<VideoMemory>,
    pub shared_mb: Option<u64>,
    pub commit_mb: Option<u64>,
    pub working_set_mb: Option<u64>,
}

/// One CSV row, with an empty field for each value that could not be read.
pub fn csv_row(sample: &Sample) -> String {
    let mut row = format!(
        "{},{:02}:{:02}:{:02}.{:03}",
        sample.counter, sample.at.hour, sample.at.minute, sample.at.second, sample.at.millis
    );
    let values = [
        sample.video.map(|video| video.used_mb),
        sample.video.map(|video| video.budget_mb),
        sample.shared_mb,
        sample.commit_mb,
        sample.working_set_mb,
    ];
    for value in values {
        row.push(',');
        if let Some(value) = value {
            row.push_str(&value.to_string());
        }
    }
    row.push('\n');
    row
}

/// Whole megabytes in `bytes`, rounded down.
pub fn megabytes(bytes: u64) -> u64 {
    bytes / (1024 * 1024)
}

/// The video memory readings since the last summary line.
#[derive(Debug, Default)]
pub struct Window {
    last: Option<VideoMemory>,
    peak_mb: u64,
}

impl Window {
    /// Takes in one sample's video memory reading.
    pub fn add(&mut self, video: Option<VideoMemory>) {
        if let Some(video) = video {
            self.peak_mb = self.peak_mb.max(video.used_mb);
            self.last = Some(video);
        }
    }

    /// The summary line for the window, where it held a reading, and a fresh
    /// window after it.
    pub fn summary(&mut self) -> Option<String> {
        let last = self.last.take()?;
        let line = format!(
            "video memory {} of {} MB budget, peak {} MB in the last 10 s",
            last.used_mb, last.budget_mb, self.peak_mb
        );
        self.peak_mb = 0;
        Some(line)
    }
}

/// What the choice of adapter needs to know about one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AdapterUse {
    pub software: bool,
    pub used_bytes: u64,
}

/// The hardware adapter on which the process uses the most video memory,
/// once it uses any.
pub fn pick_adapter(adapters: &[AdapterUse]) -> Option<usize> {
    adapters
        .iter()
        .enumerate()
        .filter(|(_, adapter)| !adapter.software && adapter.used_bytes > 0)
        .max_by_key(|(_, adapter)| adapter.used_bytes)
        .map(|(index, _)| index)
}

#[cfg(test)]
mod tests {
    use super::*;
    use acevo_core::log::WallClock;

    fn at() -> WallClock {
        WallClock {
            hour: 18,
            minute: 25,
            second: 17,
            millis: 371,
        }
    }

    fn full() -> Sample {
        Sample {
            counter: 123_456_789,
            at: at(),
            video: Some(VideoMemory {
                used_mb: 3999,
                budget_mb: 5034,
            }),
            shared_mb: Some(515),
            commit_mb: Some(11_753),
            working_set_mb: Some(8111),
        }
    }

    #[test]
    fn the_header_names_every_column_in_row_order() {
        assert_eq!(
            CSV_HEADER,
            "counter,time,video_used_mb,video_budget_mb,shared_used_mb,commit_mb,working_set_mb\n"
        );
    }

    #[test]
    fn a_full_row_holds_every_value() {
        assert_eq!(
            csv_row(&full()),
            "123456789,18:25:17.371,3999,5034,515,11753,8111\n"
        );
    }

    #[test]
    fn a_value_that_could_not_be_read_is_left_empty() {
        let sample = Sample {
            video: None,
            commit_mb: None,
            ..full()
        };
        assert_eq!(csv_row(&sample), "123456789,18:25:17.371,,,515,,8111\n");
    }

    #[test]
    fn megabytes_round_down_from_bytes() {
        assert_eq!(megabytes(3 * 1024 * 1024 + 1024 * 1023), 3);
        assert_eq!(megabytes(1024 * 1024 - 1), 0);
    }

    #[test]
    fn the_summary_gives_the_last_use_the_budget_and_the_peak() {
        let mut window = Window::default();
        for used_mb in [3900, 4261, 3999] {
            window.add(Some(VideoMemory {
                used_mb,
                budget_mb: 5034,
            }));
        }
        assert_eq!(
            window.summary().as_deref(),
            Some("video memory 3999 of 5034 MB budget, peak 4261 MB in the last 10 s")
        );
    }

    #[test]
    fn the_summary_starts_a_new_peak_after_each_line() {
        let mut window = Window::default();
        window.add(Some(VideoMemory {
            used_mb: 4261,
            budget_mb: 5034,
        }));
        window.summary();
        window.add(Some(VideoMemory {
            used_mb: 3000,
            budget_mb: 5034,
        }));
        assert_eq!(
            window.summary().as_deref(),
            Some("video memory 3000 of 5034 MB budget, peak 3000 MB in the last 10 s")
        );
    }

    #[test]
    fn a_window_without_a_video_reading_has_no_summary() {
        let mut window = Window::default();
        window.add(None);
        assert_eq!(window.summary(), None);
    }

    #[test]
    fn the_adapter_with_the_most_use_is_picked() {
        let adapters = [
            AdapterUse {
                software: false,
                used_bytes: 10,
            },
            AdapterUse {
                software: false,
                used_bytes: 3_000_000_000,
            },
        ];
        assert_eq!(pick_adapter(&adapters), Some(1));
    }

    #[test]
    fn no_adapter_is_picked_before_the_game_uses_one() {
        let adapters = [AdapterUse {
            software: false,
            used_bytes: 0,
        }];
        assert_eq!(pick_adapter(&adapters), None);
    }

    #[test]
    fn a_software_adapter_is_never_picked() {
        let adapters = [
            AdapterUse {
                software: true,
                used_bytes: 9_000_000_000,
            },
            AdapterUse {
                software: false,
                used_bytes: 5,
            },
        ];
        assert_eq!(pick_adapter(&adapters), Some(1));
    }
}
