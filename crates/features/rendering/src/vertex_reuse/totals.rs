//! What the second lists of a session came to.

use std::time::Duration;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Totals {
    /// The models that got a second list and the ones that did not.
    with: u64,
    without: u64,
    /// The bytes all second lists take right now, and the most they ever did.
    bytes: u64,
    most: u64,
    /// What looking at the models took, in all and for one at most.
    spent: Duration,
    longest: Duration,
}

impl Totals {
    pub const fn new() -> Totals {
        Totals {
            with: 0,
            without: 0,
            bytes: 0,
            most: 0,
            spent: Duration::ZERO,
            longest: Duration::ZERO,
        }
    }

    /// A model was looked at for so long and got a second list of these
    /// bytes, or none.
    pub fn looked(&mut self, list: Option<u64>, spent: Duration) {
        match list {
            Some(bytes) => {
                self.with = self.with.saturating_add(1);
                self.bytes = self.bytes.saturating_add(bytes);
                self.most = self.most.max(self.bytes);
            }
            None => self.without = self.without.saturating_add(1),
        }
        self.spent = self.spent.saturating_add(spent);
        self.longest = self.longest.max(spent);
    }

    /// The game let go of a second list of these bytes.
    pub fn gone(&mut self, bytes: u64) {
        self.bytes = self.bytes.saturating_sub(bytes);
    }

    /// The line for the end of the log.
    pub fn summary(&self) -> String {
        const MB: u64 = 1024 * 1024;
        let all = self.with.saturating_add(self.without);
        if all == 0 {
            return "no model was loaded whose corners could be shared".to_owned();
        }
        format!(
            "{} of {all} models had their corners shared, in up to {} MB, looking at them took {:.0} ms and {:.1} ms for one at most",
            self.with,
            self.most.div_ceil(MB),
            self.spent.as_secs_f64() * 1000.0,
            self.longest.as_secs_f64() * 1000.0,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_summary_names_the_models_the_most_memory_and_the_time() {
        let mut totals = Totals::new();
        assert_eq!(
            totals.summary(),
            "no model was loaded whose corners could be shared"
        );
        let ms = Duration::from_millis;
        totals.looked(Some(3 << 20), ms(4));
        totals.gone(3 << 20);
        totals.looked(Some(2 << 20), ms(1));
        totals.looked(None, ms(2));
        totals.looked(Some(1), ms(0));
        assert_eq!(
            totals.summary(),
            "3 of 4 models had their corners shared, in up to 3 MB, looking at them took 7 ms and 4.0 ms for one at most"
        );
        totals.looked(Some(1 << 20), ms(9));
        assert_eq!(
            totals.summary(),
            "4 of 5 models had their corners shared, in up to 4 MB, looking at them took 16 ms and 9.0 ms for one at most"
        );
    }

    #[test]
    fn models_without_a_list_alone_are_counted_too() {
        let mut totals = Totals::new();
        totals.looked(None, Duration::ZERO);
        assert_eq!(
            totals.summary(),
            "0 of 1 models had their corners shared, in up to 0 MB, looking at them took 0 ms and 0.0 ms for one at most"
        );
    }
}
