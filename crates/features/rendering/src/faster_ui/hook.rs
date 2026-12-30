//! The page engine's search for the rules of an element, at each known
//! build's own spots. Its loops over a list of rules go to a function here,
//! which picks the rules an element may have and hands those to the engine.
//! The lists it sorts for that are sorted anew after the engine has put a
//! rule into any or taken one out. And a text that is empty is not set to an
//! empty one again, each page runs a script of the mod's before its own, and
//! a thread that waits for something else leaves the pages' job alone.

#![expect(
    unsafe_code,
    reason = "the hooks this fix has in the engine behind the game's pages, and its elements and rules"
)]

pub mod page_job;
mod read;
mod script;
mod stub;

use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use engine::guard::guard;
use engine::patch::{Cave, Image, PatchError, jump_instead, overwrite, redirect_call};
use engine::process;
use game::{Unknown, running};

use super::places::{Change, EMPTY_TEXT_LEN, LIBRARY, Places, RULE_LAST, START_LEN};
use super::rules::{Sorted, Traits};
use read::{Kinds, above, above_conditions, place, read_conditions, read_element};

/// The engine's search for the rules of an element in a sheet, with one thing
/// more and where the rules found go. It may throw, and an exception of its
/// own passes through the mod's frame to its handler.
type Search =
    unsafe extern "system-unwind" fn(sheet: usize, element: usize, more: usize, found: usize);

/// The engine's holding of an element against one rule, which may throw too.
type Rule = unsafe extern "system-unwind" fn(known: usize, rule: usize);

/// What stands in the place of a loop, with the list, its end and what the
/// engine knows of the element.
type Rules = unsafe extern "system-unwind" fn(first: usize, end: usize, known: usize);

/// Putting a rule into a sheet's lists or taking one out.
type Changing =
    unsafe extern "system-unwind" fn(sheet: usize, rule: usize, more: usize, last: usize) -> usize;

struct Own {
    search: Search,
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

/// What was searched, for the summary at the end of the log.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Totals {
    /// How often an element's rules were searched in a sheet.
    pub searches: u64,
    /// The rules in the lists that were gone through for that, and how many
    /// of them went on to the engine.
    pub rules: u64,
    pub asked: u64,
    /// The lists of which all went on to it, those gone through for the first
    /// time and those for an element the mod cannot read.
    pub first: u64,
    pub unread: u64,
    /// How often an empty text was left as it was.
    pub empty: u64,
}

/// `Totals`, in its order, up to its last.
static COUNTS: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];

/// The last of `Totals`, which the code in the engine counts itself.
static EMPTY_TEXTS: AtomicU64 = AtomicU64::new(0);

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
    /// What is above the element whose rules are searched now, from its first
    /// list that needs it to its last.
    above: OnceCell<Traits>,
}

/// Which rules of a list go on to the engine.
enum Picked {
    /// Those at these places.
    Only(Vec<u32>),
    /// All, since the list was not gone through before.
    AllOfNew,
    /// All, since the mod cannot read the element.
    AllUnread,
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
    let (game, version) = running()?;
    let places = Places::of(version).ok_or(InstallError::NotOnThisBuild(version.name()))?;
    let library = process::modules()
        .into_iter()
        .find(|module| module.name().eq_ignore_ascii_case(LIBRARY))
        .ok_or(InstallError::NoLibrary)?;
    let library = Image::of(&library);
    game.check(&places.game_runs())?;
    install_in(library, places)?;
    script::install(game, library, places)?;
    page_job::install(game, places)
}

