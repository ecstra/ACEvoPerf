//! The game's way to a place on a path, at each known build's own spot. It
//! walks the piece the place is on step by step and works out a point of the
//! path at each. Here the lengths of those steps are kept from the first
//! time, and only the last point is worked out.

#![expect(
    unsafe_code,
    reason = "the hook this fix has in the game, and the functions of the game behind it"
)]

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::{ptr, slice};

use engine::guard::guard;
use engine::patch::PatchError;
use game::{Unknown, running};

use super::places::{self, Places};
use super::steps::{self, Print};

/// Puts the place at this part of the path into the room and answers with
/// the room.
type Walk = unsafe extern "system-unwind" fn(path: usize, room: usize, part: f32) -> usize;

/// The same for a part of one piece.
type Point =
    unsafe extern "system-unwind" fn(path: usize, room: usize, piece: i32, part: f32) -> usize;

/// The most points of a path and steps of a piece that are taken for some.
const MOST_POINTS: usize = 0x1_0000;
const MOST_STEPS: u16 = 4_096;

/// What a feature answers, on the frame's thread, so it answers at once.
#[derive(Clone, Copy, Debug)]
pub struct Policy {
    /// The part of the piece the way ends at, where its steps are kept.
    pub part: fn(path: usize, way: &Way) -> Option<f32>,
    /// The steps of a piece that was measured, and whether the place they led
    /// to is the game's own.
    pub measured: fn(path: usize, way: &Way, steps: Vec<f32>, same: bool),
}

/// The way to a place on a path.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Way {
    pub print: Print,
    /// The piece it ends on, and how long the pieces before it are.
    pub piece: usize,
    pub before: f32,
    /// How long it is.
    pub wanted: f32,
    /// In how many steps a piece is walked.
    pub steps: u16,
}

struct Installed {
    walk: Walk,
    point: Point,
    policy: Policy,
}

/// Set before any call reaches the mod.
static INSTALLED: OnceLock<Installed> = OnceLock::new();

/// Whether the mod keeps out of it for the rest of the session.
static STANDS_DOWN: AtomicBool = AtomicBool::new(false);

/// Whether the game walks its paths itself for a while, which a test holds
/// against the mod's way.
static RESTS: AtomicBool = AtomicBool::new(false);

