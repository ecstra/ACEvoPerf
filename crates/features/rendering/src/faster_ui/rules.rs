//! A list of the page engine's style rules, sorted by what an element needs to
//! have one, as browsers sort theirs. An element is then held only against
//! the rules of its own tag and name, and of those only against the ones whose
//! classes it has and for which everything they ask for above it is there.
//! What is left out is a sure no, and what is left is for the engine to say.

use std::cell::OnceCell;
use std::collections::BTreeMap;

/// One condition of a part of a rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Condition {
    Tag(u8),
    /// An element of a page's own kind, by what `kind_name` makes of its name.
    OwnKind(u64),
    /// The address of the name, of which the engine keeps each only once.
    Name(usize),
    /// The address of the class, kept the same way.
    Class(usize),
    /// Any element, or something only the engine knows, such as its state, its
    /// place among others or an attribute. It says neither yes nor no here,
    /// and the engine notes nothing as it looks at one.
    Open,
}

impl Condition {
    /// Its bit in the traits of an element that meets it. None where that has
    /// no trait for it, or where nearly each page has one above everything.
    pub(super) fn bit(self) -> Option<u16> {
        match self {
            Condition::OwnKind(kind) => Some(kind_bit(kind)),
            Condition::Name(text) | Condition::Class(text) => Some(text_bit(text)),
            Condition::Tag(_) | Condition::Open => None,
        }
    }
}

/// What is asked of an element.
#[derive(Clone, Copy, Debug)]
pub struct Element<'a> {
    pub tag: u8,
    /// Of an element of a page's own kind, what `kind_name` makes of its name.
    /// None for the others, and for one with a name no rule can ask for.
    pub kind: Option<u64>,
    /// None where it has none.
    pub name: Option<usize>,
    pub classes: &'a [usize],
}

/// What stands for the name of an own kind of element, in which big and small
/// letters are the same. None where it has anything but plain letters, digits
/// and dashes. The engine may think otherwise of big letters outside of ASCII,
/// and the names it gives a page itself or a text have a `#` or a `<`.
pub fn kind_name(name: &[u8]) -> Option<u64> {
    let plain = |letter: &u8| letter.is_ascii_alphanumeric() || matches!(letter, b'-' | b'_');
    // FNV-1a
    name.iter().all(plain).then(|| {
        name.iter().fold(0xCBF2_9CE4_8422_2325, |hash, letter| {
            (hash ^ u64::from(letter.to_ascii_lowercase())).wrapping_mul(0x0100_0000_01B3)
        })
    })
}

/// How many bits `Traits` has, a power of two.
const BITS: usize = 1_024;

/// The kinds, names and classes of an element or of all above one, each as
/// one bit of many. A bit that is not set says that none of them is there.
#[derive(Clone, Debug)]
pub struct Traits([u64; BITS / 64]);

impl Traits {
    /// None at all.
    pub fn none() -> Traits {
        Traits([0; BITS / 64])
    }

    /// Where it is not known what is there, so all may be.
    pub fn anything() -> Traits {
        Traits([u64::MAX; BITS / 64])
    }

    pub fn add(&mut self, element: &Element<'_>) {
        let kind = element.kind.map(kind_bit);
        let name = element.name.map(text_bit);
        let classes = element.classes.iter().copied().map(text_bit);
        for bit in kind.into_iter().chain(name).chain(classes) {
            if let Some(word) = self.0.get_mut(usize::from(bit) / 64) {
                *word |= 1 << (bit % 64);
            }
        }
    }

    /// Whether what `bit` stands for may be there, and yes for `NOTHING`.
    fn has(&self, bit: u16) -> bool {
        let word = self.0.get(usize::from(bit) / 64);
        word.is_none_or(|word| word >> (bit % 64) & 1 == 1)
    }
}

/// The bit of an own kind of element.
fn kind_bit(kind: u64) -> u16 {
    // the upper bits of the product hang on all of the number
    let top = kind.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> (64 - BITS.ilog2());
    u16::try_from(top).unwrap_or(NOTHING)
}

/// The bit of a name or a class, by the address of its text.
fn text_bit(text: usize) -> u16 {
    kind_bit(u64::try_from(text).unwrap_or(0))
}

/// Stands for no need, behind the last bit.
const NOTHING: u16 = u16::MAX;

/// The first of the bits `conditions` ask for, as many as there is room for.
fn needs<const ROOM: usize>(conditions: impl IntoIterator<Item = Condition>) -> [u16; ROOM] {
    let mut needs = [NOTHING; ROOM];
    let bits = conditions.into_iter().filter_map(Condition::bit);
    for (need, bit) in needs.iter_mut().zip(bits) {
        *need = bit;
    }
    needs
}

/// What an element has to be for the rules filed under it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Key {
    Tag(u8),
    OwnKind(u64),
    Name(usize),
}

/// A rule by its place in the list, with what it asks for of the element
/// itself behind its first condition, and above it.
#[derive(Clone, Copy, Debug)]
struct Filed {
    place: u32,
    own: [u16; 2],
    above: [u16; 4],
}

