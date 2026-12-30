//! The sets of materials of a car that goes. The game holds each by a shared
//! pointer and lets go of all of them at once, a third of what is left of a
//! car's going. Here the pointers are kept, and a few are let go of in each
//! frame, at the same place of the main loop and on the same thread. A shared
//! pointer may be held by anybody for as long as it likes, so nothing in the
//! game tells the difference.

use std::collections::VecDeque;
use std::ptr;
use std::sync::atomic::{AtomicI32, AtomicU32, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use engine::guard::guard;
use engine::patch::{Image, PatchError};
use engine::sys::win32::GetCurrentThreadId;

use crate::async_car_unload::places::{
    COUNT_LOOKERS, COUNT_OWNERS, NODE_COUNT, NODE_IS_NONE, NODE_LEFT, NODE_RIGHT, Places,
};

/// How long a frame goes on letting go of sets. The one it is at is finished.
const BUDGET: Duration = Duration::from_micros(500);

/// The most sets that wait. A car has some dozens, so this many mean that a
/// whole world goes, and what is above them goes at once as it always did.
const MOST: usize = 4_096;

/// The most steps through a tree, two for each node of one that has as many
/// as may wait.
const STEPS: usize = 8_192;

/// All that is done for the cars in a frame, with what the main loop passes.
type Update = unsafe extern "system-unwind" fn(place: usize, passed: usize) -> usize;

/// The giving back of a tree, from one of its nodes on.
type Erase = unsafe extern "system-unwind" fn(tree: usize, again: usize, node: usize) -> usize;

/// A function of a shared pointer's count.
type End = unsafe extern "system-unwind" fn(count: usize);

struct Own {
    update: Update,
    erase: Erase,
}

/// Set before any call reaches the mod.
static OWN: OnceLock<Own> = OnceLock::new();

/// The game's own thread while it does what is done for the cars, or nought.
/// A tree that goes on another thread, or at another time, is none of a car
/// that leaves.
static AT_CARS: AtomicU32 = AtomicU32::new(0);

/// The counts of the sets that wait, in the order they came. Only the game's
/// own thread uses it, and never while it is in a function of the game's.
static WAITING: Mutex<VecDeque<usize>> = Mutex::new(VecDeque::new());

/// How many were let go of, and the longest a frame was at it, in
/// microseconds.
static LET_GO: AtomicU64 = AtomicU64::new(0);
static LONGEST: AtomicU64 = AtomicU64::new(0);

/// Stands at the two calls, whose bytes the caller has checked.
// #[gamma::skip(reason = "only the game's own exe has the bytes this changes")]
pub(super) fn install(image: Image, car: &Places) -> Result<bool, PatchError> {
    let own = Own {
        // SAFETY: the checked call passes these two alone and reads no answer.
        update: unsafe { std::mem::transmute::<usize, Update>(image.at(car.update.thunk)?) },
        // SAFETY: the checked function takes these three and answers nothing.
        erase: unsafe { std::mem::transmute::<usize, Erase>(image.at(car.erase.function)?) },
    };
    if OWN.set(own).is_err() {
        return Ok(false);
    }
    let (update, erase): (Update, Erase) = (on_update, on_erase);
    // what lets go comes first, since the other only adds to it
    car.update.go_to_ours(image, update as usize)?;
    car.sets.go_to_ours(image, erase as usize)?;
    Ok(true)
}

/// How many sets were let go of over the frames, and the longest a frame was
/// at it.
pub fn let_go() -> (u64, Duration) {
    let longest = Duration::from_micros(LONGEST.load(Ordering::Relaxed));
    (LET_GO.load(Ordering::Relaxed), longest)
}

/// The main loop does what is done for the cars in a frame.
unsafe extern "system-unwind" fn on_update(place: usize, passed: usize) -> usize {
    /// Takes the mark away also where the game's own function throws.
    struct AtCars;
    impl Drop for AtCars {
        fn drop(&mut self) {
            AT_CARS.store(0, Ordering::Relaxed);
        }
    }
    let Some(own) = OWN.get() else { return 0 };
    // SAFETY: the thread and the place of the main loop at which the game lets go of sets itself.
    unsafe { let_go_of_some() };
    AT_CARS.store(this_thread(), Ordering::Relaxed);
    let _at_cars = AtCars;
    // SAFETY: the game's own function with what it was called with.
    unsafe { (own.update)(place, passed) }
}

/// The game gives back a tree of sets.
unsafe extern "system-unwind" fn on_erase(tree: usize, again: usize, node: usize) -> usize {
    let Some(own) = OWN.get() else { return 0 };
    if AT_CARS.load(Ordering::Relaxed) == this_thread() {
        guard((), || {
            let mut waiting = WAITING.lock().unwrap_or_else(PoisonError::into_inner);
            // SAFETY: the first node of a tree the game gives back right after, which nobody else has.
            unsafe { keep_all(node, &mut waiting) };
        });
    }
    // SAFETY: the game's own function with what it was called with.
    unsafe { (own.erase)(tree, again, node) }
}

/// Takes the shared pointers out of a tree, from the right to the left as the
/// game goes through it, and leaves it without any.
///
/// # Safety
///
/// `node` is the first of a tree of the game's that nobody else uses.
unsafe fn keep_all(node: usize, waiting: &mut VecDeque<usize>) {
    let mut above = Vec::new();
    let mut at = node;
    for _ in 0..STEPS {
        // SAFETY: a node of the tree, or the one that says it is none.
        if !unsafe { is_none(at) } {
            above.push(at);
            // SAFETY: a node of the tree, which has the next one there.
            at = unsafe { word(at.wrapping_add(NODE_RIGHT)).read() };
            continue;
        }
        let Some(own) = above.pop() else { return };
        if waiting.len() >= MOST {
            return;
        }
        // SAFETY: a node of the tree, whose shared pointer has its count there.
        let count = unsafe { word(own.wrapping_add(NODE_COUNT)).replace(0) };
        if count != 0 {
            waiting.push_back(count);
        }
        // SAFETY: as above, for the other side.
        at = unsafe { word(own.wrapping_add(NODE_LEFT)).read() };
    }
}

/// Whether there is no node at `at`, which the game marks in the one that
/// stands for none.
///
/// # Safety
///
/// `at` is a node of a tree of the game's.
unsafe fn is_none(at: usize) -> bool {
    let mark = ptr::with_exposed_provenance::<u8>(at.wrapping_add(NODE_IS_NONE));
    // SAFETY: by the caller.
    unsafe { mark.read() != 0 }
}

/// Lets go of sets until the frame has spent enough on it, one at least where
/// any waits.
///
/// # Safety
///
/// This is the game's own thread, where it lets go of sets itself.
unsafe fn let_go_of_some() {
    let start = Instant::now();
    let mut gone = 0;
    loop {
        let next = WAITING
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .pop_front();
        let Some(count) = next else { break };
        // SAFETY: a count the mod took out of the game's own tree, with the share the tree had.
        unsafe { let_go_of(count) };
        gone += 1;
        if BUDGET.checked_sub(start.elapsed()).is_none() {
            break;
        }
    }
    let took = u64::try_from(start.elapsed().as_micros()).unwrap_or(u64::MAX);
    LET_GO.fetch_add(gone, Ordering::Relaxed);
    LONGEST.fetch_max(took, Ordering::Relaxed);
}

/// Gives up one share of what a count is for, as the game does.
///
/// # Safety
///
/// The caller has that share, and gives it up with this call.
unsafe fn let_go_of(count: usize) {
    // SAFETY: a live count, which lives as long as somebody has a share.
    if unsafe { one_less(count.wrapping_add(COUNT_OWNERS)) } {
        // SAFETY: the first function of the count's own table, called as the last owner goes.
        unsafe { end(count, 0) };
        // SAFETY: all owners together count as one that looks, so it lives until here.
        if unsafe { one_less(count.wrapping_add(COUNT_LOOKERS)) } {
            // SAFETY: the second function of that table, called as nobody looks any more.
            unsafe { end(count, 1) };
        }
    }
}

/// Takes one from a number of a count and says whether it was the last.
///
/// # Safety
///
/// `at` is such a number of a live count.
unsafe fn one_less(at: usize) -> bool {
    // SAFETY: by the caller, and every thread of the game's changes it in one step too.
    let number = unsafe { &*ptr::with_exposed_provenance::<AtomicI32>(at) };
    number.fetch_sub(1, Ordering::AcqRel) == 1
}

/// Calls a function of the table a count starts with.
///
/// # Safety
///
/// The count is live and it is time for that function.
unsafe fn end(count: usize, function: usize) {
    // SAFETY: by the caller, a count starts with the pointer to its table.
    let table = unsafe { word(count).read() };
    let place = table.wrapping_add(function.wrapping_mul(size_of::<usize>()));
    // SAFETY: the table has its two functions first.
    let end = unsafe { ptr::with_exposed_provenance::<End>(place).read() };
    // SAFETY: by the caller.
    unsafe { end(count) };
}

/// The eight bytes at `address`.
fn word(address: usize) -> *mut usize {
    ptr::with_exposed_provenance_mut(address)
}

fn this_thread() -> u32 {
    // SAFETY: it takes nothing and answers a number.
    unsafe { GetCurrentThreadId() }
}

#[cfg(test)]
mod tests {
    use std::sync::MutexGuard;
    use std::sync::atomic::{AtomicBool, AtomicUsize};

    use super::*;

    /// A count as the game's runtime lays one out, with its number behind it.
    #[repr(C)]
    struct Count {
        table: &'static [End; 2],
        owners: AtomicI32,
        lookers: AtomicI32,
        number: usize,
    }

    const _: () = assert!(std::mem::offset_of!(Count, owners) == COUNT_OWNERS);
    const _: () = assert!(std::mem::offset_of!(Count, lookers) == COUNT_LOOKERS);

    /// A node, with its left side, its right side and its count alone.
    #[repr(C)]
    #[derive(Default)]
    struct Node {
        left: usize,
        above: usize,
        right: usize,
        color: u8,
        is_none: u8,
        name: [usize; 4],
        value: usize,
        count: usize,
    }

    const _: () = assert!(std::mem::offset_of!(Node, right) == NODE_RIGHT);
    const _: () = assert!(std::mem::offset_of!(Node, is_none) == NODE_IS_NONE);
    const _: () = assert!(std::mem::offset_of!(Node, count) == NODE_COUNT);

    /// What ended, by its number, and a hundred more where its count did.
    static ENDED: Mutex<Vec<usize>> = Mutex::new(Vec::new());

    static TABLE: [End; 2] = [ends, count_ends];

    unsafe extern "system-unwind" fn ends(count: usize) {
        // SAFETY: a count of the test's own.
        let count = unsafe { &*ptr::with_exposed_provenance::<Count>(count) };
        ENDED.lock().unwrap().push(count.number);
        // some take long
        let start = Instant::now();
        while start.elapsed().as_micros() < TAKES.load(Ordering::Relaxed) as u128 {
            std::hint::spin_loop();
        }
    }

    unsafe extern "system-unwind" fn count_ends(count: usize) {
        // SAFETY: as above.
        let count = unsafe { &*ptr::with_exposed_provenance::<Count>(count) };
        ENDED.lock().unwrap().push(count.number + 100);
    }

    /// How long the end of a set takes, in microseconds.
    static TAKES: AtomicUsize = AtomicUsize::new(0);

    fn ended() -> Vec<usize> {
        std::mem::take(&mut *ENDED.lock().unwrap())
    }

    fn count(number: usize, owners: i32, lookers: i32) -> Count {
        Count {
            table: &TABLE,
            owners: AtomicI32::new(owners),
            lookers: AtomicI32::new(lookers),
            number,
        }
    }

    fn at<T>(of: &T) -> usize {
        ptr::from_ref(of).expose_provenance()
    }

    /// Seven nodes, three deep, by their numbers from the left to the right,
    /// and the one that stands for none behind them.
    fn tree(counts: &[Count]) -> Vec<Node> {
        let mut nodes: Vec<Node> = (0..8).map(|_| Node::default()).collect();
        let places: Vec<usize> = nodes.iter_mut().map(|node| at(&*node)).collect();
        nodes[7].is_none = 1;
        for (index, sides) in [
            (3, [1, 5]),
            (1, [0, 2]),
            (5, [4, 6]),
            (0, [7, 7]),
            (2, [7, 7]),
            (4, [7, 7]),
            (6, [7, 7]),
        ] {
            [nodes[index].left, nodes[index].right] = sides.map(|side| places[side]);
            nodes[index].count = counts.get(index).map_or(0, at);
        }
        nodes
    }

    /// What the stand in for the game's giving back finds in the tree, from
    /// the right to the left.
    static FOUND: Mutex<Vec<usize>> = Mutex::new(Vec::new());

    unsafe extern "system-unwind" fn erase(tree: usize, again: usize, node: usize) -> usize {
        assert_eq!((tree, again), (1, 1));
        let mut found = VecDeque::new();
        // SAFETY: the tree of the test.
        unsafe { keep_all(node, &mut found) };
        *FOUND.lock().unwrap() = Vec::from(found);
        0
    }

    /// The tree a frame gives back, by its first node, or none.
    static GOES: AtomicUsize = AtomicUsize::new(0);

    unsafe extern "system-unwind" fn update(place: usize, passed: usize) -> usize {
        assert_eq!((place, passed), (2, 3));
        let node = GOES.swap(0, Ordering::Relaxed);
        // SAFETY: the tree of the test.
        let goes = || unsafe { on_erase(1, 1, node) };
        if node != 0 && ON_ANOTHER_THREAD.swap(false, Ordering::Relaxed) {
            std::thread::scope(|scope| {
                scope.spawn(goes);
            });
        } else if node != 0 {
            goes();
        }
        0
    }

    /// Whether a loading thread is the one that gives it back.
    static ON_ANOTHER_THREAD: AtomicBool = AtomicBool::new(false);

    /// The tests share what the game has once.
    fn alone() -> MutexGuard<'static, ()> {
        static ALONE: Mutex<()> = Mutex::new(());
        let alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
        OWN.get_or_init(|| Own { update, erase });
        WAITING.lock().unwrap().clear();
        TAKES.store(0, Ordering::Relaxed);
        ended();
        alone
    }

    fn frame() {
        // SAFETY: a stand in for the game's function, which takes these two.
        unsafe { on_update(2, 3) };
    }

    #[test]
    fn a_car_s_sets_go_in_the_frames_behind_it_in_the_game_s_order() {
        let _alone = alone();
        let counts: Vec<Count> = (0..7).map(|number| count(number, 1, 1)).collect();
        let nodes = tree(&counts);
        GOES.store(at(&nodes[3]), Ordering::Relaxed);
        frame();
        // the game finds none of them any more, and none has ended yet
        assert!(FOUND.lock().unwrap().is_empty());
        assert_eq!(ended(), []);
        assert_eq!(WAITING.lock().unwrap().len(), 7);
        // each takes a frame's time
        TAKES.store(600, Ordering::Relaxed);
        let before = let_go().0;
        for number in [6, 5, 4] {
            frame();
            assert_eq!(ended(), [number, number + 100]);
        }
        // and quick ones go together
        TAKES.store(0, Ordering::Relaxed);
        frame();
        assert_eq!(ended(), [3, 103, 2, 102, 1, 101, 0, 100]);
        frame();
        assert_eq!(ended(), []);
        let (gone, longest) = let_go();
        assert_eq!(gone - before, 7);
        assert!(longest >= Duration::from_micros(600));
    }

    #[test]
    fn a_set_somebody_else_has_too_lives_on() {
        let _alone = alone();
        let shared = count(1, 2, 1);
        let watched = count(2, 1, 2);
        for one in [&shared, &watched] {
            // SAFETY: a count of the test's own, with a share to give up.
            unsafe { let_go_of(at(one)) };
        }
        // the first has an owner left, and somebody still looks at the count of the second
        assert_eq!(ended(), [2]);
        assert_eq!(shared.owners.load(Ordering::Relaxed), 1);
        assert_eq!(shared.lookers.load(Ordering::Relaxed), 1);
        assert_eq!(watched.lookers.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn a_tree_that_goes_elsewhere_is_left_to_the_game() {
        let _alone = alone();
        let counts: Vec<Count> = (0..7).map(|number| count(number, 1, 1)).collect();
        let nodes = tree(&counts);
        frame();
        // SAFETY: the tree of the test, behind the main loop's part for the cars.
        unsafe { on_erase(1, 1, at(&nodes[3])) };
        let own: Vec<usize> = [6, 5, 4, 3, 2, 1, 0].map(|index| at(&counts[index])).into();
        assert_eq!(*FOUND.lock().unwrap(), own);
        assert!(WAITING.lock().unwrap().is_empty());
        // and one that a loading thread gives back meanwhile
        let nodes = tree(&counts);
        FOUND.lock().unwrap().clear();
        ON_ANOTHER_THREAD.store(true, Ordering::Relaxed);
        GOES.store(at(&nodes[3]), Ordering::Relaxed);
        frame();
        assert_eq!(*FOUND.lock().unwrap(), own);
        assert!(WAITING.lock().unwrap().is_empty());
        // a tree without a node has nothing to keep
        // SAFETY: the node that stands for none.
        unsafe { keep_all(at(&nodes[7]), &mut WAITING.lock().unwrap()) };
        assert!(WAITING.lock().unwrap().is_empty());
    }

    #[test]
    fn a_whole_world_that_goes_does_not_pile_up() {
        let _alone = alone();
        let counts: Vec<Count> = (0..7).map(|number| count(number, 1, 1)).collect();
        let nodes = tree(&counts);
        let mut waiting: VecDeque<usize> = std::iter::repeat_n(5, MOST - 2).collect();
        // SAFETY: the tree of the test.
        unsafe { keep_all(at(&nodes[3]), &mut waiting) };
        assert_eq!(waiting.len(), MOST);
        let left: Vec<usize> = nodes[..7].iter().map(|node| node.count).collect();
        assert_eq!(left[5..], [0, 0]);
        assert!(left[..5].iter().all(|count| *count != 0));
    }
}
