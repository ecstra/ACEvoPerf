use std::sync::Mutex;

use super::read::{Kinds, above, above_conditions, read_conditions, read_element};
use super::*;
use crate::faster_ui::places::{
    ELEMENT_CLASS_COUNT, ELEMENT_CLASSES, ELEMENT_FLAGS, ELEMENT_KIND_NAME, ELEMENT_NAME,
    ELEMENT_PARENT, ELEMENT_TAG, KIND_ANYTHING, KIND_CLASS, KIND_NAME, KIND_TAG, OWN_KINDS,
    PART_LEN, REACH_ABOVE, REACH_RIGHT_ABOVE, TABLE_KIND_NAME,
};
use crate::faster_ui::rules::{Condition, kind_name};

mod against_the_engine;

const DIV: u8 = 0x1C;
const OWN: u8 = OWN_KINDS[1];

/// A kind of condition the engine alone looks at.
const STATE: u8 = 5;

/// Where a function lies that answers with the name an element keeps, and one
/// whose answers are always the same.
const OWN_NAME: usize = 0x1234_5678;
const FIXED_NAME: usize = 0x1234_9ABC;

const KINDS: Kinds = Kinds {
    own_name: OWN_NAME,
    fixed_name: FIXED_NAME,
};

/// A text as the engine keeps each once, by its address. Two that share a bit
/// in what is known of an element could pass for one another, which costs the
/// engine a look and would have a test here fail once in a while. So each
/// lies where it has a bit of its own.
fn text(letters: &str) -> usize {
    static TEXTS: Mutex<Vec<(String, usize)>> = Mutex::new(Vec::new());
    let mut texts = TEXTS.lock().unwrap();
    if let Some((_, at)) = texts.iter().find(|(own, _)| own == letters) {
        return *at;
    }
    let kinds = ["ks-page", "ks-map", "ks-title", "ks-a"];
    let kinds = kinds.map(|kind| kind_name(kind.as_bytes()).unwrap());
    let kinds = kinds.map(|kind| Condition::OwnKind(kind).bit());
    let at = std::iter::repeat_with(|| {
        let own: &'static [u8] = [letters.as_bytes(), &[0]].concat().leak();
        own.as_ptr().expose_provenance()
    })
    .take(100)
    .find(|&at| {
        let bit = |at| Condition::Class(at).bit();
        !kinds.contains(&bit(at)) && texts.iter().all(|(_, other)| bit(*other) != bit(at))
    });
    texts.push((letters.to_owned(), at.unwrap()));
    at.unwrap()
}

/// Eight bytes at a time, so that all in it lies as the engine's.
#[derive(Default)]
struct Memory(Vec<u64>);

impl Memory {
    fn new(len: usize) -> Memory {
        Memory(vec![0; len.div_ceil(8)])
    }

    fn at(&self) -> usize {
        self.0.as_ptr().expose_provenance()
    }

    fn put(&mut self, at: usize, value: usize) {
        self.0[at / 8] = value as u64;
    }

    fn put_bytes(&mut self, at: usize, bytes: &[u8]) {
        for (at, byte) in (at..).zip(bytes) {
            self.0[at / 8] &= !(0xFF << (at % 8 * 8));
            self.0[at / 8] |= u64::from(*byte) << (at % 8 * 8);
        }
    }
}

/// An element laid out as the engine's, with all that lies beside it.
struct LaidElement {
    memory: Memory,
    _beside: Vec<Memory>,
}

struct Asked<'a> {
    tag: u8,
    kind: &'a str,
    name: &'a str,
    classes: &'a [&'a str],
}

impl LaidElement {
    /// `table` is its function table.
    fn new(asked: &Asked<'_>, parent: usize, table: usize) -> LaidElement {
        let mut memory = Memory::new(0x2B0);
        memory.put(0, table);
        memory.put(ELEMENT_FLAGS, 0xFF00_0000_0001);
        memory.put_bytes(ELEMENT_TAG, &[asked.tag, 0xEE]);
        memory.put(ELEMENT_PARENT, parent);
        memory.put(ELEMENT_NAME, text(asked.name));
        let mut classes = Memory::new(asked.classes.len() * 8);
        for (index, class) in asked.classes.iter().enumerate() {
            classes.put(index * 8, text(class));
        }
        // one that never had a class has no room for any
        let room = if asked.classes.is_empty() {
            0
        } else {
            classes.at()
        };
        memory.put(ELEMENT_CLASSES, room);
        memory.put(ELEMENT_CLASS_COUNT, 0xEEEE_0000_0000 | asked.classes.len());
        let mut beside = vec![classes];
        if asked.kind.len() <= 22 {
            let count = u8::try_from(asked.kind.len() * 2 + 1).unwrap();
            memory.put_bytes(ELEMENT_KIND_NAME, &[count]);
            memory.put_bytes(ELEMENT_KIND_NAME + 1, asked.kind.as_bytes());
        } else {
            let mut letters = Memory::new(asked.kind.len() + 1);
            letters.put_bytes(0, asked.kind.as_bytes());
            memory.put(ELEMENT_KIND_NAME, asked.kind.len() * 2);
            memory.put(ELEMENT_KIND_NAME + 0x10, letters.at());
            beside.push(letters);
        }
        LaidElement {
            memory,
            _beside: beside,
        }
    }