/// A list of rules, sorted.
#[derive(Debug, Default)]
pub struct Sorted {
    keyed: BTreeMap<Key, Vec<Filed>>,
    /// The rules that say nothing of a tag or a name first.
    others: Vec<Filed>,
}

impl Sorted {
    /// Files the next rule of the list, the one at `place`. `last` are the
    /// conditions for the element itself, and `above` those for the ones it
    /// lies in, without those for elements beside another.
    pub fn file(
        &mut self,
        place: u32,
        last: impl IntoIterator<Item = Condition>,
        above: impl IntoIterator<Item = Condition>,
    ) {
        let mut last = last.into_iter();
        let key = match last.next() {
            Some(Condition::Tag(tag)) => Some(Key::Tag(tag)),
            Some(Condition::OwnKind(kind)) => Some(Key::OwnKind(kind)),
            Some(Condition::Name(name)) => Some(Key::Name(name)),
            // in a list for a class each rule starts with it
            Some(Condition::Class(_) | Condition::Open) | None => None,
        };
        let rules = match key {
            Some(key) => self.keyed.entry(key).or_default(),
            None => &mut self.others,
        };
        rules.push(Filed {
            place,
            own: needs(last),
            above: needs(above),
        });
    }

    /// Puts the places of the rules `element` may have into `picked`, in the
    /// list's order. `above` keeps what is above the element from one of its
    /// lists to the next, and `look` finds it where the first rule needs it.
    pub fn pick(
        &self,
        element: &Element<'_>,
        above: &OnceCell<Traits>,
        look: impl Fn() -> Traits,
        picked: &mut Vec<u32>,
    ) {
        picked.clear();
        let keys = [
            Some(Key::Tag(element.tag)),
            element.kind.map(Key::OwnKind),
            element.name.map(Key::Name),
        ];
        let filed = keys
            .into_iter()
            .flatten()
            .filter_map(|key| self.keyed.get(&key))
            .flatten()
            .chain(&self.others);
        let mut own = Traits::none();
        own.add(element);
        let is_above = |bit| bit == NOTHING || above.get_or_init(&look).has(bit);
        picked.extend(
            filed
                .filter(|rule| rule.own.into_iter().all(|bit| own.has(bit)))
                .filter(|rule| rule.above.into_iter().all(is_above))
                .map(|rule| rule.place),
        );
        picked.sort_unstable();
    }
}

#[cfg(test)]
mod tests {
    use super::Condition::{Class, Name, Open, OwnKind, Tag};
    use super::*;

