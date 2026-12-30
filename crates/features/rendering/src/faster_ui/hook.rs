//! The page engine's search for the rules of an element, at each known
//! build's own spots. Its loops over a list of rules go to a function here,
//! which picks the rules an element may have and hands those to the engine.
//! The lists it sorts for that are sorted anew after the engine has put a
//! rule into any or taken one out.

#![expect(
    unsafe_code,
    reason = "the hooks this fix has in the engine behind the game's pages, and its elements and rules"
)]

mod read;
mod stub;

use std::cell::RefCell;
use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use engine::guard::guard;
use engine::patch::{Cave, Image, PatchError, jump_instead, overwrite};
use engine::process;
use game::{Unknown, running};

use super::places::{Change, LIBRARY, Places, RULE_LAST, START_LEN};
use super::rules::{Sorted, may_fit};
use read::{Kinds, above, above_conditions, place, read_conditions, read_element};

/// The engine's holding of an element against one rule. It may throw, and an
/// exception of its own passes through the mod's frame to its handler.
type Rule = unsafe extern "system-unwind" fn(known: usize, rule: usize);

/// What stands in the place of a loop, with the list, its end and what the
/// engine knows of the element.
type Rules = unsafe extern "system-unwind" fn(first: usize, end: usize, known: usize);

/// Putting a rule into a sheet's lists or taking one out.
type Changing =
    unsafe extern "system-unwind" fn(sheet: usize, rule: usize, more: usize, last: usize) -> usize;

struct Own {
    rule: Rule,
    changing: [Changing; 2],
    kinds: Kinds,
}

/// Set before any call reaches the mod.
static ENGINE: OnceLock<Own> = OnceLock::new();

/// Whether the engine's own way is asked for.
static RESTS: AtomicBool = AtomicBool::new(false);

/// How often a rule was put into a list or taken out of one.
static CHANGES: AtomicU64 = AtomicU64::new(0);

/// The lists gone through, the rules in them and those handed to the engine.
static COUNTS: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

/// The lists one thread has sorted. The engine looks for rules on several, and
/// one that has its own never waits for another.
#[derive(Default)]
struct Kept {
    /// What `CHANGES` was as they were sorted.
    changes: u64,
    /// By where a list starts and ends, and none for one gone through once. A
    /// page that is being built may change its rules after each search, and
    /// sorting would cost more than it saves.
    lists: HashMap<(usize, usize), Option<Sorted>>,
    /// Room for the places picked, taken along from one search to the next.
    picked: Vec<u32>,
}

thread_local! {
    static KEPT: RefCell<Kept> = RefCell::default();
}

