//! A list of the page engine's style rules, sorted by what an element needs to
//! have one, as browsers sort theirs. An element is then held only against
//! the rules of its own tag and name, and of those only against the ones whose
//! classes and names above it are there. What is left out is a sure no, and
//! what is left is for the engine to say.

use std::cell::OnceCell;
use std::collections::BTreeMap;

/// One condition of a part of a rule, or none that is known.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Condition {
    Anything,
    Tag(u8),
    /// An element of a page's own kind, with its tag, which many share, and
    /// what `kind_name` makes of its name.
    OwnKind(u8, u64),
    /// The address of the name, of which the engine keeps each only once.
    Name(usize),
    /// The address of the class, kept the same way.
    Class(usize),
    /// Its state, its place among others, an attribute or a part of it that
    /// no page holds. The engine notes what an element depends on as it looks
    /// at one of those, so nothing behind it may be ruled out beforehand.
    Other,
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

/// Whether `element` may meet all of `conditions`. The engine goes through
/// them in this order and stops at the first that is not met.
pub fn may_fit(conditions: impl IntoIterator<Item = Condition>, element: &Element<'_>) -> bool {
    for condition in conditions {
        let met = match condition {
            Condition::Anything => true,
            Condition::Tag(tag) => tag == element.tag,
            Condition::OwnKind(tag, kind) => tag == element.tag && element.kind == Some(kind),
            Condition::Name(name) => element.name == Some(name),
            Condition::Class(class) => element.classes.contains(&class),
            Condition::Other => return true,
        };
        if !met {
            return false;
        }
    }
    true
}

/// How many bits `Above` has, a power of two.
const BITS: usize = 1_024;

/// How many of the things a rule asks for above an element are looked at.
const NEEDS: usize = 4;

/// The kinds, names and classes above an element, each as one bit of many. A
/// bit that is not set says that none of them is there.
#[derive(Clone, Debug)]
pub struct Above([u64; BITS / 64]);

impl Above {
    /// None at all.
    pub fn none() -> Above {
        Above([0; BITS / 64])
    }

    /// Where it is not known what is above, so all may be there.
    pub fn anything() -> Above {
        Above([u64::MAX; BITS / 64])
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

    fn has(&self, bit: u16) -> bool {
        let word = self.0.get(usize::from(bit) / 64);
        word.is_none_or(|word| word >> (bit % 64) & 1 == 1)
    }
}

/// The bit of an own kind of element.
fn kind_bit(kind: u64) -> u16 {
    // the upper bits of the product hang on all of the number
    let top = kind.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> (64 - BITS.ilog2());
    u16::try_from(top).unwrap_or(0)
}

/// The bit of a name or a class, by the address of its text.
fn text_bit(text: usize) -> u16 {
    kind_bit(u64::try_from(text).unwrap_or(0))
}

/// What an element has to be for the rules filed under it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Key {
    Tag(u8),
    OwnKind(u64),
    Name(usize),
}

/// A rule by its place in the list, with what it asks for above an element.
#[derive(Clone, Copy, Debug)]
struct Filed {
    place: u32,
    needs: [Option<u16>; NEEDS],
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
    /// lies in, the nearest first, each in the engine's order. `above` ends
    /// where a rule goes on to an element beside another.
    pub fn file(
        &mut self,
        place: u32,
        last: impl IntoIterator<Item = Condition>,
        above: impl IntoIterator<Item = Condition>,
    ) {
        let mut last = last.into_iter().peekable();
        let key = match last.peek() {
            Some(&Condition::Tag(tag)) => Some(Key::Tag(tag)),
            Some(&Condition::OwnKind(_, kind)) => Some(Key::OwnKind(kind)),
            Some(&Condition::Name(name)) => Some(Key::Name(name)),
            Some(Condition::Anything | Condition::Class(_) | Condition::Other) | None => None,
        };
        let mut needs = [None; NEEDS];
        // the engine looks at the element itself first, so all of that has to be known
        if last.all(|condition| condition != Condition::Other) {
            let known = above
                .into_iter()
                .take_while(|condition| *condition != Condition::Other)
                .filter_map(|condition| match condition {
                    Condition::OwnKind(_, kind) => Some(kind_bit(kind)),
                    Condition::Name(text) | Condition::Class(text) => Some(text_bit(text)),
                    // a tag such as `div` is above everything
                    Condition::Anything | Condition::Tag(_) | Condition::Other => None,
                });
            for (need, bit) in needs.iter_mut().zip(known) {
                *need = Some(bit);
            }
        }
        let rules = match key {
            Some(key) => self.keyed.entry(key).or_default(),
            None => &mut self.others,
        };
        rules.push(Filed { place, needs });
    }

