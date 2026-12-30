//! Reads the page engine's elements and rules, as its own functions do.

use std::ptr;

use crate::faster_ui::places::{
    CONDITION_KIND, CONDITION_KIND_NAME, CONDITION_LEN, CONDITION_VALUE, ELEMENT_CLASS_COUNT,
    ELEMENT_CLASSES, ELEMENT_FLAGS, ELEMENT_KIND_NAME, ELEMENT_NAME, ELEMENT_PARENT, ELEMENT_TAG,
    KIND_ANYTHING, KIND_CLASS, KIND_NAME, KIND_TAG, LAST_ABOVE, LAST_ABOVE_COUNT, LAST_REACHES,
    NAMED_BY_TEXT, OWN_KINDS, PART_FIRST, PART_LEN, PART_OTHER_COUNT, PART_OTHERS, REACH_ABOVE,
    REACH_RIGHT_ABOVE, TABLE_KIND_NAME, TEXT_ELSEWHERE, TEXT_WITHIN,
};
use crate::faster_ui::rules::{Above, Condition, Element, kind_name};

/// How deep a page may go before the mod says that anything may be above. The
/// game's go some twenty deep.
const DEEPEST: usize = 256;

/// How long a name of a page's own kind of element may be.
const LONGEST_NAME: usize = 256;

/// How the names of a page's own kinds of elements are read.
#[derive(Clone, Copy, Debug)]
pub(super) struct Kinds {
    /// The address of the function that answers with the name the element
    /// keeps itself.
    pub(super) own_name: usize,
    /// And of the one of all others, the page itself among them.
    pub(super) fixed_name: usize,
}

/// An element of a page's own kind has a name the mod cannot read.
struct Unreadable;

/// What the mod asks of an element. None where its kind has a name the mod
/// cannot read.
///
/// # Safety
/// `element` is one of the engine's, and it lives and stays as it is while
/// the answer is used.
pub(super) unsafe fn read_element<'a>(kinds: Kinds, element: usize) -> Option<Element<'a>> {
    // SAFETY: the caller vouches for the element, which has a byte there.
    let tag = unsafe { place::<u8>(element, ELEMENT_TAG).read() };
    let kind = if OWN_KINDS.contains(&tag) {
        // SAFETY: the caller vouches for the element.
        unsafe { read_kind_name(kinds, element) }.ok()?
    } else {
        None
    };
    // SAFETY: as above, a pointer to a text.
    let name = unsafe { place::<usize>(element, ELEMENT_NAME).read() };
    // SAFETY: the text has one letter at least, the nought at its end.
    let has_name = name != 0 && unsafe { place::<u8>(name, 0).read() } != 0;
    // SAFETY: as for the tag, a pointer to its classes.
    let classes = unsafe { place::<*const usize>(element, ELEMENT_CLASSES).read() };
    // SAFETY: as above, how many there are.
    let count = unsafe { place::<u32>(element, ELEMENT_CLASS_COUNT).read() };
    let classes = if classes.is_null() {
        &[]
    } else {
        // SAFETY: so many pointers lie there, one behind the other.
        unsafe { std::slice::from_raw_parts(classes, usize::try_from(count).unwrap_or(0)) }
    };
    Some(Element {
        tag,
        kind,
        name: has_name.then_some(name),
        classes,
    })
}

/// What stands for the name of an element of a page's own kind, and none for
/// one no rule can ask for.
///
/// # Safety
/// As for `read_element`.
unsafe fn read_kind_name(kinds: Kinds, element: usize) -> Result<Option<u64>, Unreadable> {
    // SAFETY: the caller vouches for the element, which starts with its table.
    let table = unsafe { place::<usize>(element, 0).read() };
    // SAFETY: the engine calls the function there for every element of these tags.
    let answers = unsafe { place::<usize>(table, TABLE_KIND_NAME).read() };
    if answers == kinds.fixed_name {
        // SAFETY: the caller vouches for the element, which has flags.
        let flags = unsafe { place::<u8>(element, ELEMENT_FLAGS).read() };
        // the page itself is `#document`, and all others have a `#` or a `<` too
        return if flags & NAMED_BY_TEXT == 0 {
            Ok(None)
        } else {
            Err(Unreadable)
        };
    }
    if answers != kinds.own_name {
        return Err(Unreadable);
    }
    let text = element.wrapping_add(ELEMENT_KIND_NAME);
    // SAFETY: that function reads the text the element keeps there.
    let first = unsafe { place::<u8>(text, 0).read() };
    let (letters, len) = if first & 1 == 1 {
        (text.wrapping_add(TEXT_WITHIN), usize::from(first >> 1))
    } else {
        // SAFETY: as above, and its letters lie elsewhere, so a pointer to them stands there.
        let letters = unsafe { place::<usize>(text, TEXT_ELSEWHERE).read() };
        // SAFETY: as above, twice the number of them.
        let twice = unsafe { place::<usize>(text, 0).read() };
        (letters, twice >> 1)
    };
    if len > LONGEST_NAME {
        return Err(Unreadable);
    }
    // SAFETY: the text has so many letters.
    let name = kind_name(unsafe { std::slice::from_raw_parts(place(letters, 0), len) });
    name.map(Some).ok_or(Unreadable)
}

