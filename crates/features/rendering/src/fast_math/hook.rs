//! The game's own functions for these sums, at each known build's own spot,
//! and the mod's in their place. Before any of them is changed, the game's
//! and the mod's do the same few hundred sums, and unless all come out the
//! same to the last bit the game keeps its own.
//!
//! The mod's functions run without a guard against a panic, since nothing in
//! them can fail and the game calls them tens of thousands of times a frame.

#![expect(
    unsafe_code,
    reason = "the hook this fix has in the game, and the functions of the game behind it"
)]

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use engine::patch::{Image, PatchError};
use game::{Unknown, running};

use super::places::{BOX_WORDS, Places};
use super::sums::{self, Matrix, UNCHANGED};

type Multiply = unsafe extern "system" fn(
    room: *mut Matrix,
    first: *const Matrix,
    second: *const Matrix,
) -> *mut Matrix;
type Unchanged = unsafe extern "system" fn(room: *mut Matrix) -> *mut Matrix;
type Measure = unsafe extern "system" fn(measured: *mut Box);
type EmptyBox = unsafe extern "system" fn(room: *mut Box) -> *mut Box;

/// A box as the game keeps it.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Box {
    kind: u64,
    corner: [f32; 3],
    other: [f32; 3],
    middle: [f32; 3],
    reach: f32,
}

const _: () = assert!(size_of::<Box>() == BOX_WORDS * 8);

/// The four functions, the game's or the mod's.
#[derive(Clone, Copy)]
struct Functions {
    multiply: Multiply,
    unchanged: Unchanged,
    measure: Measure,
    empty_box: EmptyBox,
}

const OURS: Functions = Functions {
    multiply: on_multiply,
    unchanged: on_unchanged,
    measure: on_measure,
    empty_box: on_empty_box,
};

/// What an empty box of the game's says it is, read from one the game made.
static KIND: AtomicU64 = AtomicU64::new(0);

/// The game's own, set before any call reaches the mod.
static THEIRS: OnceLock<Functions> = OnceLock::new();

/// Whether the game does its sums itself, which a test holds against the
/// mod's.
static RESTS: AtomicBool = AtomicBool::new(false);

/// How long two matrices take, in nanoseconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trial {
    pub theirs: f64,
    pub ours: f64,
}