    fn at(&self) -> usize {
        self.memory.at()
    }
}

/// A function table whose elements keep the name of their kind, or have one
/// that is always the same.
fn table(answers: usize) -> Memory {
    let mut table = Memory::new(TABLE_KIND_NAME + 8);
    table.put(TABLE_KIND_NAME, answers);
    table
}

/// The page itself, which is an element by its flags and has a tag of a
/// page's own kinds.
fn laid_page(table: &Memory) -> LaidElement {
    let asked = Asked {
        tag: OWN_KINDS[0],
        kind: "",
        name: "",
        classes: &[],
    };
    let mut page = LaidElement::new(&asked, 0, table.at());
    page.memory.put(ELEMENT_FLAGS, 3);
    page
}

/// A condition as a test writes it, its kind, its value and the name of a
/// page's own kind.
type Wanted<'a> = (u8, usize, &'a str);

fn tag(tag: u8) -> Wanted<'static> {
    // what lies behind the tag's byte is no part of it
    (KIND_TAG, 0xAABB_CC00 | usize::from(tag), "")
}

fn class(name: &str) -> Wanted<'static> {
    (KIND_CLASS, text(name), "")
}

fn name(name: &str) -> Wanted<'static> {
    (KIND_NAME, text(name), "")
}

fn own_kind(tag: u8, name: &str) -> Wanted<'_> {
    (KIND_TAG, usize::from(tag), name)
}