fn install_in(image: Image, places: &Places) -> Result<(), InstallError> {
    if image.stamp() != Some(places.stamp) {
        return Err(InstallError::OtherLibrary);
    }
    image.check(&places.runs())?;
    let (ours, our_search): (Rules, Search) = (on_rules, on_search);
    let rules = Cave::to(image, ours as usize)?;
    let search = Cave::to(image, our_search as usize)?;
    let [add, remove] = &places.changes;
    let [on_add, on_remove]: [Changing; 2] = [on_change::<0>, on_change::<1>];
    let own = Own {
        // SAFETY: both checked calls of it pass these four and read nothing it answers.
        search: unsafe { std::mem::transmute::<usize, Search>(image.at(places.search)?) },
        // SAFETY: the checked bytes of both loops call it with what the engine knows in rcx and the rule in rdx, and read nothing it answers.
        rule: unsafe { std::mem::transmute::<usize, Rule>(image.at(places.rule)?) },
        changing: [start_again(image, add)?, start_again(image, remove)?],
        kinds: Kinds {
            own_name: image.at(places.own_name)?,
            fixed_name: image.at(places.fixed_name)?,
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
    for call in places.search_calls {
        redirect_call(image, call, places.search, search.address())?;
    }
    for (site, own, code) in sites {
        overwrite(image, site, own, &code)?;
    }
    keep_empty_texts(image, places)
}

/// Has a text that is empty stay as it is, where the engine sets it to an
/// empty one again in every frame. That had the element styled and laid out
/// anew each time, on the map one for each player of the server.
fn keep_empty_texts(image: Image, places: &Places) -> Result<(), InstallError> {
    let own = places.empty_text_bytes.get(..EMPTY_TEXT_LEN);
    let on = places.empty_text.checked_add(EMPTY_TEXT_LEN);
    let (Some(own), Some(on)) = (own, on) else {
        return Err(PatchError::OutOfReach.into());
    };
    let cave = Cave::reserve(image, stub::KEEP_EMPTY_LEN)?;
    let kept = (&raw const EMPTY_TEXTS).expose_provenance();
    let past = image.at(places.empty_text_past)?;
    let code = stub::keep_empty(cave.address(), image.at(on)?, past, kept);
    cave.fill(&code.ok_or(PatchError::OutOfReach)?)?;
    jump_instead(image, places.empty_text, own, cave.address())?;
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

/// What was searched so far.
pub fn totals() -> Totals {
    let counts = COUNTS.each_ref().map(|count| count.load(Ordering::Relaxed));
    let [searches, rules, asked, first, unread] = counts;
    Totals {
        searches,
        rules,
        asked,
        first,
        unread,
        empty: EMPTY_TEXTS.load(Ordering::Relaxed),
    }
}

/// Adds to what was searched, in the order of `Totals`.
fn count(more: [usize; 5]) {
    for (count, more) in COUNTS.iter().zip(more) {
        count.fetch_add(u64::try_from(more).unwrap_or(0), Ordering::Relaxed);
    }
}

/// The engine searches the rules of an element in a sheet, by the lists in
/// `on_rules`.
unsafe extern "system-unwind" fn on_search(
    sheet: usize,
    element: usize,
    more: usize,
    found: usize,
) {
    // what was above the one before, or above this one a while ago
    guard((), || {
        KEPT.with_borrow_mut(|kept| kept.above = OnceCell::new());
    });
    count([1, 0, 0, 0, 0]);
    if let Some(own) = ENGINE.get() {
        // SAFETY: the engine's own function with the arguments it passed.
        unsafe { (own.search)(sheet, element, more, found) };
    }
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
    let hand_on = |place_in_list: usize| {
        // SAFETY: the list has a pointer to a rule at each of its places.
        let rule = unsafe { rule_at(first, place_in_list) };
        // SAFETY: the engine's own function with what its loop passed it.
        unsafe { (own.rule)(known, rule) };
    };
    if RESTS.load(Ordering::Relaxed) {
        (0..rules).for_each(hand_on);
        return;
    }
    // SAFETY: the list, what the engine knows and all they lead to are the engine's own, and it goes through them the same way.
    let work = || unsafe { pick(own.kinds, first, end, known) };
    // a failure in there leaves the whole list to the engine
    let picked = guard(Picked::AllUnread, work);
    let (asked, first_time, unread) = match picked {
        Picked::Only(picked) => {
            let places = picked.iter().filter_map(|&at| usize::try_from(at).ok());
            places.for_each(hand_on);
            let asked = picked.len();
            guard((), || KEPT.with_borrow_mut(|kept| kept.picked = picked));
            (asked, 0, 0)
        }
        Picked::AllOfNew => {
            (0..rules).for_each(hand_on);
            (rules, 1, 0)
        }
        Picked::AllUnread => {
            (0..rules).for_each(hand_on);
            (rules, 0, 1)
        }
    };
    count([0, rules, asked, first_time, unread]);
}

/// The places of the rules the element may have, in the list's order.
///
/// # Safety
/// From `first` to `end` lie pointers to rules of the engine's, and `known`
/// is what it knows of one of its elements. All live, and nothing changes
/// them meanwhile.
unsafe fn pick(kinds: Kinds, first: usize, end: usize, known: usize) -> Picked {
    // SAFETY: what the engine knows starts with a pointer to where it keeps the element, as its checked own function reads it.
    let kept_at = unsafe { place::<usize>(known, 0).read() };
    // SAFETY: as above.
    let address = unsafe { place::<usize>(kept_at, 0).read() };
    // SAFETY: the element is alive for the call.
    let Some(element) = (unsafe { read_element(kinds, address) }) else {
        return Picked::AllUnread;
    };
    KEPT.with_borrow_mut(|kept| {
        let changes = CHANGES.load(Ordering::Acquire);
        if kept.changes != changes {
            kept.changes = changes;
            kept.lists.clear();
        }
        let list = match kept.lists.entry((first, end)) {
            Entry::Vacant(new) => {
                new.insert(None);
                return Picked::AllOfNew;
            }
            Entry::Occupied(known) => known.into_mut(),
        };
        // SAFETY: the caller vouches for the list.
        let sorted = list.get_or_insert_with(|| unsafe { sort(first, end) });
        let mut picked = std::mem::take(&mut kept.picked);
        // SAFETY: the caller vouches for the element, and so for all it lies in.
        let look = || unsafe { above(kinds, address) };
        sorted.pick(&element, &kept.above, look, &mut picked);
        Picked::Only(picked)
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