/// What an element lies in, up to the page.
///
/// # Safety
/// As for `read_element`, for all it lies in too.
pub(super) unsafe fn above(kinds: Kinds, element: usize) -> Above {
    let mut all = Above::none();
    let mut at = element;
    for _ in 0..DEEPEST {
        // SAFETY: the caller vouches for the element.
        at = unsafe { place::<usize>(at, ELEMENT_PARENT).read() };
        // SAFETY: as above, and where it lies in something, that has flags.
        if at == 0 || unsafe { place::<u8>(at, ELEMENT_FLAGS).read() } & 1 == 0 {
            return all;
        }
        // SAFETY: the flags say that it is an element.
        match unsafe { read_element(kinds, at) } {
            Some(element) => all.add(&element),
            None => return Above::anything(),
        }
    }
    Above::anything()
}

/// The conditions for what an element lies in, the nearest first, by the last
/// part of a rule. They end where the rule goes on to one beside another.
///
/// # Safety
/// `last` is the last part of a rule of the engine's, and it lives while they
/// are gone through.
pub(super) unsafe fn above_conditions(last: usize) -> impl Iterator<Item = Condition> {
    // SAFETY: the caller vouches for the rule, which has a count there.
    let count = unsafe { place::<u32>(last, LAST_ABOVE_COUNT).read() };
    // SAFETY: as above, a pointer.
    let parts = unsafe { place::<usize>(last, LAST_ABOVE).read() };
    // SAFETY: as above.
    let reaches = unsafe { place::<usize>(last, LAST_REACHES).read() };
    (0..usize::try_from(count).unwrap_or(0))
        .take_while(move |&index| {
            // SAFETY: one byte lies there for each part above.
            let reach = unsafe { place::<u8>(reaches, index).read() };
            matches!(reach, REACH_ABOVE | REACH_RIGHT_ABOVE)
        })
        // SAFETY: the parts lie there one behind the other.
        .flat_map(move |index| unsafe {
            read_conditions(parts.wrapping_add(index.wrapping_mul(PART_LEN)))
        })
}

/// The conditions of a part, one after the other.
///
/// # Safety
/// `part` is one of the engine's, and it lives while they are gone through.
pub(super) unsafe fn read_conditions(part: usize) -> impl Iterator<Item = Condition> {
    // SAFETY: the caller vouches for the part, which has a count there.
    let count = unsafe { place::<u32>(part, PART_OTHER_COUNT).read() };
    // SAFETY: as above, a pointer, which is only followed as far as the count says.
    let others = unsafe { place::<usize>(part, PART_OTHERS).read() };
    let others = (0..usize::try_from(count).unwrap_or(0))
        .map(move |index| others.wrapping_add(index.wrapping_mul(CONDITION_LEN)));
    std::iter::once(part.wrapping_add(PART_FIRST))
        .chain(others)
        // SAFETY: each of these is a condition of the part.
        .map(|condition| unsafe { read_condition(condition) })
}

/// # Safety
/// `condition` is one of the engine's, and it lives.
unsafe fn read_condition(condition: usize) -> Condition {
    // SAFETY: the caller vouches for the condition, which starts with its kind.
    let kind = unsafe { place::<u8>(condition, CONDITION_KIND).read() };
    // SAFETY: as above, and every condition has room for a pointer there.
    let value = || unsafe { place::<usize>(condition, CONDITION_VALUE).read() };
    match kind {
        KIND_ANYTHING => Condition::Anything,
        KIND_TAG => {
            // SAFETY: as above, one byte of it.
            let tag = unsafe { place::<u8>(condition, CONDITION_VALUE).read() };
            if !OWN_KINDS.contains(&tag) {
                return Condition::Tag(tag);
            }
            // SAFETY: it asks for a page's own kind, so a pointer to its name stands there.
            let name = unsafe { place::<usize>(condition, CONDITION_KIND_NAME).read() };
            // SAFETY: the engine reads the name up to its end.
            unsafe { read_letters(name) }
                .map_or(Condition::Other, |own| Condition::OwnKind(tag, own))
        }
        KIND_NAME => Condition::Name(value()),
        KIND_CLASS => Condition::Class(value()),
        _ => Condition::Other,
    }
}

/// What stands for a kind's name that ends in a nought.
///
/// # Safety
/// `name` is null or such a text.
unsafe fn read_letters(name: usize) -> Option<u64> {
    if name == 0 {
        return None;
    }
    let mut letters = [0; LONGEST_NAME];
    for (at, letter) in letters.iter_mut().enumerate() {
        // SAFETY: the caller vouches for the text, whose end was not reached yet.
        *letter = unsafe { place::<u8>(name, at).read() };
        if *letter == 0 {
            return kind_name(letters.get(..at)?);
        }
    }
    None
}

/// What stands `at` so far into an object of the engine's.
pub(super) fn place<T>(object: usize, at: usize) -> *const T {
    ptr::with_exposed_provenance(object.wrapping_add(at))
}