/// Why the game does its own sums.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error(transparent)]
    Game(#[from] Unknown),
    #[error("the mod does not know where {0} multiplies its matrices")]
    NotOnThisBuild(&'static str),
    #[error("a sum of the mod's does not come out as the game's own")]
    NotTheSame,
    #[error("the game's sums are already done for it")]
    AlreadyInstalled,
    #[error(transparent)]
    Patch(#[from] PatchError),
}

/// Checks the build and every byte, tries the mod's sums against the game's
/// own, and puts them in their place.
// #[gamma::skip(reason = "only the game's own exe has the bytes this changes")]
pub fn install() -> Result<Trial, InstallError> {
    let (image, version) = running()?;
    let places = Places::of(version).ok_or(InstallError::NotOnThisBuild(version.name()))?;
    for thunk in places.all() {
        image.check(&thunk.places())?;
    }
    let theirs = theirs(image, places)?;
    let trial = trial(&theirs).ok_or(InstallError::NotTheSame)?;
    if THEIRS.set(theirs).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    for (thunk, ours) in [
        (&places.multiply, OURS.multiply as usize),
        (&places.unchanged, OURS.unchanged as usize),
        (&places.measure, OURS.measure as usize),
        (&places.empty_box, OURS.empty_box as usize),
    ] {
        thunk.go_to_ours(image, ours)?;
    }
    Ok(trial)
}

/// Has the game do its sums itself for as long as `rests` is so.
pub fn rest(rests: bool) {
    RESTS.store(rests, Ordering::Relaxed);
}

/// The game's own functions while the mod's rest.
#[inline]
fn resting() -> Option<&'static Functions> {
    if RESTS.load(Ordering::Relaxed) {
        THEIRS.get()
    } else {
        None
    }
}

/// The game's four, whose bytes were checked.
// #[gamma::skip(reason = "only the game's own exe has these functions")]
fn theirs(image: Image, places: &Places) -> Result<Functions, PatchError> {
    let (multiply, unchanged) = (
        image.at(places.multiply.function)?,
        image.at(places.unchanged.function)?,
    );
    let (measure, empty_box) = (
        image.at(places.measure.function)?,
        image.at(places.empty_box.function)?,
    );
    Ok(Functions {
        // SAFETY: the function whose bytes checked takes the room and two matrices and answers the room.
        multiply: unsafe { std::mem::transmute::<usize, Multiply>(multiply) },
        // SAFETY: as above, with the room alone.
        unchanged: unsafe { std::mem::transmute::<usize, Unchanged>(unchanged) },
        // SAFETY: as above, with a box whose corners are there, and no answer anybody reads.
        measure: unsafe { std::mem::transmute::<usize, Measure>(measure) },
        // SAFETY: as above, with room for a box.
        empty_box: unsafe { std::mem::transmute::<usize, EmptyBox>(empty_box) },
    })
}

/// Has both do the same sums, and answers how long they took, or nothing
/// where any of them differs.
fn trial(theirs: &Functions) -> Option<Trial> {
    const SUMS: u32 = 512;
    KIND.store(empty_box(theirs).kind, Ordering::Relaxed);
    if [unchanged(theirs), unchanged(&OURS)] != [UNCHANGED; 2]
        || empty_box(theirs) != empty_box(&OURS)
    {
        return None;
    }
    let mut numbers = Numbers(1);
    for _ in 0..SUMS {
        let (first, second) = (numbers.matrix(), numbers.matrix());
        let products = [theirs, &OURS].map(|functions| multiply(functions, &first, &second));
        let measured = [theirs, &OURS].map(|functions| {
            let [corner, other, ..] = first.map(|[x, y, z, _]| [x, y, z]);
            measure(functions, corner, other)
        });
        let [theirs, ours] = products.map(|product| product.map(|column| column.map(f32::to_bits)));
        if theirs != ours || measured[0] != measured[1] {
            return None;
        }
    }
    let times = [theirs, &OURS].map(|functions| {
        let (mut first, second) = (numbers.matrix(), UNCHANGED);
        let begun = Instant::now();
        for _ in 0..SUMS {
            first = multiply(functions, &first, &second);
        }
        let took = begun.elapsed();
        std::hint::black_box(first);
        nanoseconds(took, SUMS)
    });
    let [theirs, ours] = times;
    Some(Trial { theirs, ours })
}

/// How long each of so many took.
fn nanoseconds(all: Duration, many: u32) -> f64 {
    all.as_secs_f64() * 1e9 / f64::from(many)
}

fn multiply(functions: &Functions, first: &Matrix, second: &Matrix) -> Matrix {
    let mut room = Matrix::default();
    // SAFETY: both functions read the two matrices and write the room, all of them whole ones.
    unsafe { (functions.multiply)(&raw mut room, first, second) };
    room
}

fn unchanged(functions: &Functions) -> Matrix {
    let mut room = Matrix::default();
    // SAFETY: both functions write a matrix into the room.
    unsafe { (functions.unchanged)(&raw mut room) };
    room
}

fn measure(functions: &Functions, corner: [f32; 3], other: [f32; 3]) -> Box {
    let mut measured = Box {
        corner,
        other,
        ..Box::default()
    };
    // SAFETY: both functions read the corners of a whole box and write the rest of it.
    unsafe { (functions.measure)(&raw mut measured) };
    measured
}

fn empty_box(functions: &Functions) -> Box {
    let mut room = Box {
        corner: [1.0; 3],
        reach: 1.0,
        ..Box::default()
    };
    // SAFETY: both functions write a box into the room.
    unsafe { (functions.empty_box)(&raw mut room) };
    room
}

/// Numbers of every size a place or a turn in the world has, the same ones
/// each time.
struct Numbers(u16);

impl Numbers {
    fn matrix(&mut self) -> Matrix {
        Matrix::default().map(|column| column.map(|_| self.next()))
    }

    /// The next one, from -4,096 to 4,096 with a part behind the point. The
    /// rule passes every `u16` once before one comes again.
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(25_173).wrapping_add(13_849);
        f32::from(self.0.cast_signed()) / 8.0
    }
}