    /// Puts the places of the rules `element` may have into `picked`, in the
    /// list's order. `above` keeps what is above the element from one of its
    /// lists to the next, and `look` finds it where the first rule needs it.
    pub fn pick(
        &self,
        element: &Element<'_>,
        above: &OnceCell<Above>,
        look: impl Fn() -> Above,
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
        let has = |&bit: &u16| above.get_or_init(&look).has(bit);
        picked.extend(
            filed
                .filter(|rule| rule.needs.iter().flatten().all(has))
                .map(|rule| rule.place),
        );
        picked.sort_unstable();
    }
}

#[cfg(test)]
mod tests {
    use super::Condition::{Anything, Class, Name, Other, OwnKind, Tag};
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
    fn an_element_may_fit_where_nothing_says_no() {
        let marker = Element {
            tag: OWN,
            kind: Some(7),
            ..ELEMENT
        };
        for (conditions, element, fits) in [
            (&[][..], ELEMENT, true),
            (&[Anything], ELEMENT, true),
            (&[Tag(DIV)], ELEMENT, true),
            (&[Tag(DIV + 1)], ELEMENT, false),
            (&[Name(0x500)], ELEMENT, true),
            (&[Name(0x100)], ELEMENT, false),
            (&[Class(0x100)], ELEMENT, true),
            (&[Class(0x200)], ELEMENT, true),
            (&[Class(0x500)], ELEMENT, false),
            (
                &[Anything, Tag(DIV), Name(0x500), Class(0x200)],
                ELEMENT,
                true,
            ),
            (&[Tag(DIV), Class(0x100), Class(0x300)], ELEMENT, false),
            (&[OwnKind(OWN, 7)], marker, true),
            (&[OwnKind(OWN, 8)], marker, false),
            (&[OwnKind(OWN - 2, 7)], marker, false),
            (&[OwnKind(DIV, 7)], ELEMENT, false),
            // what the engine looks at itself, whatever comes behind it
            (&[Other, Class(0x300)], ELEMENT, true),
            (&[Class(0x300), Other], ELEMENT, false),
        ] {
            let own = may_fit(conditions.iter().copied(), &element);
            assert_eq!(own, fits, "{conditions:?}");
        }
    }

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
            let mut all = Above::none();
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
            (&[Anything, Class(0x900)], &[]),
            (&[Tag(DIV), Class(0x900)], &[]),
            (&[OwnKind(OWN, 7)], &[]),
            (&[Other], &[]),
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
        assert_eq!(picked(&rules, &marker, &[]), [2, 4, 5]);
        assert_eq!(picked(&[], &ELEMENT, &[]), []);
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
                &[Class(0x800), Name(0x600), OwnKind(OWN, 7)],
                true,
            ),
            (&[Tag(DIV)], &[Class(0x701)], false),
            (&[Tag(DIV)], &[Name(0x601)], false),
            (&[Tag(DIV)], &[OwnKind(OWN, 8)], false),
            (&[Tag(DIV)], &[Class(0x700), Class(0x701)], false),
            // the element's own class is not above it
            (&[Tag(DIV)], &[Class(0x100)], false),
            // a tag or anything at all is not looked for
            (&[Tag(DIV)], &[Tag(3), Anything], true),
            (&[Tag(DIV)], &[Tag(3), Class(0x701)], false),
            // the engine gets to look at a state before it says no
            (&[Tag(DIV)], &[Other, Class(0x701)], true),
            (&[Tag(DIV)], &[Class(0x701), Other], false),
            (&[Tag(DIV), Other], &[Class(0x701)], true),
            (&[Class(0x100)], &[Class(0x701)], false),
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
        let mut picked = Vec::new();
        let above = OnceCell::new();
        sorted.pick(&ELEMENT, &above, || panic!("nobody asked"), &mut picked);
        assert_eq!(picked, [0]);

        // and then only once for all of the element's lists
        sorted.file(2, [Tag(DIV)], [Class(0x700)]);
        sorted.pick(&ELEMENT, &above, Above::anything, &mut picked);
        assert_eq!(picked, [0, 2]);
        sorted.pick(&ELEMENT, &above, || panic!("asked again"), &mut picked);
        assert_eq!(picked, [0, 2]);
    }

    #[test]
    fn all_may_be_above_where_nobody_knows() {
        let mut sorted = Sorted::default();
        sorted.file(0, [Tag(DIV)], [Class(0x700), Name(0x123)]);
        let mut picked = Vec::new();
        sorted.pick(&ELEMENT, &OnceCell::new(), Above::anything, &mut picked);
        assert_eq!(picked, [0]);
        sorted.pick(&ELEMENT, &OnceCell::new(), Above::none, &mut picked);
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
    }
}