/// One part of a rule, how it is reached and what it asks for.
type Above<'a> = (u8, &'a [Wanted<'a>]);

/// A rule laid out as the engine's, with all that lies beside it.
struct LaidRule {
    memory: Memory,
    _beside: Vec<Memory>,
}

impl LaidRule {
    fn new(last: &[Wanted<'_>], above: &[Above<'_>]) -> LaidRule {
        let mut beside = Vec::new();
        let mut memory = Memory::new(0xA0);
        lay_part(&mut memory, RULE_LAST, last, &mut beside);
        let mut parts = Memory::new(above.len() * PART_LEN);
        let mut reaches = Memory::new(above.len());
        for (index, (reach, part)) in above.iter().enumerate() {
            lay_part(&mut parts, index * PART_LEN, part, &mut beside);
            reaches.put_bytes(index, &[*reach]);
        }
        memory.put(RULE_LAST + 0x40, parts.at());
        memory.put(RULE_LAST + 0x48, 0x7_0000_0000 | above.len());
        memory.put(RULE_LAST + 0x50, reaches.at());
        memory.put(RULE_LAST + 0x58, above.len());
        beside.extend([parts, reaches]);
        LaidRule {
            memory,
            _beside: beside,
        }
    }

    fn at(&self) -> usize {
        self.memory.at()
    }

    fn last(&self) -> usize {
        self.at() + RULE_LAST
    }
}

fn lay_part(memory: &mut Memory, at: usize, wanted: &[Wanted<'_>], beside: &mut Vec<Memory>) {
    lay_condition(memory, at, wanted[0]);
    let mut others = Memory::new((wanted.len() - 1) * 0x30);
    for (index, wanted) in wanted[1..].iter().enumerate() {
        lay_condition(&mut others, index * 0x30, *wanted);
    }
    memory.put(at + 0x30, others.at());
    // what lies behind the count's four bytes is no part of it
    memory.put(at + 0x38, 0x9999_0000_0000 | (wanted.len() - 1));
    beside.push(others);
}

fn lay_condition(memory: &mut Memory, at: usize, (kind, value, own): Wanted<'_>) {
    memory.put(at, 0xDDDD_DD00 | usize::from(kind));
    memory.put(at + 8, value);
    memory.put(at + 0x10, text(own));
}

/// The elements held against a rule and the rules.
static HELD: Mutex<Vec<(usize, usize)>> = Mutex::new(Vec::new());

unsafe extern "system-unwind" fn own_rule(known: usize, rule: usize) {
    // SAFETY: what `own_search` knows of an element, which starts with where it keeps it.
    let kept_at = unsafe { place::<usize>(known, 0).read() };
    // SAFETY: as above.
    let element = unsafe { place::<usize>(kept_at, 0).read() };
    HELD.lock().unwrap().push((element, rule));
}

/// Answers with what it was passed, so that nothing gets lost on the way.
unsafe extern "system-unwind" fn own_adding(a: usize, b: usize, c: usize, d: usize) -> usize {
    a * 1_000 + b * 100 + c * 10 + d
}

unsafe extern "system-unwind" fn own_removing(a: usize, b: usize, _: usize, _: usize) -> usize {
    a * 10 + b
}

/// Goes through a sheet of one list, from `sheet` on to `end`.
unsafe extern "system-unwind" fn own_search(sheet: usize, element: usize, more: usize, end: usize) {
    assert_eq!(more, 7, "it gets what the engine was passed");
    let known = [(&raw const element).expose_provenance(), 5];
    // SAFETY: the test's own list of rules and element, laid out as the engine's.
    unsafe { on_rules(sheet, end, known.as_ptr().expose_provenance()) };
}

/// Rules, and whether a big red title in an open part of the page may have
/// each.
fn rules_for_the_open_title() -> Vec<(LaidRule, bool)> {
    let open: Above<'_> = (REACH_ABOVE, &[class("open")]);
    let shut: Above<'_> = (REACH_ABOVE, &[class("shut")]);
    let page: Above<'_> = (REACH_RIGHT_ABOVE, &[own_kind(OWN, "KS-Page")]);
    let anything = (KIND_ANYTHING, 0, "");
    vec![
        (LaidRule::new(&[tag(DIV)], &[]), true),
        (LaidRule::new(&[tag(DIV + 1)], &[]), false),
        (LaidRule::new(&[name("title"), class("red")], &[]), true),
        (LaidRule::new(&[name("other")], &[]), false),
        (LaidRule::new(&[anything, class("blue")], &[]), false),
        (LaidRule::new(&[class("big"), class("blue")], &[]), false),
        (LaidRule::new(&[class("big"), class("red")], &[open]), true),
        (LaidRule::new(&[tag(DIV)], &[shut]), false),
        (LaidRule::new(&[(STATE, 1, "")], &[open]), true),
        (LaidRule::new(&[(STATE, 1, "")], &[shut]), false),
        (LaidRule::new(&[own_kind(OWN, "ks-page")], &[]), false),
        (LaidRule::new(&[tag(DIV)], &[page]), true),
    ]
}

#[test]
fn only_the_rules_an_element_may_have_go_on_to_the_engine() {
    let own = Own {
        search: own_search,
        rule: own_rule,
        changing: [own_adding, own_removing],
        kinds: KINDS,
    };
    assert!(ENGINE.set(own).is_ok());
    assert!(matches!(install(), Err(InstallError::AlreadyInstalled)));

    let [own, fixed] = [OWN_NAME, FIXED_NAME].map(table);
    let page = laid_page(&fixed);
    let mut part = |class| {
        let asked = Asked {
            tag: OWN,
            kind: "ks-page",
            name: "",
            classes: &[class],
        };
        LaidElement::new(&asked, page.at(), own.at())
    };
    let [open_part, shut_part] = ["open", "shut"].map(&mut part);
    let asked = Asked {
        tag: DIV,
        kind: "",
        name: "title",
        classes: &["big", "red"],
    };
    let mut element = LaidElement::new(&asked, open_part.at(), 0);

    let rules = rules_for_the_open_title();
    let list: Vec<usize> = rules.iter().map(|(rule, _)| rule.at()).collect();
    let at = element.at();
    let run_for = |element: usize, list: &[usize]| {
        let first = list.as_ptr().expose_provenance();
        // SAFETY: a list of rules and an element laid out as the engine's, and stand ins for its own functions.
        unsafe { on_search(first, element, 7, first + size_of_val(list)) };
        std::mem::take(&mut *HELD.lock().unwrap())
    };
    let run = |list: &[usize]| run_for(at, list);
    let all: Vec<_> = list.iter().map(|rule| (at, *rule)).collect();
    let may: Vec<_> = rules
        .iter()
        .filter(|(_, may)| *may)
        .map(|(rule, _)| (at, rule.at()))
        .collect();
    // the first time through a list the engine does all of it
    assert_eq!(run(&list), all);
    assert_eq!(run(&list), may);
    assert_eq!(run(&list), may);
    let mut wanted = Totals {
        searches: 3,
        rules: 36,
        asked: 22,
        first: 1,
        unread: 0,
        empty: 0,
    };
    assert_eq!(totals(), wanted);

    // and all for an element it cannot read
    let asked = Asked {
        tag: OWN,
        kind: "ks-größe",
        name: "",
        classes: &[],
    };
    let unread = LaidElement::new(&asked, page.at(), own.at());
    assert_eq!(run_for(unread.at(), &list).len(), list.len());
    wanted = Totals {
        searches: 4,
        rules: 48,
        asked: 34,
        unread: 1,
        ..wanted
    };
    assert_eq!(totals(), wanted);

    // the element is moved into another, so what was above it no longer counts
    element.memory.put(ELEMENT_PARENT, shut_part.at());
    let moved: Vec<_> = [0, 2, 7, 9, 11].map(|place| (at, list[place])).into();
    assert_eq!(run(&list), moved);
    element.memory.put(ELEMENT_PARENT, open_part.at());
    assert_eq!(run(&list), may);
    assert_eq!(run(&[]), []);
    assert_eq!(run(&[]), []);

    // the lists are sorted anew once the engine has changed any
    // SAFETY: stand ins for the engine's own functions, which take any numbers.
    assert_eq!(unsafe { on_change::<0>(1, 2, 3, 4) }, 1_234);
    assert_eq!(run(&list), all);
    assert_eq!(run(&list), may);
    // SAFETY: as above.
    assert_eq!(unsafe { on_change::<1>(5, 6, 0, 0) }, 56);
    assert_eq!(run(&list), all);
    assert_eq!(run(&list), may);

    // the engine's own way holds it against each
    rest(true);
    assert_eq!(run(&list), all);
    rest(false);
    assert_eq!(run(&list), may);
}

#[test]
fn an_element_is_read_with_its_name_and_classes() {
    let bare = Asked {
        tag: DIV,
        kind: "",
        name: "",
        classes: &[],
    };
    let bare = LaidElement::new(&bare, 0, 0);
    // SAFETY: an element laid out as the engine's.
    let read = unsafe { read_element(KINDS, bare.at()) }.unwrap();
    assert_eq!((read.tag, read.kind, read.name), (DIV, None, None));
    assert_eq!(read.classes, []);

    let full = Asked {
        tag: 7,
        kind: "ks-of-no-meaning",
        name: "map",
        classes: &["a", "b", "c"],
    };
    let full = LaidElement::new(&full, 0, 0);
    // SAFETY: as above.
    let read = unsafe { read_element(KINDS, full.at()) }.unwrap();
    assert_eq!(
        (read.tag, read.kind, read.name),
        (7, None, Some(text("map")))
    );
    assert_eq!(read.classes, ["a", "b", "c"].map(text));
}

#[test]
fn an_own_kind_s_name_is_read_from_where_the_element_keeps_it() {
    let [own, fixed, other] = [OWN_NAME, FIXED_NAME, 0x1234_0000].map(table);
    let long = "ks-page-with-a-name-that-does-not-fit-within";
    let [longest, endless] = [256, 257].map(|len| "k".repeat(len));
    for (tag, kind, stands_for) in [
        (OWN_KINDS[0], "ks-page", kind_name(b"ks-page")),
        (OWN_KINDS[1], "ks-page", kind_name(b"ks-page")),
        (OWN, "KS-Page", kind_name(b"ks-page")),
        (OWN, "", kind_name(b"")),
        (OWN, long, kind_name(long.as_bytes())),
        (OWN, &longest, kind_name(longest.as_bytes())),
        (OWN, &endless, None),
        (OWN, "ks-größe", None),
    ] {
        let asked = Asked {
            tag,
            kind,
            name: "",
            classes: &[],
        };
        let element = LaidElement::new(&asked, 0, own.at());
        // SAFETY: an element laid out as the engine's.
        let read = unsafe { read_element(KINDS, element.at()) };
        assert_eq!(read.map(|read| read.kind), stands_for.map(Some), "{kind}");
    }
    // the page itself has a name no rule can ask for
    let mut page = laid_page(&fixed);
    // SAFETY: as above.
    let read = unsafe { read_element(KINDS, page.at()) }.unwrap();
    assert_eq!((read.tag, read.kind), (OWN_KINDS[0], None));
    // one that is named by a text elsewhere, and one that answers in another way
    page.memory.put(ELEMENT_FLAGS, 0x41);
    // SAFETY: as above.
    assert!(unsafe { read_element(KINDS, page.at()) }.is_none());
    let page = laid_page(&other);
    // SAFETY: as above.
    assert!(unsafe { read_element(KINDS, page.at()) }.is_none());
}

#[test]
fn all_an_element_lies_in_is_found_up_to_the_page() {
    let [own, fixed, other] = [OWN_NAME, FIXED_NAME, 0x1234_0000].map(table);
    let laid = |tag, kind, name, class, parent, table| {
        let asked = Asked {
            tag,
            kind,
            name,
            classes: &[class],
        };
        LaidElement::new(&asked, parent, table)
    };
    // whether something above `element` may meet `wanted`
    let has = |element: &LaidElement, wanted: Condition| {
        let mut sorted = Sorted::default();
        sorted.file(0, [Condition::Open], [wanted]);
        // SAFETY: an element laid out as the engine's.
        let read = unsafe { read_element(KINDS, element.at()) }.unwrap();
        let mut picked = Vec::new();
        // SAFETY: as above, and so are all it lies in.
        let look = || unsafe { above(KINDS, element.at()) };
        sorted.pick(&read, &OnceCell::new(), look, &mut picked);
        picked == [0]
    };

    // the way ends at the page itself, or at what is no element and has nothing to read above it
    let mut no_element = laid(DIV, "", "page", "page", 1, 0);
    no_element.memory.put(ELEMENT_FLAGS, 0xFF02);
    for top in [laid_page(&fixed), no_element] {
        let outer = laid(OWN, "ks-map", "", "outer", top.at(), own.at());
        let inner = laid(DIV, "", "inner", "list", outer.at(), 0);
        let element = laid(DIV, "", "self", "self", inner.at(), 0);
        let map = Condition::OwnKind(kind_name(b"ks-map").unwrap());
        assert!(has(&element, map));
        assert!(has(&element, Condition::Name(text("inner"))));
        for name in ["outer", "list"] {
            assert!(has(&element, Condition::Class(text(name))), "{name}");
        }
        for name in ["page", "self"] {
            assert!(!has(&element, Condition::Class(text(name))), "{name}");
        }
    }

    // above one whose name cannot be read there may be anything
    let odd = laid(OWN, "ks-odd", "", "odd", 0, other.at());
    let element = laid(DIV, "", "self", "self", odd.at(), 0);
    assert!(has(&element, Condition::Class(text("page"))));
    // and in one that lies in itself, which no page has, the way ends too
    let mut round = laid(DIV, "", "round", "round", 0, 0);
    let at = round.at();
    round.memory.put(ELEMENT_PARENT, at);
    assert!(has(&round, Condition::Class(text("page"))));
}

#[test]
fn a_rule_is_read_with_all_its_parts() {
    let endless = "k".repeat(300);
    let rule = LaidRule::new(
        &[
            (KIND_ANYTHING, 0, ""),
            tag(DIV),
            own_kind(OWN, "ks-A"),
            name("map"),
            class("big"),
            (STATE, 3, ""),
            own_kind(OWN, "ks-größe"),
            own_kind(OWN, &endless),
        ],
        &[
            (REACH_ABOVE, &[class("a"), name("b")]),
            (REACH_RIGHT_ABOVE, &[tag(3)]),
            // beside one another
            (2, &[class("c")]),
            (REACH_ABOVE, &[class("d")]),
        ],
    );
    // SAFETY: a rule laid out as the engine's.
    let last: Vec<_> = unsafe { read_conditions(rule.last()) }.collect();
    assert_eq!(
        last,
        [
            Condition::Open,
            Condition::Tag(DIV),
            Condition::OwnKind(kind_name(b"ks-a").unwrap()),
            Condition::Name(text("map")),
            Condition::Class(text("big")),
            Condition::Open,
            Condition::Open,
            Condition::Open,
        ]
    );
    // SAFETY: as above.
    let above: Vec<_> = unsafe { above_conditions(rule.last()) }.collect();
    assert_eq!(
        above,
        [
            Condition::Class(text("a")),
            Condition::Name(text("b")),
            Condition::Tag(3),
            Condition::Class(text("d")),
        ]
    );
    let alone = LaidRule::new(&[tag(DIV)], &[]);
    // SAFETY: as above.
    assert_eq!(unsafe { above_conditions(alone.last()) }.count(), 0);
}