/// The game multiplies two matrices, on any of its threads. The room may be
/// one of the two.
#[target_feature(enable = "avx")]
unsafe extern "system" fn on_multiply(
    room: *mut Matrix,
    first: *const Matrix,
    second: *const Matrix,
) -> *mut Matrix {
    if let Some(theirs) = resting() {
        // SAFETY: the game's own function with the arguments the game passed.
        return unsafe { (theirs.multiply)(room, first, second) };
    }
    // SAFETY: the game hands over a whole matrix.
    let first = unsafe { first.read_unaligned() };
    // SAFETY: as above.
    let second = unsafe { second.read_unaligned() };
    // SAFETY: the game hands over room for a matrix.
    unsafe { room.write_unaligned(sums::product(&first, &second)) };
    room
}

/// The game wants a matrix that changes nothing.
#[target_feature(enable = "avx")]
unsafe extern "system" fn on_unchanged(room: *mut Matrix) -> *mut Matrix {
    if let Some(theirs) = resting() {
        // SAFETY: the game's own function with the argument the game passed.
        return unsafe { (theirs.unchanged)(room) };
    }
    // SAFETY: the game hands over room for a matrix.
    unsafe { room.write_unaligned(UNCHANGED) };
    room
}

/// The game wants to know the middle and the reach of a box.
#[target_feature(enable = "avx")]
unsafe extern "system" fn on_measure(measured: *mut Box) {
    if let Some(theirs) = resting() {
        // SAFETY: the game's own function with the argument the game passed.
        return unsafe { (theirs.measure)(measured) };
    }
    // SAFETY: the game hands over a box of its own, whose corners it wrote just now.
    let measured = unsafe { &mut *measured };
    (measured.middle, measured.reach) = sums::middle_and_reach(measured.corner, measured.other);
}

