//! The engine's own search for the rules of an element, run on a made up page
//! before and after the mod stands in it. Run by hand, with the game's own
//! library.

use std::ffi::c_void;
use std::time::{Duration, Instant};

use base::game_build::Version;
use engine::sys::win32::LoadLibraryExW;

use super::*;
use crate::faster_ui::places::ELEMENT_CHILD_COUNT;

/// The engine's search, with a sheet, an element, one thing more and where
/// the rules found go.
type Search = unsafe extern "system-unwind" fn(usize, usize, usize, usize);

/// In the known build, the search, and the function tables of an element of a
/// page's own kind and of the page itself.
const SEARCH: usize = 0x3E_EC00;
const OWN_KIND_TABLE: usize = 0x62_33A8;
const PAGE_TABLE: usize = 0x63_5DB8;

/// In a sheet, its table of lists by class, the list of all others and the
/// page it is for.
const SHEET_CLASSES: usize = 0x80;
const SHEET_CLASS_SHIFT: usize = 0x90;
const SHEET_OTHERS: usize = 0x128;
const SHEET_OTHER_COUNT: usize = 0x130;
const SHEET_DOCUMENT: usize = 0x408;

/// Stands for no part of a page, where the engine notes which part has new
/// rules.
const NOWHERE: usize = usize::MAX;

/// A condition the engine answers by a bit of an element's flags, `:root`, and
/// the mod knows nothing of.
const UNKNOWN: Wanted<'static> = (5, 9, "");
const FLAG_OF_UNKNOWN: usize = 1 << 58;

/// How many slots a sheet's table has, and the most rules a list has room for.
const SLOTS: usize = 4_096;
const ROOM: usize = 8_192;

/// Numbers that look random and are the same in each run.
struct Numbers(u64);

impl Numbers {
    fn below(&mut self, most: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 >> 33).unwrap() % most
    }

    fn one_of<'a>(&mut self, all: &'a [String]) -> &'a str {
        &all[self.below(all.len())]
    }
}

fn load() -> Image {
    /// `LOAD_WITH_ALTERED_SEARCH_PATH`, which looks for what the library
    /// needs beside it.
    const BESIDE_IT: u32 = 8;
    let game = std::env::var_os("ACEVO_GAME_DIR").expect("ACEVO_GAME_DIR names the game folder");
    let path = std::path::Path::new(&game).join(LIBRARY);
    let wide: Vec<u16> = path
        .to_str()
        .unwrap()
        .encode_utf16()
        .chain(Some(0))
        .collect();
    // SAFETY: the path is a NUL terminated wide string that outlives the call.
    let module: *mut c_void =
        unsafe { LoadLibraryExW(wide.as_ptr(), std::ptr::null_mut(), BESIDE_IT) };
    assert!(!module.is_null(), "the pages' engine loads");
    let library = process::modules()
        .into_iter()
        .find(|own| own.base == module.addr())
        .unwrap();
    Image::of(&library)
}

struct Names {
    classes: Vec<String>,
    ids: Vec<String>,
    kinds: Vec<String>,
}

/// A page some twelve deep, every element behind the one it lies in, and the
/// first in the page itself.
fn page(numbers: &mut Numbers, names: &Names, table: usize, document: usize) -> Vec<LaidElement> {
    let mut page: Vec<LaidElement> = Vec::new();
    for index in 0..400_usize {
        let parent = match index {
            0 => document,
            _ => page[index - 1 - numbers.below(index.min(24))].at(),
        };
        let classes: Vec<_> = (0..numbers.below(5))
            .map(|_| numbers.one_of(&names.classes))
            .collect();
        let own = numbers.below(4) == 0;
        let asked = Asked {
            tag: if own { OWN } else { usual_tag(numbers) },
            kind: if own {
                numbers.one_of(&names.kinds)
            } else {
                ""
            },
            name: if numbers.below(4) == 0 {
                numbers.one_of(&names.ids)
            } else {
                ""
            },
            classes: &classes,
        };
        let mut element = LaidElement::new(&asked, parent, table);
        element.memory.put(0x38, document);
        if numbers.below(2) == 0 {
            element.memory.put(ELEMENT_FLAGS, FLAG_OF_UNKNOWN | 1);
        }
        page.push(element);
    }
    page
}

/// Half of all are of one, as `div` is in the game's pages.
fn usual_tag(numbers: &mut Numbers) -> u8 {
    u8::try_from(numbers.below(12) * numbers.below(2)).unwrap()
}

/// What a rule's last part starts with, as often as in the game's sheets.
fn wanted_first<'a>(numbers: &mut Numbers, names: &'a Names) -> Wanted<'a> {
    match numbers.below(100) {
        0 => (KIND_ANYTHING, 0, ""),
        1..3 => UNKNOWN,
        3..32 => tag(usual_tag(numbers)),
        32..69 => own_kind(OWN, numbers.one_of(&names.kinds)),
        _ => name(numbers.one_of(&names.ids)),
    }
}