    const DIV: u8 = 0x1C;
    const OWN: u8 = 0x99;
    const ELEMENT: Element<'static> = Element {
        tag: DIV,
        kind: None,
        name: Some(0x500),
        classes: &[0x100, 0x200],
    };

    #[test]
    fn a_kind_s_name_is_the_same_in_big_letters() {
        assert_eq!(kind_name(b"ks-Slider"), kind_name(b"KS-slider"));
        assert_ne!(kind_name(b"ks-slider"), kind_name(b"ks-slide"));
        assert_ne!(kind_name(b"ks-ab"), kind_name(b"ks-ba"));
        assert_ne!(kind_name(b"ks_ab"), kind_name(b"ks-ab"));
        for name in ["ks-größe", "#document", "<unknown>"] {
            assert_eq!(kind_name(name.as_bytes()), None);
        }
        assert!(kind_name(b"").is_some());
    }

    /// The places picked of a list of rules, each with its own conditions and
    /// those above, for an element with `above` over it.
    fn picked(
        rules: &[(&[Condition], &[Condition])],
        element: &Element<'_>,
        above: &[Element<'_>],
    ) -> Vec<u32> {
        let mut sorted = Sorted::default();
        for (place, (last, above)) in (0..).zip(rules) {
            sorted.file(place, last.iter().copied(), above.iter().copied());
        }
        let mut picked = vec![99];
        let look = || {
            let mut all = Traits::none();
            for element in above {
                all.add(element);
            }
            all
        };
        sorted.pick(element, &OnceCell::new(), look, &mut picked);
        picked
    }

    #[test]
    fn an_element_is_held_against_its_own_rules_in_the_list_s_order() {
        let rules: [(&[Condition], &[Condition]); 8] = [
            (&[Name(0x500)], &[]),
            (&[Tag(DIV + 1)], &[]),
            (&[Open, Class(0x100)], &[]),
            (&[Tag(DIV), Class(0x100)], &[]),
            (&[OwnKind(7)], &[]),
            (&[Open], &[]),
            (&[Name(0x501)], &[]),
            (&[Tag(DIV)], &[]),
        ];
        assert_eq!(picked(&rules, &ELEMENT, &[]), [0, 2, 3, 5, 7]);
        let marker = Element {
            tag: OWN,
            kind: Some(7),
            name: None,
            classes: &[],
        };
        assert_eq!(picked(&rules, &marker, &[]), [4, 5]);
        assert_eq!(picked(&[], &ELEMENT, &[]), []);
    }

    #[test]
    fn a_rule_asks_for_all_of_an_element_s_own_classes() {
        for (last, fits) in [
            (&[Tag(DIV), Class(0x100)][..], true),
            (&[Tag(DIV), Class(0x300)], false),
            (&[Tag(DIV), Class(0x100), Class(0x300)], false),
            (&[Tag(DIV), Class(0x200), Name(0x500)], true),
            (&[Tag(DIV), Name(0x501)], false),
            (&[Name(0x500), Class(0x300)], false),
            (&[Class(0x100), Class(0x200)], true),
            (&[Class(0x100), Class(0x300)], false),
            // a state or the like never says no, and what stands behind it does
            (&[Tag(DIV), Open], true),
            (&[Tag(DIV), Open, Class(0x300)], false),
            (&[Open, Class(0x300)], false),
            (&[Open, Open, Class(0x200)], true),
            // past the second the engine has to say it
            (&[Tag(DIV), Class(0x100), Class(0x200), Class(0x300)], true),
        ] {
            let own = picked(&[(last, &[])], &ELEMENT, &[]);
            assert_eq!(own.len() == 1, fits, "{last:?}");
        }
    }

    #[test]
    fn a_rule_for_what_lies_in_something_else_is_left_out() {
        let page = Element {
            tag: OWN,
            kind: Some(7),
            name: Some(0x600),
            classes: &[0x700, 0x800],
        };
        for (last, above, fits) in [
            (&[Tag(DIV)][..], &[Class(0x700)][..], true),
            (
                &[Tag(DIV)],
                &[Class(0x800), Name(0x600), OwnKind(7), Class(0x700)],
                true,
            ),
            (&[Tag(DIV)], &[Class(0x701)], false),
            (&[Tag(DIV)], &[Name(0x601)], false),
            (&[Tag(DIV)], &[OwnKind(8)], false),
            (&[Tag(DIV)], &[Class(0x700), Class(0x701)], false),
            // the element's own class is not above it
            (&[Tag(DIV)], &[Class(0x100)], false),
            // a tag or anything at all is not looked for
            (&[Tag(DIV)], &[Tag(3), Open], true),
            (&[Tag(DIV)], &[Tag(3), Class(0x701)], false),
            // a state on either side changes nothing of the rest
            (&[Tag(DIV)], &[Open, Class(0x701)], false),
            (&[Tag(DIV), Open], &[Class(0x701)], false),
            (&[Tag(DIV), Open], &[Open, Class(0x700)], true),
            (&[Class(0x100)], &[Class(0x701)], false),
            // past the fourth the engine has to say it
            (
                &[Tag(DIV)],
                &[
                    Class(0x700),
                    Class(0x700),
                    Class(0x700),
                    Class(0x700),
                    Class(0x701),
                ],
                true,
            ),
        ] {
            let own = picked(&[(last, above)], &ELEMENT, &[page]);
            assert_eq!(own.len() == 1, fits, "{last:?} in {above:?}");
        }
    }

    #[test]
    fn what_is_above_is_asked_for_only_where_a_rule_needs_it() {
        let mut sorted = Sorted::default();
        sorted.file(0, [Tag(DIV)], []);
        sorted.file(1, [Tag(DIV + 1)], [Class(0x700)]);
        sorted.file(2, [Tag(DIV), Class(0x300)], [Class(0x700)]);
        let mut picked = Vec::new();
        let above = OnceCell::new();
        sorted.pick(&ELEMENT, &above, || panic!("nobody asked"), &mut picked);
        assert_eq!(picked, [0]);

        // and then only once for all of the element's lists
        sorted.file(3, [Tag(DIV)], [Class(0x700)]);
        sorted.pick(&ELEMENT, &above, Traits::anything, &mut picked);
        assert_eq!(picked, [0, 3]);
        sorted.pick(&ELEMENT, &above, || panic!("asked again"), &mut picked);
        assert_eq!(picked, [0, 3]);
    }

    #[test]
    fn all_may_be_above_where_nobody_knows() {
        let mut sorted = Sorted::default();
        sorted.file(0, [Tag(DIV)], [Class(0x700), Name(0x123)]);
        let mut picked = Vec::new();
        sorted.pick(&ELEMENT, &OnceCell::new(), Traits::anything, &mut picked);
        assert_eq!(picked, [0]);
        sorted.pick(&ELEMENT, &OnceCell::new(), Traits::none, &mut picked);
        assert_eq!(picked, []);
    }

    #[test]
    fn texts_beside_one_another_have_bits_of_their_own() {
        // addresses as an allocator gives them, 32 bytes apart
        let mut bits: Vec<_> = (0..256)
            .map(|at| text_bit(0x7FF0_1234_0000 + at * 32))
            .collect();
        bits.sort_unstable();
        bits.dedup();
        assert!(bits.len() > 200, "{} of 256", bits.len());
        assert!(bits.iter().any(|&bit| bit >= 900));
        assert!(bits.iter().all(|&bit| usize::from(bit) < BITS));
    }
}
