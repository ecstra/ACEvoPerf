//! The GPU timer's arithmetic, apart from the calls into Direct3D 12 so
//! tests can reach it: where the mod's timestamps go between the game's
//! command lists, what a GPU timestamp is on the performance counter, and
//! the names read back from a command list.

/// The GPU's timestamp clock and the performance counter, read together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Calibration {
    pub gpu: u64,
    pub counter: i64,
}

/// How many of `lists` game command lists get timed with `stamps` stamp
/// lists to hand, one more stamp than lists timed.
pub(crate) fn timed_count(lists: usize, stamps: usize) -> usize {
    lists.min(stamps.saturating_sub(1))
}

/// The lists the queue is handed: a stamp before each timed game list and
/// one after the last, then the game lists left untimed, in the game's order.
pub(crate) fn interleave<T: Copy>(game: &[T], stamps: &[T]) -> Vec<T> {
    let timed = timed_count(game.len(), stamps.len());
    let mut lists = Vec::with_capacity(game.len() + timed + 1);
    if timed > 0 {
        for (stamp, list) in stamps.iter().zip(game).take(timed) {
            lists.push(*stamp);
            lists.push(*list);
        }
        lists.extend(stamps.get(timed).copied());
    }
    lists.extend_from_slice(game.get(timed..).unwrap_or_default());
    lists
}

/// The performance counter value a GPU timestamp stands for, where the
/// frequencies are known and the answer fits.
pub(crate) fn counter_at(
    timestamp: u64,
    calibration: Calibration,
    gpu_frequency: u64,
    counter_frequency: i64,
) -> Option<i64> {
    if gpu_frequency == 0 || counter_frequency <= 0 {
        return None;
    }
    let ticks = i128::from(timestamp) - i128::from(calibration.gpu);
    let counts = ticks.checked_mul(i128::from(counter_frequency))? / i128::from(gpu_frequency);
    i64::try_from(i128::from(calibration.counter).checked_add(counts)?).ok()
}

/// The milliseconds from one GPU timestamp to a later one.
pub(crate) fn milliseconds(start: u64, end: u64, gpu_frequency: u64) -> Option<f64> {
    if gpu_frequency == 0 {
        return None;
    }
    let ticks = end.checked_sub(start)?;
    Some(float(ticks) * 1000.0 / float(gpu_frequency))
}

/// The name a wide debug name holds, up to its first NUL.
pub(crate) fn wide_name(units: &[u16]) -> Option<String> {
    let name = units.split(|&unit| unit == 0).next().unwrap_or_default();
    (!name.is_empty()).then(|| String::from_utf16_lossy(name))
}

/// The name a narrow debug name holds, up to its first NUL.
pub(crate) fn narrow_name(bytes: &[u8]) -> Option<String> {
    let name = bytes.split(|&byte| byte == 0).next().unwrap_or_default();
    (!name.is_empty()).then(|| String::from_utf8_lossy(name).into_owned())
}

#[expect(
    clippy::cast_precision_loss,
    reason = "timestamp gaps and clock rates stay far below 2^53, where every integer is exact"
)]
fn float(value: u64) -> f64 {
    value as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stamp_goes_before_each_timed_list_and_after_the_last() {
        assert_eq!(
            interleave(&[10, 11, 12], &[0, 1, 2, 3]),
            [0, 10, 1, 11, 2, 12, 3]
        );
    }

    #[test]
    fn lists_past_the_stamps_go_on_untimed_in_order() {
        assert_eq!(
            interleave(&[10, 11, 12, 13], &[0, 1, 2]),
            [0, 10, 1, 11, 2, 12, 13]
        );
        assert_eq!(timed_count(4, 3), 2);
    }

    #[test]
    fn fewer_than_two_stamps_time_nothing() {
        assert_eq!(interleave(&[10, 11], &[0]), [10, 11]);
        assert_eq!(interleave(&[10, 11], &[]), [10, 11]);
        assert_eq!(timed_count(2, 1), 0);
        assert_eq!(timed_count(2, 0), 0);
    }

    #[test]
    fn spare_stamps_go_unused() {
        assert_eq!(interleave(&[10], &[0, 1, 2, 3]), [0, 10, 1]);
        assert_eq!(timed_count(1, 4), 1);
        assert_eq!(timed_count(0, 4), 0);
    }

    #[test]
    fn a_timestamp_lands_on_the_counter_by_the_two_clocks_rates() {
        let calibration = Calibration {
            gpu: 1_000_000,
            counter: 50_000_000,
        };
        // a GPU clock of 1 GHz against a 10 MHz counter, 2 ms later
        assert_eq!(
            counter_at(3_000_000, calibration, 1_000_000_000, 10_000_000),
            Some(50_020_000)
        );
        // and 1 ms before the calibration
        assert_eq!(
            counter_at(0, calibration, 1_000_000_000, 10_000_000),
            Some(49_990_000)
        );
    }

    #[test]
    fn a_timestamp_with_no_known_rate_lands_nowhere() {
        let calibration = Calibration { gpu: 0, counter: 0 };
        assert_eq!(counter_at(5, calibration, 0, 10_000_000), None);
        assert_eq!(counter_at(5, calibration, 1_000, 0), None);
    }

    #[test]
    fn a_counter_past_its_range_lands_nowhere() {
        let calibration = Calibration {
            gpu: 0,
            counter: i64::MAX - 5,
        };
        assert_eq!(counter_at(1_000, calibration, 1, 1), None);
    }

    #[test]
    fn milliseconds_count_from_start_to_end() {
        assert_eq!(milliseconds(1_000, 4_000, 1_000_000), Some(3.0));
        assert_eq!(milliseconds(7, 7, 1_000_000), Some(0.0));
    }

    #[test]
    fn an_end_before_its_start_or_no_rate_gives_no_milliseconds() {
        assert_eq!(milliseconds(4_000, 1_000, 1_000_000), None);
        assert_eq!(milliseconds(1_000, 4_000, 0), None);
    }

    #[test]
    fn a_wide_name_ends_at_its_nul() {
        let units: Vec<u16> = "csmWrite\0junk".encode_utf16().collect();
        assert_eq!(wide_name(&units).as_deref(), Some("csmWrite"));
        let unterminated: Vec<u16> = "ZPrepass static".encode_utf16().collect();
        assert_eq!(wide_name(&unterminated).as_deref(), Some("ZPrepass static"));
    }

    #[test]
    fn an_empty_name_is_no_name() {
        assert_eq!(wide_name(&[0, 65]), None);
        assert_eq!(wide_name(&[]), None);
        assert_eq!(narrow_name(b"\0x"), None);
        assert_eq!(narrow_name(b""), None);
    }

    #[test]
    fn a_narrow_name_ends_at_its_nul() {
        assert_eq!(
            narrow_name(b"volumetrics\0").as_deref(),
            Some("volumetrics")
        );
        assert_eq!(narrow_name(b"AO").as_deref(), Some("AO"));
    }
}