/// Why the pages' rules are searched as the engine does it.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error(transparent)]
    Game(#[from] Unknown),
    #[error("the mod does not know how {0} finds the styles of its pages")]
    NotOnThisBuild(&'static str),
    #[error("the game has no {LIBRARY}")]
    NoLibrary,
    #[error("{LIBRARY} is not the one the game came with")]
    OtherLibrary,
    #[error("the pages' styles are already looked after")]
    AlreadyInstalled,
    #[error(transparent)]
    Patch(#[from] PatchError),
}

/// Checks the build, the library and every byte, then stands in front of the
/// search.
pub fn install() -> Result<(), InstallError> {
    // the first install changed the bytes checked below
    if ENGINE.get().is_some() {
        return Err(InstallError::AlreadyInstalled);
    }
    let (_, version) = running()?;
    let places = Places::of(version).ok_or(InstallError::NotOnThisBuild(version.name()))?;
    let library = process::modules()
        .into_iter()
        .find(|module| module.name().eq_ignore_ascii_case(LIBRARY))
        .ok_or(InstallError::NoLibrary)?;
    install_in(Image::of(&library), places)
}

fn install_in(image: Image, places: &Places) -> Result<(), InstallError> {
    if image.stamp() != Some(places.stamp) {
        return Err(InstallError::OtherLibrary);
    }
    image.check(&places.runs())?;
    let ours: Rules = on_rules;
    let rules = Cave::to(image, ours as usize)?;
    let [add, remove] = &places.changes;
    let [on_add, on_remove]: [Changing; 2] = [on_change::<0>, on_change::<1>];
    let own = Own {
        // SAFETY: the checked bytes of both loops call it with what the engine knows in rcx and the rule in rdx, and read nothing it answers.
        rule: unsafe { std::mem::transmute::<usize, Rule>(image.at(places.rule)?) },
        changing: [start_again(image, add)?, start_again(image, remove)?],
        kinds: Kinds {
            own_name: image.at(places.own_name)?,
        },
    };
    let sites = places
        .loops
        .into_iter()
        .zip(&places.loop_bytes)
        .map(|(site, own)| {
            let code = stub::loop_call(image.at(site)?, rules.address());
            Ok((site, own, code.ok_or(PatchError::OutOfReach)?))
        })
        .collect::<Result<Vec<_>, PatchError>>()?;
    if ENGINE.set(own).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    // first what keeps the lists right, then what uses them
    for (change, ours) in [(add, on_add), (remove, on_remove)] {
        let cave = Cave::to(image, ours as usize)?;
        jump_instead(image, change.function, &change.start(), cave.address())?;
    }
    for (site, own, code) in sites {
        overwrite(image, site, own, &code)?;
    }
    Ok(())
}

/// The engine's own function, with its first instructions in a cave.
fn start_again(image: Image, change: &Change) -> Result<Changing, PatchError> {
    let behind = change.function.checked_add(START_LEN);
    let behind = image.at(behind.ok_or(PatchError::OutOfReach)?)?;
    let cave = Cave::with(image, &stub::own(&change.start(), behind))?;
    // SAFETY: the cave has the function's checked first instructions and goes on behind them, so it is the engine's own function, which takes a sheet, a rule and at most one thing more.
    Ok(unsafe { std::mem::transmute::<usize, Changing>(cave.address()) })
}

/// Asks for the engine's own way, or for the mod's again, for a test that
/// holds one against the other.
pub fn rest(rests: bool) {
    RESTS.store(rests, Ordering::Relaxed);
}

/// The lists gone through so far, the rules in them and how many of those
/// went on to the engine.
pub fn counts() -> [u64; 3] {
    COUNTS.each_ref().map(|count| count.load(Ordering::Relaxed))
}

/// The engine puts a rule into a list, or takes one out.
unsafe extern "system-unwind" fn on_change<const WHICH: usize>(
    sheet: usize,
    rule: usize,
    more: usize,
    last: usize,
) -> usize {
    // no thread looks for rules while the engine changes them
    CHANGES.fetch_add(1, Ordering::Release);
    match ENGINE.get().and_then(|own| own.changing.get(WHICH)) {
        // SAFETY: the engine's own function with the arguments it passed.
        Some(changing) => unsafe { changing(sheet, rule, more, last) },
        None => 0,
    }
}

/// The engine has a list of rules to hold an element against.
unsafe extern "system-unwind" fn on_rules(first: usize, end: usize, known: usize) {
    let Some(own) = ENGINE.get() else {
        return;
    };
    let rules = end.wrapping_sub(first) / size_of::<usize>();
    let picked = if RESTS.load(Ordering::Relaxed) {
        None
    } else {
        // SAFETY: the list, what the engine knows and all they lead to are the engine's own, and it goes through them the same way.
        guard(None, || unsafe { pick(own.kinds, first, end, known) })
    };
    let hand_on = |place_in_list: usize| {
        // SAFETY: the list has a pointer to a rule at each of its places.
        let rule = unsafe { rule_at(first, place_in_list) };
        // SAFETY: the engine's own function with what its loop passed it.
        unsafe { (own.rule)(known, rule) };
    };
    let asked = if let Some(picked) = picked {
        let places = picked.iter().filter_map(|&at| usize::try_from(at).ok());
        places.for_each(hand_on);
        let asked = picked.len();
        guard((), || KEPT.with_borrow_mut(|kept| kept.picked = picked));
        asked
    } else {
        (0..rules).for_each(hand_on);
        rules
    };
    for (count, more) in COUNTS.iter().zip([1, rules, asked]) {
        count.fetch_add(u64::try_from(more).unwrap_or(0), Ordering::Relaxed);
    }
}

/// The places of the rules the element may have, in the list's order. None
/// where all have to go to the engine.
///
/// # Safety
/// From `first` to `end` lie pointers to rules of the engine's, and `known`
/// is what it knows of one of its elements. All live, and nothing changes
/// them meanwhile.
unsafe fn pick(kinds: Kinds, first: usize, end: usize, known: usize) -> Option<Vec<u32>> {
    // SAFETY: what the engine knows starts with a pointer to where it keeps the element, as its checked own function reads it.
    let kept_at = unsafe { place::<usize>(known, 0).read() };
    // SAFETY: as above.
    let address = unsafe { place::<usize>(kept_at, 0).read() };
    // SAFETY: the element is alive for the call.
    let element = unsafe { read_element(kinds, address) }?;
    KEPT.with_borrow_mut(|kept| {
        let changes = CHANGES.load(Ordering::Acquire);
        if kept.changes != changes {
            kept.changes = changes;
            kept.lists.clear();
        }
        let list = match kept.lists.entry((first, end)) {
            Entry::Vacant(new) => {
                new.insert(None);
                return None;
            }
            Entry::Occupied(known) => known.into_mut(),
        };
        // SAFETY: the caller vouches for the list.
        let sorted = list.get_or_insert_with(|| unsafe { sort(first, end) });
        let mut picked = std::mem::take(&mut kept.picked);
        // SAFETY: the caller vouches for the element, and so for all it lies in.
        sorted.pick(&element, || unsafe { above(kinds, address) }, &mut picked);
        picked.retain(|&at| {
            // SAFETY: the list has a pointer to a rule at each of its places.
            let rule = unsafe { rule_at(first, usize::try_from(at).unwrap_or(0)) };
            // SAFETY: the caller vouches for the rule, whose last part lies in it.
            let conditions = unsafe { read_conditions(rule.wrapping_add(RULE_LAST)) };
            may_fit(conditions, &element)
        });
        Some(picked)
    })
}

/// # Safety
/// From `first` to `end` lie pointers to rules of the engine's that live.
unsafe fn sort(first: usize, end: usize) -> Sorted {
    let mut sorted = Sorted::default();
    let rules = end.wrapping_sub(first) / size_of::<usize>();
    for (place_in_list, at) in (0..rules).zip(0..) {
        // SAFETY: the caller vouches for the list.
        let last = unsafe { rule_at(first, place_in_list) }.wrapping_add(RULE_LAST);
        // SAFETY: the caller vouches for the rule, whose last part lies in it.
        let own = unsafe { read_conditions(last) };
        // SAFETY: as above, and the last part has the way to those above.
        let above = unsafe { above_conditions(last) };
        sorted.file(at, own, above);
    }
    sorted
}

/// The address of the rule at a place in a list.
///
/// # Safety
/// The list has that many rules and one more.
unsafe fn rule_at(first: usize, place_in_list: usize) -> usize {
    let at = place_in_list.wrapping_mul(size_of::<usize>());
    // SAFETY: the caller vouches for the list.
    unsafe { place::<usize>(first, at).read() }
}

#[cfg(test)]
mod tests;