/// Any other condition of a rule.
fn wanted<'a>(numbers: &mut Numbers, names: &'a Names) -> Wanted<'a> {
    match numbers.below(100) {
        0 => (KIND_ANYTHING, 0, ""),
        1..12 => UNKNOWN,
        12..16 => tag(usual_tag(numbers)),
        16..30 => own_kind(OWN, numbers.one_of(&names.kinds)),
        30..40 => name(numbers.one_of(&names.ids)),
        _ => class(numbers.one_of(&names.classes)),
    }
}

/// A rule as the game's sheets have them, with up to three parts above.
fn rule(numbers: &mut Numbers, names: &Names, first: Wanted<'_>) -> LaidRule {
    let mut last = vec![first];
    if numbers.below(3) == 0 {
        last.push(wanted(numbers, names));
    }
    // the engine keeps a rule of one condition alone elsewhere
    let fewest = usize::from(last.len() == 1);
    let parts: Vec<_> = (0..numbers.below(4).max(fewest))
        .map(|_| {
            let reach = u8::try_from(numbers.below(2)).unwrap();
            let count = 1 + numbers.below(2);
            let part: Vec<_> = (0..count).map(|_| wanted(numbers, names)).collect();
            (reach, part)
        })
        .collect();
    let above: Vec<_> = parts
        .iter()
        .map(|(reach, part)| (*reach, &part[..]))
        .collect();
    let mut rule = LaidRule::new(&last, &above);
    // its weight, which the engine hands on
    rule.memory.put(0x10, numbers.below(1 << 30));
    rule
}

/// A sheet with a list for each class and one for all others, in the engine's
/// own layout.
struct Sheet {
    memory: Memory,
    _slots: Memory,
    _lists: Vec<Memory>,
}