/// The game wants an empty box.
#[target_feature(enable = "avx")]
unsafe extern "system" fn on_empty_box(room: *mut Box) -> *mut Box {
    if let Some(theirs) = resting() {
        // SAFETY: the game's own function with the argument the game passed.
        return unsafe { (theirs.empty_box)(room) };
    }
    let empty = Box {
        kind: KIND.load(Ordering::Relaxed),
        ..Box::default()
    };
    // SAFETY: the game hands over room for a box.
    unsafe { room.write_unaligned(empty) };
    room
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    const A_KIND: u64 = 0x7FF6_1234_5678;

    /// The sums as the game does them, one number at a time.
    unsafe extern "system" fn multiply_slowly(
        room: *mut Matrix,
        first: *const Matrix,
        second: *const Matrix,
    ) -> *mut Matrix {
        CALLED.set(CALLED.get() + 1);
        // SAFETY: the test hands over whole matrices of its own.
        let first = unsafe { *first };
        // SAFETY: as above.
        let second = unsafe { *second };
        let mut product = Matrix::default();
        for column in 0..4 {
            for row in 0..4 {
                let by = |axis: usize| first[axis][row] * second[column][axis];
                product[column][row] = by(0) + by(1) + by(2) + by(3);
            }
        }
        // SAFETY: as above.
        unsafe { *room = product };
        room
    }

    unsafe extern "system" fn multiply_the_other_way(
        room: *mut Matrix,
        first: *const Matrix,
        second: *const Matrix,
    ) -> *mut Matrix {
        // SAFETY: the test hands over whole matrices of its own.
        unsafe { multiply_slowly(room, second, first) }
    }

    unsafe extern "system" fn unchanged_but_turned(room: *mut Matrix) -> *mut Matrix {
        let mut turned = UNCHANGED;
        turned.reverse();
        // SAFETY: the test hands over a whole matrix of its own.
        unsafe { *room = turned };
        room
    }

    unsafe extern "system" fn measure_with_half_the_reach(measured: *mut Box) {
        // SAFETY: the test hands over a whole box of its own.
        unsafe { on_measure(measured) };
        // SAFETY: as above.
        unsafe { (*measured).reach /= 2.0 };
    }

    unsafe extern "system" fn measure_from_the_world_s_middle(measured: *mut Box) {
        // SAFETY: the test hands over a whole box of its own.
        let of = unsafe { &mut *measured };
        (of.middle, of.reach) = sums::middle_and_reach([0.0; 3], of.other);
    }

    unsafe extern "system" fn measure_to_the_world_s_middle(measured: *mut Box) {
        // SAFETY: the test hands over a whole box of its own.
        let of = unsafe { &mut *measured };
        (of.middle, of.reach) = sums::middle_and_reach(of.corner, [0.0; 3]);
    }

    unsafe extern "system" fn box_with_its_old_corner(room: *mut Box) -> *mut Box {
        // SAFETY: the test hands over a whole box of its own.
        let corner = unsafe { (*room).corner };
        // SAFETY: as above.
        unsafe { box_of_a_kind(room) };
        // SAFETY: as above.
        unsafe { (*room).corner = corner };
        room
    }

    unsafe extern "system" fn box_with_its_old_reach(room: *mut Box) -> *mut Box {
        // SAFETY: the test hands over a whole box of its own.
        let reach = unsafe { (*room).reach };
        // SAFETY: as above.
        unsafe { box_of_a_kind(room) };
        // SAFETY: as above.
        unsafe { (*room).reach = reach };
        room
    }

    unsafe extern "system" fn box_of_a_kind(room: *mut Box) -> *mut Box {
        CALLED.set(CALLED.get() + 1_000_000);
        let empty = Box {
            kind: A_KIND,
            ..Box::default()
        };
        // SAFETY: the test hands over room for a box of its own.
        unsafe { *room = empty };
        room
    }

    unsafe extern "system" fn box_that_is_not_empty(room: *mut Box) -> *mut Box {
        // SAFETY: the test hands over room for a box of its own.
        unsafe { box_of_a_kind(room) };
        // SAFETY: as above.
        unsafe { (*room).other = [1.0; 3] };
        room
    }

    unsafe extern "system" fn unchanged_slowly(room: *mut Matrix) -> *mut Matrix {
        CALLED.set(CALLED.get() + 100);
        // SAFETY: the test hands over a whole matrix of its own.
        unsafe { *room = UNCHANGED };
        room
    }

    unsafe extern "system" fn measure_slowly(measured: *mut Box) {
        CALLED.set(CALLED.get() + 10_000);
        // SAFETY: the test hands over a whole box of its own.
        let of = unsafe { &mut *measured };
        (of.middle, of.reach) = sums::middle_and_reach(of.corner, of.other);
    }

    const GAME: Functions = Functions {
        multiply: multiply_slowly,
        unchanged: unchanged_slowly,
        measure: measure_slowly,
        empty_box: box_of_a_kind,
    };

    thread_local! {
        /// How often the functions above were called, two digits for each.
        static CALLED: Cell<u32> = const { Cell::new(0) };
    }

    #[test]
    fn the_game_does_its_sums_itself_while_the_mod_s_rest() {
        assert!(THEIRS.set(GAME).is_ok());
        let once_each = || {
            CALLED.set(0);
            multiply(&OURS, &UNCHANGED, &UNCHANGED);
            unchanged(&OURS);
            measure(&OURS, [0.0; 3], [1.0; 3]);
            empty_box(&OURS);
            CALLED.get()
        };
        assert_eq!(once_each(), 0);
        rest(true);
        assert_eq!(once_each(), 1_010_101);
        rest(false);
        assert_eq!(once_each(), 0);
    }

    #[test]
    fn the_sums_go_in_only_where_all_come_out_the_same() {
        let tried = trial(&GAME).unwrap();
        // two matrices take a processor of today more than a nanosecond and less than a tenth of a millisecond
        for took in [tried.theirs, tried.ours] {
            assert!((0.1..100_000.0).contains(&took), "{tried:?}");
        }
        // an empty box is of the kind the game's own are of
        assert_eq!(empty_box(&OURS).kind, A_KIND);
        for other in [
            Functions {
                multiply: multiply_the_other_way,
                ..GAME
            },
            Functions {
                unchanged: unchanged_but_turned,
                ..GAME
            },
            Functions {
                measure: measure_with_half_the_reach,
                ..GAME
            },
            Functions {
                measure: measure_from_the_world_s_middle,
                ..GAME
            },
            Functions {
                measure: measure_to_the_world_s_middle,
                ..GAME
            },
            Functions {
                empty_box: box_that_is_not_empty,
                ..GAME
            },
            Functions {
                empty_box: box_with_its_old_corner,
                ..GAME
            },
            Functions {
                empty_box: box_with_its_old_reach,
                ..GAME
            },
        ] {
            assert_eq!(trial(&other), None);
        }
    }

    #[test]
    fn a_time_is_shared_out_among_all_that_took_it() {
        assert_eq!(nanoseconds(Duration::from_micros(3), 100), 30.0);
    }

    #[test]
    fn the_numbers_go_by_their_rule() {
        let mut numbers = Numbers(0);
        // 13,849, and that by 25,173 and 13,849 more is 5,319 times 65,536 and 48,742, which is 16,794 short of one more
        let first = [numbers.next(), numbers.next()];
        assert_eq!(first, [13_849.0 / 8.0, -16_794.0 / 8.0]);
    }

    #[test]
    fn the_numbers_tried_are_of_every_size_and_both_signs() {
        let mut numbers = Numbers(1);
        let tried: Vec<f32> = (0..4_096).map(|_| numbers.next()).collect();
        let largest = tried.iter().copied().fold(0.0, f32::max);
        let smallest = tried.iter().copied().fold(0.0, f32::min);
        assert!((4_000.0..=4_096.0).contains(&largest), "{largest}");
        assert!((-4_096.0..=-4_000.0).contains(&smallest), "{smallest}");
        assert!(tried.iter().any(|number| number.fract() != 0.0));
        let below = tried.iter().filter(|number| number.abs() < 2_048.0);
        assert!((1_800..2_300).contains(&below.count()));
    }

    #[test]
    fn a_product_may_go_where_one_of_its_two_was() {
        let first = [
            [0.0, 2.0, 0.0, 0.0],
            [-2.0, 0.0, 0.0, 0.0],
            [0.0, 0.0, 2.0, 0.0],
            [1.0, 2.0, 3.0, 1.0],
        ];
        let mut second = UNCHANGED;
        second[3] = [10.0, 20.0, 30.0, 1.0];
        let product = multiply(&OURS, &first, &second);
        assert_eq!(product, multiply(&GAME, &first, &second));

        let mut place = first;
        let at = &raw mut place;
        // SAFETY: both are whole matrices of the test's own.
        let answered = unsafe { on_multiply(at, at, &raw const second) };
        assert_eq!(answered, at);
        assert_eq!(place, product);

        let mut place = second;
        let at = &raw mut place;
        // SAFETY: as above.
        let answered = unsafe { on_multiply(at, &raw const first, at) };
        assert_eq!(answered, at);
        assert_eq!(place, product);

        // SAFETY: as above.
        let answered = unsafe { on_unchanged(at) };
        assert_eq!((answered, place), (at, UNCHANGED));
        let mut room = Box::default();
        let at = &raw mut room;
        // SAFETY: a whole box of the test's own.
        assert_eq!(unsafe { on_empty_box(at) }, at);
    }

    #[test]
    fn a_box_keeps_its_kind_and_its_corners() {
        let mut measured = Box {
            kind: A_KIND,
            corner: [1.0, 2.0, 3.0],
            other: [5.0, 10.0, 19.0],
            ..Box::default()
        };
        // SAFETY: a whole box of the test's own.
        unsafe { on_measure(&raw mut measured) };
        assert_eq!(
            measured,
            Box {
                kind: A_KIND,
                corner: [1.0, 2.0, 3.0],
                other: [5.0, 10.0, 19.0],
                middle: [3.0, 6.0, 11.0],
                reach: f32::sqrt(84.0),
            }
        );
    }
}