/// Why the game walks its paths step by step.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error(transparent)]
    Game(#[from] Unknown),
    #[error("the mod does not know where {0} looks for a place on a path")]
    NotOnThisBuild(&'static str),
    #[error("the paths are already looked after")]
    AlreadyInstalled,
    #[error(transparent)]
    Patch(#[from] PatchError),
}

/// Checks the build and every byte, then has `policy` keep the steps.
// #[gamma::skip(reason = "only the game's own exe has the bytes this changes")]
pub fn install(policy: Policy) -> Result<(), InstallError> {
    let (image, version) = running()?;
    let path = Places::of(version).ok_or(InstallError::NotOnThisBuild(version.name()))?;
    image.check(&path.walk.places())?;
    image.check(&path.point.places())?;
    image.check(&[
        (path.points.0, &path.points.1),
        (path.count.0, &path.count.1),
        (path.whole.0, &path.whole.1),
        (path.lengths.0, &path.lengths.1),
        (path.lengths_end.0, &path.lengths_end.1),
        (path.manner.0, &path.manner.1),
        (path.steps.0, &path.steps.1),
        (path.stands.0, &path.stands.1),
    ])?;
    let (walk, point) = (
        image.at(path.walk.function)?,
        image.at(path.point.function)?,
    );
    let installed = Installed {
        // SAFETY: the function whose bytes checked above takes the path, the room and the part, and answers with the room.
        walk: unsafe { std::mem::transmute::<usize, Walk>(walk) },
        // SAFETY: as above, with the piece in front of the part.
        point: unsafe { std::mem::transmute::<usize, Point>(point) },
        policy,
    };
    if INSTALLED.set(installed).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    let ours: Walk = on_walk;
    path.walk.go_to_ours(image, ours as usize)?;
    Ok(())
}

/// Leaves the paths to the game from now on.
pub fn stand_down() {
    STANDS_DOWN.store(true, Ordering::Relaxed);
}

/// Has the game walk its paths itself for as long as `rests` is so.
pub fn rest(rests: bool) {
    RESTS.store(rests, Ordering::Relaxed);
}

/// Somebody on a path is looked for.
unsafe extern "system-unwind" fn on_walk(path: usize, room: usize, part: f32) -> usize {
    let Some(installed) = INSTALLED.get() else {
        return room;
    };
    let known = guard(None, || {
        if STANDS_DOWN.load(Ordering::Relaxed) || RESTS.load(Ordering::Relaxed) {
            return None;
        }
        // SAFETY: the game asks for a place on this path right now, on this thread, so it is a whole one.
        let way = unsafe { way(path, part) }?;
        let part = (installed.policy.part)(path, &way);
        Some((way, part))
    });
    let Some((way, part_of_piece)) = known else {
        // SAFETY: the game's own function with the arguments the game passed.
        return unsafe { (installed.walk)(path, room, part) };
    };
    let piece = i32::try_from(way.piece).unwrap_or(0);
    if let Some(part) = part_of_piece {
        // SAFETY: the game's own function with the path and the room the game passed, for a piece the path has.
        return unsafe { (installed.point)(path, room, piece, part) };
    }
    let steps = measure(installed, path, piece, way.steps);
    let part_by_steps = steps::part(&steps, way.before, way.wanted);
    let ours = point(installed, path, piece, part_by_steps);
    // SAFETY: the game's own function with the arguments the game passed.
    let answer = unsafe { (installed.walk)(path, room, part) };
    // SAFETY: the function above has just put a place of three numbers there.
    let games = unsafe { ptr::with_exposed_provenance::<[f32; 3]>(room).read_unaligned() };
    guard((), || {
        let same = ours.map(f32::to_bits) == games.map(f32::to_bits);
        (installed.policy.measured)(path, &way, steps, same);
    });
    answer
}

/// The lengths of the steps of a piece, by the points the game has at their
/// ends.
fn measure(installed: &Installed, path: usize, piece: i32, steps: u16) -> Vec<f32> {
    let mut from = point(installed, path, piece, 0.0);
    steps::ends(steps)
        .map(|end| {
            let to = point(installed, path, piece, end);
            steps::step(std::mem::replace(&mut from, to), to)
        })
        .collect()
}

fn point(installed: &Installed, path: usize, piece: i32, part: f32) -> [f32; 3] {
    let mut room = [0.0_f32; 3];
    let at = (&raw mut room).expose_provenance();
    // SAFETY: the game's own function with a path the game asks about right now, a piece the path has, and room for the three numbers it writes.
    unsafe { (installed.point)(path, at, piece, part) };
    room
}

/// The way to this part of the path, or nothing where the game has a way of
/// its own for it.
///
/// # Safety
///
/// `path` is a path of the game's that nobody changes meanwhile.
unsafe fn way(path: usize, part: f32) -> Option<Way> {
    // SAFETY: as the caller says it.
    let own = unsafe {
        slice::from_raw_parts(ptr::with_exposed_provenance::<u8>(path), places::PATH_BYTES)
    };
    let place = |at: usize| Some(usize::from_le_bytes(*own.get(at..)?.first_chunk()?));
    let number = |at: usize| Some(u32::from_le_bytes(*own.get(at..)?.first_chunk()?));
    let (points, manner) = (place(places::PATH_POINTS)?, place(places::PATH_MANNER)?);
    let (lengths, end) = (
        place(places::PATH_LENGTHS)?,
        place(places::PATH_LENGTHS_END)?,
    );
    let whole = number(places::PATH_WHOLE)?;
    let long = f32::from_bits(whole);
    let pieces = end.checked_sub(lengths)? / size_of::<f32>();
    // where one of them is none the game takes what stands for an empty one
    if points == 0
        || manner == 0
        || lengths == 0
        || pieces == 0
        || pieces > MOST_POINTS
        || long.is_nan()
        || long <= 0.0
    {
        return None;
    }
    // SAFETY: the path has its points, whose number stands there.
    let count =
        unsafe { ptr::with_exposed_provenance::<u32>(points + places::POINTS_COUNT).read() };
    // SAFETY: the path has the manner it is walked in, with the number of steps there.
    let steps =
        unsafe { ptr::with_exposed_provenance::<i32>(manner + places::MANNER_STEPS).read() };
    let steps = u16::try_from(steps)
        .ok()
        .filter(|steps| (1..=MOST_STEPS).contains(steps))?;
    if count == 0 {
        return None;
    }
    // SAFETY: the game goes over the same lengths, from their start to their end.
    let lengths_of_all =
        unsafe { slice::from_raw_parts(ptr::with_exposed_provenance::<f32>(lengths), pieces) };
    let wanted = long * part.clamp(0.0, 1.0);
    let (piece, before) = steps::piece(lengths_of_all, wanted);
    let mut stands = [0; 16];
    let (matrix, _) = own.get(places::PATH_STANDS..)?.as_chunks();
    for (own, bytes) in stands.iter_mut().zip(matrix) {
        *own = u32::from_le_bytes(*bytes);
    }
    Some(Way {
        print: Print {
            points,
            lengths,
            count,
            length: lengths_of_all.get(piece)?.to_bits(),
            whole,
            stands,
        },
        piece,
        before,
        wanted,
        steps,
    })
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::sync::atomic::AtomicU32;

    use super::*;
    use crate::path_cache::steps::Kept;

    /// How often a point was worked out.
    static POINTS: AtomicU32 = AtomicU32::new(0);

    /// The steps of a piece of the test's path.
    const STEPS: u16 = 10;

    /// A path of three pieces along the first axis, whose points lie the
    /// closer the smaller the part is.
    fn place(piece: i32, part: f32) -> [f32; 3] {
        [
            f32::from(i16::try_from(piece).unwrap()) * 8.0 + part * part * 8.0,
            2.0,
            3.0,
        ]
    }

    fn put(room: usize, place: [f32; 3]) -> usize {
        // SAFETY: each caller below hands a room of three numbers of its own.
        unsafe { ptr::with_exposed_provenance_mut::<[f32; 3]>(room).write_unaligned(place) };
        room
    }

    unsafe extern "system-unwind" fn point(
        _path: usize,
        room: usize,
        piece: i32,
        part: f32,
    ) -> usize {
        POINTS.fetch_add(1, Ordering::Relaxed);
        put(room, place(piece, part))
    }

    /// The game's own walk, by the rule the tests of `steps` hold against it,
    /// and a wrong one where the test says so.
    static WRONG: AtomicBool = AtomicBool::new(false);

    unsafe extern "system-unwind" fn walk(path: usize, room: usize, part: f32) -> usize {
        // SAFETY: the test's own path, which nobody changes.
        let Some(way) = (unsafe { way(path, part) }) else {
            return put(room, [-1.0; 3]);
        };
        let piece = i32::try_from(way.piece).unwrap();
        let mut from = place(piece, 0.0);
        let steps: Vec<_> = steps::ends(way.steps)
            .map(|end| {
                let to = place(piece, end);
                steps::step(std::mem::replace(&mut from, to), to)
            })
            .collect();
        let mut place = place(piece, steps::part(&steps, way.before, way.wanted));
        if WRONG.load(Ordering::Relaxed) {
            place[1] += 0.5;
        }
        put(room, place)
    }

    static KEPT: Mutex<Option<Kept>> = Mutex::new(None);
    static SAME: Mutex<Vec<bool>> = Mutex::new(Vec::new());

    const POLICY: Policy = Policy {
        part: |path, way| {
            let mut kept = KEPT.lock().unwrap();
            let kept = kept.get_or_insert_with(Kept::default);
            kept.part(path, way.piece, &way.print, way.before, way.wanted)
        },
        measured: |path, way, steps, same| {
            SAME.lock().unwrap().push(same);
            let mut kept = KEPT.lock().unwrap();
            kept.as_mut()
                .unwrap()
                .keep(path, way.piece, way.print, steps);
        },
    };

    /// A path with these lengths of its pieces, and what hangs on it.
    struct Laid {
        path: Vec<u64>,
        _points: Box<[u32; 8]>,
        _manner: Box<[i32; 8]>,
        _lengths: Vec<f32>,
    }

    fn laid(lengths: &[f32], count: u32, steps: i32) -> Laid {
        let (mut points, mut manner) = (Box::new([0; 8]), Box::new([0; 8]));
        points[places::POINTS_COUNT / 4] = count;
        manner[places::MANNER_STEPS / 4] = steps;
        let lengths = lengths.to_vec();
        let mut path = vec![0_u64; places::PATH_BYTES.div_ceil(8)];
        let range = lengths.as_ptr_range();
        path[places::PATH_POINTS / 8] = points.as_ptr().expose_provenance() as u64;
        path[places::PATH_MANNER / 8] = manner.as_ptr().expose_provenance() as u64;
        path[places::PATH_LENGTHS / 8] = range.start.expose_provenance() as u64;
        path[places::PATH_LENGTHS_END / 8] = range.end.expose_provenance() as u64;
        path[places::PATH_WHOLE / 8] = u64::from(lengths.iter().sum::<f32>().to_bits());
        for (at, own) in path
            .iter_mut()
            .skip(places::PATH_STANDS / 8)
            .take(8)
            .enumerate()
        {
            *own = u64::try_from(at).unwrap() + 1;
        }
        Laid {
            path,
            _points: points,
            _manner: manner,
            _lengths: lengths,
        }
    }

    impl Laid {
        fn at(&self) -> usize {
            self.path.as_ptr().expose_provenance()
        }

        fn way(&self, part: f32) -> Option<Way> {
            // SAFETY: the test's own path, which nobody changes.
            unsafe { way(self.at(), part) }
        }
    }

    #[test]
    fn a_way_is_read_out_of_the_path() {
        let path = laid(&[8.0, 8.0, 8.0], 4, i32::from(STEPS));
        let way = path.way(0.5).unwrap();
        assert_eq!(
            (way.piece, way.before, way.wanted, way.steps),
            (1, 8.0, 12.0, STEPS)
        );
        assert_eq!((way.print.count, way.print.length), (4, 8.0_f32.to_bits()));
        assert_eq!(way.print.whole, 24.0_f32.to_bits());
        assert_eq!(way.print.stands[..4], [1, 0, 2, 0]);
        // before its start, behind its end and nowhere
        for (part, wanted) in [(-1.0, 0.0), (0.0, 0.0), (1.0, 24.0), (7.0, 24.0)] {
            assert_eq!(path.way(part).unwrap().wanted, wanted, "{part}");
        }
        assert!(path.way(f32::NAN).unwrap().wanted.is_nan());
        for broken in [
            laid(&[8.0], 0, 10),
            laid(&[8.0], 2, 0),
            laid(&[8.0], 2, -1),
            laid(&[8.0], 2, i32::from(MOST_STEPS) + 1),
            laid(&[], 2, 10),
            laid(&[0.0], 2, 10),
            laid(&[f32::NAN], 2, 10),
        ] {
            assert_eq!(broken.way(0.5), None);
        }
        assert!(laid(&[8.0], 2, i32::from(MOST_STEPS)).way(0.5).is_some());
        for nothing in [places::PATH_POINTS, places::PATH_MANNER] {
            let mut path = laid(&[8.0], 2, 10);
            path.path[nothing / 8] = 0;
            assert_eq!(path.way(0.5), None);
        }
        // as many pieces as there may be, and one more
        assert!(laid(&vec![1.0; MOST_POINTS], 2, 10).way(0.5).is_some());
        assert!(laid(&vec![1.0; MOST_POINTS + 1], 2, 10).way(0.5).is_none());
    }

    /// One test, since the hook has one place each for the game's functions,
    /// for the policy and for whether it stands down.
    #[test]
    fn a_piece_is_walked_once_and_known_from_then_on() {
        let installed = Installed {
            walk,
            point,
            policy: POLICY,
        };
        assert!(INSTALLED.set(installed).is_ok());
        let path = laid(&[8.0, 8.0, 8.0], 4, i32::from(STEPS));
        let ask = |part: f32| {
            let mut room = [0.0_f32; 3];
            let at = (&raw mut room).expose_provenance();
            let before = POINTS.load(Ordering::Relaxed);
            // SAFETY: the test's own path and room.
            assert_eq!(unsafe { on_walk(path.at(), at, part) }, at);
            let mut games = [0.0_f32; 3];
            // SAFETY: as above.
            unsafe { walk(path.at(), (&raw mut games).expose_provenance(), part) };
            assert_eq!(room, games, "{part}");
            POINTS.load(Ordering::Relaxed) - before
        };
        // the start, an end for each step and the place itself
        assert_eq!(ask(0.4), u32::from(STEPS) + 2);
        assert_eq!(ask(0.4), 1);
        assert_eq!(ask(0.45), 1);
        assert_eq!(ask(0.9), u32::from(STEPS) + 2);
        assert_eq!(ask(0.99), 1);
        assert_eq!(*SAME.lock().unwrap(), [true, true]);
        // while the mod rests the game walks by itself, and what is kept stays
        rest(true);
        assert_eq!(ask(0.4), 0);
        rest(false);
        assert_eq!(ask(0.4), 1);

        // where the game comes to another place it hears so, and gets its own
        WRONG.store(true, Ordering::Relaxed);
        ask(0.1);
        assert_eq!(SAME.lock().unwrap().pop(), Some(false));
        WRONG.store(false, Ordering::Relaxed);
        stand_down();
        assert_eq!(ask(0.4), 0);
        // and a path the mod leaves to the game goes there at once
        STANDS_DOWN.store(false, Ordering::Relaxed);
        let empty = laid(&[8.0], 0, 10);
        let mut room = [0.0_f32; 3];
        // SAFETY: as above.
        unsafe { on_walk(empty.at(), (&raw mut room).expose_provenance(), 0.5) };
        assert_eq!(room, [-1.0; 3]);
    }
}