fn sheet(others: &[usize], by_class: &[(usize, Vec<usize>)], document: usize) -> Sheet {
    let shift = 64 - SLOTS.ilog2();
    let wants = |class: usize| (class as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> shift;
    let mut sorted: Vec<_> = by_class.iter().collect();
    sorted.sort_by_key(|(class, _)| wants(*class));
    // each as near behind the slot it wants as the ones before it leave room
    let mut slots = Memory::new((SLOTS + 64) * 32);
    for slot in 0..SLOTS + 64 {
        slots.put_bytes(slot * 32, &[0xFF]);
    }
    let mut lists = Vec::new();
    let mut next = 0;
    for (class, rules) in sorted {
        let want = usize::try_from(wants(*class)).unwrap();
        let slot = next.max(want);
        next = slot + 1;
        let mut list = Memory::new(rules.len() * 8);
        for (index, rule) in rules.iter().enumerate() {
            list.put(index * 8, *rule);
        }
        slots.put_bytes(slot * 32, &[u8::try_from(slot - want).unwrap()]);
        slots.put(slot * 32 + 8, *class);
        slots.put(slot * 32 + 16, list.at());
        slots.put(slot * 32 + 24, rules.len());
        lists.push(list);
    }
    let mut list = Memory::new(ROOM * 8);
    for (index, rule) in others.iter().enumerate() {
        list.put(index * 8, *rule);
    }
    let mut memory = Memory::new(0x800);
    memory.put(SHEET_CLASSES, slots.at());
    memory.put(SHEET_CLASSES + 8, 1 << 20);
    memory.put_bytes(SHEET_CLASS_SHIFT, &[u8::try_from(shift).unwrap(), 63]);
    memory.put(SHEET_OTHERS, list.at());
    memory.put(SHEET_OTHER_COUNT, (ROOM << 32) | others.len());
    memory.put(SHEET_DOCUMENT, document);
    memory.put(SHEET_DOCUMENT + 8, NOWHERE);
    lists.push(list);
    Sheet {
        memory,
        _slots: slots,
        _lists: lists,
    }
}

/// What the search finds for each element, three numbers for each rule, and
/// how long it takes for all. Before each one `between` is read, which leaves
/// nothing of the page in the processor's caches where it is large, as the
/// game does from one element to the next.
fn search_all(search: Search, made: &Made, between: &[u64]) -> (Vec<Vec<u64>>, Duration) {
    let room = Memory::new(ROOM * 24);
    let mut took = Duration::ZERO;
    let found = made
        .page
        .iter()
        .map(|element| {
            std::hint::black_box(between.iter().step_by(8).fold(0, |all, one| all ^ one));
            let mut answer = [room.at() as u64, (ROOM as u64) << 32];
            let started = Instant::now();
            // SAFETY: a sheet, an element and room for the answer laid out as the engine's.
            unsafe {
                search(
                    made.sheet.memory.at(),
                    element.at(),
                    0,
                    (&raw mut answer).expose_provenance(),
                );
            }
            took += started.elapsed();
            let count = usize::try_from(answer[1] & 0xFFFF_FFFF).unwrap();
            // SAFETY: the engine filled in so many of three numbers each.
            unsafe { std::slice::from_raw_parts(place::<u64>(room.at(), 0), count * 3) }.to_vec()
        })
        .collect();
    (found, took)
}

/// A page and a sheet for it, with all their rules.
struct Made {
    page: Vec<LaidElement>,
    sheet: Sheet,
    others: Vec<LaidRule>,
    _by_class: Vec<LaidRule>,
}

/// With so many classes and so many rules for each. The fewer classes there
/// are, the more rules fit an element.
fn made(classes: usize, each: usize, table: usize, document: usize) -> Made {
    let mut numbers = Numbers(0x9E37_79B9_7F4A_7C15);
    let all = |what: &str, count| {
        (0..count)
            .map(|at| format!("{what}{at}"))
            .collect::<Vec<_>>()
    };
    let names = Names {
        classes: all("class", classes),
        ids: all("name", classes / 3),
        kinds: all("ks-Kind", 138),
    };
    let page = page(&mut numbers, &names, table, document);
    let others: Vec<_> = (0..2_273)
        .map(|_| {
            let first = wanted_first(&mut numbers, &names);
            rule(&mut numbers, &names, first)
        })
        .collect();
    let mut by_class = Vec::new();
    let mut lists = Vec::new();
    for own in &names.classes {
        let rules: Vec<_> = (0..each)
            .map(|_| rule(&mut numbers, &names, class(own)))
            .collect();
        lists.push((text(own), rules.iter().map(LaidRule::at).collect()));
        by_class.extend(rules);
    }
    let others_at: Vec<_> = others.iter().map(LaidRule::at).collect();
    let sheet = sheet(&others_at, &lists, document);
    Made {
        page,
        sheet,
        others,
        _by_class: by_class,
    }
}

/// What brings a text of a page in step with the value it is bound to.
type InStep = unsafe extern "system-unwind" fn(usize);
const IN_STEP: usize = 0x12_E380;

/// The first two bytes of each text an element was given, its length and its
/// first letter.
static GIVEN: Mutex<Vec<[u8; 2]>> = Mutex::new(Vec::new());

/// A value with a text, one letter that lies in the text itself.
unsafe extern "system-unwind" fn has_a_text(_: usize, text: *mut [u8; 3]) -> bool {
    // SAFETY: the engine's own empty text, which has room for 22 letters.
    unsafe { text.write([3, b'x', 0]) };
    true
}

unsafe extern "system-unwind" fn has_none(_: usize, _: *mut [u8; 3]) -> bool {
    false
}

unsafe extern "system-unwind" fn text_now(_: usize, text: *mut [u8; 2]) -> *mut [u8; 2] {
    // SAFETY: the engine's own room for a text, an empty one.
    unsafe { text.write([1, 0]) };
    text
}

unsafe extern "system-unwind" fn give_text(_: usize, text: *const [u8; 2]) {
    // SAFETY: the engine's own text.
    GIVEN.lock().unwrap().push(unsafe { text.read() });
}

/// What an element with so much in it is given, bound to a value that has a
/// text or none.
fn given(in_step: InStep, has_text: bool, children: usize) -> Vec<[u8; 2]> {
    type Value = unsafe extern "system-unwind" fn(usize, *mut [u8; 3]) -> bool;
    let value: Value = if has_text { has_a_text } else { has_none };
    let (now, give): (
        unsafe extern "system-unwind" fn(usize, *mut [u8; 2]) -> *mut [u8; 2],
        unsafe extern "system-unwind" fn(usize, *const [u8; 2]),
    ) = (text_now, give_text);
    let [mut value_table, mut element_table] = [0x30, 0x100].map(Memory::new);
    value_table.put(0x28, value as usize);
    element_table.put(0xE8, now as usize);
    element_table.put(0xF8, give as usize);
    let [mut values, mut node, mut element] = [8, 0x48, 0x2B0].map(Memory::new);
    values.put(0, value_table.at());
    node.put(0x40, values.at());
    element.put(0, element_table.at());
    element.put(ELEMENT_CHILD_COUNT, 0x5_0000_0000 | children);
    let mut bound = Memory::new(0x18);
    bound.put(8, node.at());
    bound.put(0x10, element.at());
    // SAFETY: a text's binding with its value and its element, as far as the engine looks at them.
    unsafe { in_step(bound.at()) };
    std::mem::take(&mut *GIVEN.lock().unwrap())
}

#[test]
#[ignore = "needs the game's own libraries through ACEVO_GAME_DIR, run by hand with --ignored"]
#[expect(clippy::print_stdout, reason = "what a run by hand is for")]
fn the_mod_finds_the_rules_the_engine_finds() {
    let image = load();
    let places = Places::of(Version::V0_10_2).unwrap();
    // SAFETY: the function of the known build that has the text the mod keeps empty.
    let in_step = unsafe { std::mem::transmute::<usize, InStep>(image.at(IN_STEP).unwrap()) };
    let (empty, letter) = ([1, 0], [3, b'x']);
    assert_eq!(given(in_step, true, 0), [letter]);
    assert_eq!(given(in_step, false, 2), [empty]);
    // the engine's own way, for an element that is empty already
    assert_eq!(given(in_step, false, 0), [empty]);
    // SAFETY: the search of the known build, whose bytes the install below checks.
    let search = unsafe { std::mem::transmute::<usize, Search>(image.at(SEARCH).unwrap()) };
    // the page itself is what every element lies in at last, and one too by its flags
    let mut document = Memory::new(0x2000);
    let at = document.at();
    document.put(0, image.at(PAGE_TABLE).unwrap());
    document.put(ELEMENT_FLAGS, 3);
    document.put(ELEMENT_TAG, usize::from(OWN_KINDS[0]));
    document.put(ELEMENT_NAME, text(""));
    document.put(0x38, at);
    document.put(0x248, at);
    // where it notes them, with room for all
    let noted = Memory::new(64 * 8);
    document.put(0x228, noted.at());
    document.put(0x230, 64);
    let table = image.at(OWN_KIND_TABLE).unwrap();
    let large = vec![1; 24 << 17];
    let cases = [(120, 20), (1_500, 3)].map(|(classes, each)| {
        let made = made(classes, each, table, at);
        search_all(search, &made, &[]);
        let engine = search_all(search, &made, &[]);
        let took = search_all(search, &made, &large).1;
        (made, engine, took)
    });

    install_in(image, places).unwrap();
    assert_eq!(given(in_step, true, 0), [letter]);
    assert_eq!(given(in_step, false, 2), [empty]);
    assert_eq!(totals().empty, 0);
    assert_eq!(given(in_step, false, 0), [[0; 2]; 0]);
    assert_eq!(totals().empty, 1);

    // where the engine's two calls of its search go now
    let search: Search = on_search;
    for (made, (engine, engine_took), engine_cold) in &cases {
        let found: usize = engine.iter().map(|own| own.len() / 3).sum();
        assert!(found > 400, "only {found} rules fit");
        // the first time through a list all of it is the engine's
        assert_eq!(search_all(search, made, &[]).0, *engine);
        assert_eq!(search_all(search, made, &[]).0, *engine);
        let before = totals();
        let ours_took = search_all(search, made, &[]).1;
        let now = totals();
        assert_eq!((now.first, now.unread), (before.first, 0));
        println!(
            "{found} rules found among {}, the engine asked for {} of them, {engine_took:?} without the mod, {ours_took:?} with it",
            now.rules - before.rules,
            now.asked - before.asked
        );
        let ours_cold = search_all(search, made, &large).1;
        println!("  from cold caches {engine_cold:?} without the mod, {ours_cold:?} with it");
    }

    // the engine takes a rule out, and puts it in again behind all others
    let [add, remove] = &places.changes;
    let (made, (before, _), _) = &cases[0];
    // one that fits something, and that the engine keeps in this list
    let gone = made.others.iter().find(|rule| {
        let parts = rule.memory.0[(RULE_LAST + 0x48) / 8] & 0xFF;
        let fits = |own: &Vec<u64>| own.chunks(3).any(|one| one[0] == rule.at() as u64);
        parts > 0 && before.iter().any(fits)
    });
    let gone = gone.unwrap().at();
    let has_it = |found: &[Vec<u64>]| found.iter().any(|own| own.contains(&(gone as u64)));
    for (function, there) in [(remove.function, false), (add.function, true)] {
        let function = image.at(function).unwrap();
        // SAFETY: the engine's own function, which goes through the mod's.
        let change = unsafe { std::mem::transmute::<usize, Changing>(function) };
        // SAFETY: a sheet and a rule laid out as the engine's, with room for one more.
        unsafe { change(made.sheet.memory.at(), gone, 1, 0) };
        search_all(search, made, &[]);
        let (ours, _) = search_all(search, made, &[]);
        rest(true);
        let (engine, _) = search_all(search, made, &[]);
        rest(false);
        assert_eq!(ours, engine);
        assert_eq!(has_it(&ours), there);
    }
}
