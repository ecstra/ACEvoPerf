//! The names of what stands in the library, which does not tell them itself.
//! Two pipelines share a name where they differ in their root signature
//! alone, so each name has a number behind it.

use std::collections::BTreeMap;

/// How many there may be. The game has 677 before its menu, and each graphics
/// setting that changes them brings a few hundred more.
pub const MOST: usize = 4_000;

/// How many may share a name.
const SHARING: u32 = 8;

/// How many stand in the library under each name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Names {
    all: BTreeMap<u64, u32>,
    count: usize,
}

impl Names {
    pub const fn new() -> Names {
        Names {
            all: BTreeMap::new(),
            count: 0,
        }
    }

    pub fn count(&self) -> usize {
        self.count
    }

    /// Whether no other one fits in.
    pub fn is_full(&self) -> bool {
        self.count >= MOST
    }

    /// What those of this name are called in the library.
    pub fn of(&self, name: u64) -> impl Iterator<Item = String> + use<> {
        let many = self.all.get(&name).copied().unwrap_or(0);
        (0..many).map(move |number| called(name, number))
    }

    /// What the next one of this name is to be called, where there is room
    /// for one.
    pub fn next(&self, name: u64) -> Option<String> {
        let many = self.all.get(&name).copied().unwrap_or(0);
        (!self.is_full() && many < SHARING).then(|| called(name, many))
    }

    /// The next one of this name is in the library now.
    pub fn add(&mut self, name: u64) {
        self.add_all(name, 1);
    }

    /// So many of this name are in the library.
    pub fn add_all(&mut self, name: u64, many: u32) {
        let own = self.all.entry(name).or_default();
        *own = own.saturating_add(many);
        let many = usize::try_from(many).unwrap_or(usize::MAX);
        self.count = self.count.saturating_add(many);
    }

    /// Each name with how many share it.
    pub fn all(&self) -> impl ExactSizeIterator<Item = (u64, u32)> {
        self.all.iter().map(|(&name, &many)| (name, many))
    }
}

fn called(name: u64, number: u32) -> String {
    format!("{name:016x}-{number}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn those_that_share_a_name_are_told_apart_by_a_number() {
        let mut names = Names::new();
        assert_eq!(names.of(7).count(), 0);
        let first = names.next(7).unwrap();
        names.add(7);
        let second = names.next(7).unwrap();
        names.add(7);
        assert_ne!(first, second);
        assert_eq!(names.of(7).collect::<Vec<_>>(), [first, second]);
        assert_ne!(names.next(8), names.next(7));
        assert_eq!(names.count(), 2);
        assert_eq!(names.all().collect::<Vec<_>>(), [(7, 2)]);
    }

    #[test]
    fn eight_share_a_name_and_no_more() {
        let mut names = Names::new();
        names.add_all(7, 7);
        assert!(names.next(7).is_some());
        names.add(7);
        assert_eq!(names.next(7), None);
        assert!(names.next(8).is_some());
    }

    #[test]
    fn four_thousand_fit_in_and_no_more() {
        let mut names = Names::new();
        for name in 1..4_000 {
            names.add(name);
        }
        assert!(!names.is_full());
        assert!(names.next(9_999).is_some());
        names.add(4_000);
        assert!(names.is_full());
        assert_eq!(names.next(9_999), None);
    }
}
