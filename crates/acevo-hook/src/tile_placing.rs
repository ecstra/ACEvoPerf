//! How a loading thread of the game places a texture's tiles, at each known
//! build's own spot. The graphics driver keeps a lock for all the tiles it is
//! handed in one call, and a frame that needs the driver meanwhile waits
//! (BUG-034). Here a feature says how many go in each part of the call.

use std::sync::OnceLock;
use std::time::{Duration, Instant};

use acevo_sys::game::{self, TilePlacing, layout};

use crate::guard::guard;
use crate::patch::{Cave, Image, PatchError, code, redirect_call};
use crate::process::read_memory;

/// Hands the driver the places in `pool` that `stretches` name for the
/// `regions` of `texture`.
type Place = unsafe extern "system-unwind" fn(
    queue: usize,
    texture: usize,
    stretches: *const List,
    pool: usize,
    regions: *const List,
);

/// The most stretches or regions a list is read for.
const MOST: usize = 65_536;

/// A list of the game's, by its first byte, the one behind its last and the
/// one behind its room.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct List {
    start: usize,
    end: usize,
    room: usize,
}

/// One part of a call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Part {
    pub tiles: usize,
    pub took: Duration,
}

/// A texture whose tiles are placed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Placed {
    pub tiles: usize,
    pub stretches: usize,
    pub regions: usize,
    pub parts: Vec<Part>,
}

/// What a feature answers and hears, on whichever loading thread it is, each
/// at once.
#[derive(Clone, Copy, Debug)]
pub struct Policy {
    /// How many tiles the next part has, after these.
    pub next: fn(&[Part]) -> usize,
    /// All of a texture's tiles are placed.
    pub done: fn(&Placed),
}

struct Installed {
    place: Place,
    policy: Policy,
}

/// Set before any call reaches the mod.
static INSTALLED: OnceLock<Installed> = OnceLock::new();

/// Who else hears of each texture, in a development build.
static WATCHER: OnceLock<fn(&Placed)> = OnceLock::new();

/// Why each texture is placed at once as it always was.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error("the game's exe was not found in the process")]
    NoImage,
    #[error("the exe's build stamp could not be read")]
    NoStamp,
    #[error("the exe's build stamp is {0:#010X}, not a build whose patch spots the mod knows")]
    OtherBuild(u32),
    #[error("the mod does not know how {0} places a texture's tiles")]
    NotOnThisBuild(&'static str),
    #[error("the placing of tiles is already looked after")]
    AlreadyInstalled,
    #[error(transparent)]
    Patch(#[from] PatchError),
}

/// Checks the build and every byte, then has `policy` say how many tiles go
/// at once.
pub fn install(policy: Policy) -> Result<(), InstallError> {
    // the first install changed the bytes checked below
    if INSTALLED.get().is_some() {
        return Err(InstallError::AlreadyInstalled);
    }
    let image = Image::main().ok_or(InstallError::NoImage)?;
    let stamp = image.stamp().ok_or(InstallError::NoStamp)?;
    let build = game::build(stamp).ok_or(InstallError::OtherBuild(stamp))?;
    let placing = build
        .tile_placing
        .as_ref()
        .ok_or(InstallError::NotOnThisBuild(build.name))?;
    check(image, placing)?;
    let load = &placing.load;
    let place = image.address(load.thunk).ok_or(PatchError::OutOfReach)?;
    let installed = Installed {
        // SAFETY: the call checked above hands the thunk these five places alone, and its answer is not read.
        place: unsafe { std::mem::transmute::<usize, Place>(place) },
        policy,
    };
    if INSTALLED.set(installed).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    let ours: Place = on_place;
    let cave = Cave::reserve(image, code::JUMP_LEN)?;
    cave.fill(&code::jump(ours as usize))?;
    let call = load
        .run
        .checked_add(load.call_at)
        .ok_or(PatchError::OutOfReach)?;
    redirect_call(image, call, load.thunk, cave.address())?;
    Ok(())
}

/// Has `watcher` hear of each texture too, on the loading threads. Says
/// whether it is the first to.
pub fn watch(watcher: fn(&Placed)) -> bool {
    WATCHER.set(watcher).is_ok()
}

fn check(image: Image, placing: &TilePlacing) -> Result<(), PatchError> {
    image.check(&[
        (placing.load.run, placing.load.bytes),
        (placing.load.thunk, &placing.thunk_bytes),
        (placing.place, &placing.place_bytes),
        (placing.stretch, &placing.stretch_bytes),
        (placing.next_stretch, &placing.next_stretch_bytes),
        (placing.region, &placing.region_bytes),
        (placing.next_region, &placing.next_region_bytes),
    ])
}

/// A loading thread places the tiles of one texture.
unsafe extern "system-unwind" fn on_place(
    queue: usize,
    texture: usize,
    stretches: *const List,
    pool: usize,
    regions: *const List,
) {
    let Some(installed) = INSTALLED.get() else {
        return;
    };
    let cut = guard(None, || Cut::of(stretches, regions));
    let Some(cut) = cut else {
        // SAFETY: the game's own function with the arguments the game passed.
        unsafe { (installed.place)(queue, texture, stretches, pool, regions) };
        return;
    };
    let mut placed = Placed {
        tiles: cut.tiles(),
        stretches: cut.stretches.count,
        regions: cut.regions.count,
        parts: Vec::new(),
    };
    let mut from = Mark::default();
    while from.tiles < placed.tiles {
        // a rule that fails has the rest go at once
        let tiles = guard(usize::MAX, || (installed.policy.next)(&placed.parts));
        let to = cut.reach(from, tiles);
        let part = cut.part(from, to);
        let since = Instant::now();
        // SAFETY: the game's own function with the game's arguments, but for lists that name a part of the game's own entries, which stay as long as this call.
        unsafe { (installed.place)(queue, texture, &raw const part.0, pool, &raw const part.1) };
        placed.parts.push(Part {
            tiles: to.tiles.saturating_sub(from.tiles),
            took: since.elapsed(),
        });
        from = to;
    }
    guard((), || {
        (installed.policy.done)(&placed);
        if let Some(watcher) = WATCHER.get() {
            watcher(&placed);
        }
    });
}

/// How far a call has come in both lists.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Mark {
    stretches: usize,
    regions: usize,
    tiles: usize,
}

/// One of the two lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Entries {
    start: usize,
    count: usize,
    /// The bytes of one.
    each: usize,
}

impl Entries {
    /// Those from one to another, as the game's functions take a list.
    fn between(self, from: usize, to: usize) -> List {
        let at = |entry: usize| self.start.saturating_add(entry.saturating_mul(self.each));
        List {
            start: at(from),
            end: at(to),
            room: at(to),
        }
    }
}

/// A call's two lists and every place where both may be cut.
#[derive(Debug)]
struct Cut {
    stretches: Entries,
    regions: Entries,
    /// Where the same number of tiles is behind in both, in their order. The
    /// last one is the end.
    marks: Vec<Mark>,
}

impl Cut {
    /// None where the lists do not read as such or do not end together.
    fn of(stretches: *const List, regions: *const List) -> Option<Cut> {
        let (stretches, of_stretches) =
            entries(stretches, layout::STRETCH_BYTES, layout::STRETCH_TILES)?;
        let (regions, of_regions) = entries(regions, layout::REGION_BYTES, layout::REGION_TILES)?;
        let mut marks = Vec::new();
        let mut at = Mark::default();
        let mut in_regions = 0_usize;
        let mut each = of_regions.iter();
        for tiles in &of_stretches {
            at.stretches = at.stretches.checked_add(1)?;
            at.tiles = at.tiles.checked_add(*tiles)?;
            while in_regions < at.tiles {
                in_regions = in_regions.checked_add(*each.next()?)?;
                at.regions = at.regions.checked_add(1)?;
            }
            if in_regions == at.tiles {
                marks.push(at);
            }
        }
        let end = marks.last()?;
        let whole = end.stretches == stretches.count && end.regions == regions.count;
        whole.then_some(Cut {
            stretches,
            regions,
            marks,
        })
    }

    fn tiles(&self) -> usize {
        self.marks.last().map_or(0, |end| end.tiles)
    }

    /// The farthest place at most `tiles` after `from`, and at least the
    /// next one.
    fn reach(&self, from: Mark, tiles: usize) -> Mark {
        let most = from.tiles.saturating_add(tiles);
        let next = self.marks.partition_point(|mark| mark.tiles <= from.tiles);
        let last = self.marks.partition_point(|mark| mark.tiles <= most);
        let to = next.max(last.saturating_sub(1));
        self.marks.get(to).copied().unwrap_or(from)
    }

    fn part(&self, from: Mark, to: Mark) -> (List, List) {
        (
            self.stretches.between(from.stretches, to.stretches),
            self.regions.between(from.regions, to.regions),
        )
    }
}

/// A list of the game's and how many tiles each entry of `each` bytes names
/// at `tiles` in it.
fn entries(list: *const List, each: usize, tiles: usize) -> Option<(Entries, Vec<usize>)> {
    let mut own = [0; size_of::<List>()];
    if !read_memory(list.addr(), &mut own) {
        return None;
    }
    let (words, _) = own.as_chunks::<8>();
    let &[start, end, _] = words else {
        return None;
    };
    let (start, end) = (usize::from_le_bytes(start), usize::from_le_bytes(end));
    let bytes = end.checked_sub(start)?;
    let count = bytes.checked_div(each)?;
    if count == 0 || count > MOST || !bytes.is_multiple_of(each) {
        return None;
    }
    let mut all = vec![0; bytes];
    if !read_memory(start, &mut all) {
        return None;
    }
    let of_each: Option<Vec<_>> = all
        .chunks_exact(each)
        .map(|entry| {
            let own = entry.get(tiles..)?.first_chunk()?;
            usize::try_from(u32::from_le_bytes(*own)).ok()
        })
        .collect();
    let of_each = of_each?;
    // one of no tiles would stand on either side of a cut
    (!of_each.contains(&0)).then_some((Entries { start, count, each }, of_each))
}

#[cfg(test)]
mod tests {
    use std::ptr;
    use std::sync::Mutex;

    use super::*;

    /// An entry of either list by its own number and its tiles.
    fn list(each: usize, at: usize, tiles: &[u32]) -> Vec<u8> {
        let mut all = vec![0; each * tiles.len()];
        for (number, (entry, tiles)) in all.chunks_mut(each).zip(tiles).enumerate() {
            entry[0] = u8::try_from(number).unwrap();
            entry[at..at + 4].copy_from_slice(&tiles.to_le_bytes());
        }
        all
    }

    fn of(bytes: &[u8]) -> List {
        let start = bytes.as_ptr().expose_provenance();
        List {
            start,
            end: start + bytes.len(),
            room: start + bytes.len(),
        }
    }

    /// The numbers and the tiles of a list's entries.
    fn read(list: *const List, each: usize, at: usize) -> Vec<(u8, usize)> {
        let (entries, tiles) = entries(list, each, at).unwrap();
        let numbers = (0..entries.count).map(|entry| {
            let mut number = [0];
            assert!(read_memory(entries.start + entry * each, &mut number));
            number[0]
        });
        numbers.zip(tiles).collect()
    }

    /// Each call of the game's function, its stretches and its regions.
    type Call = (Vec<(u8, usize)>, Vec<(u8, usize)>);

    static CALLS: Mutex<Vec<Call>> = Mutex::new(Vec::new());
    static DONE: Mutex<Vec<Placed>> = Mutex::new(Vec::new());
    static WATCHED: Mutex<Vec<usize>> = Mutex::new(Vec::new());

    unsafe extern "system-unwind" fn place(
        queue: usize,
        texture: usize,
        stretches: *const List,
        pool: usize,
        regions: *const List,
    ) {
        assert_eq!([queue, texture, pool], [1, 2, 3]);
        let call = if stretches.is_null() {
            (Vec::new(), Vec::new())
        } else {
            (
                read(stretches, layout::STRETCH_BYTES, layout::STRETCH_TILES),
                read(regions, layout::REGION_BYTES, layout::REGION_TILES),
            )
        };
        CALLS.lock().unwrap().push(call);
    }

    /// Two tiles, then four, then all but where the first part had just one,
    /// on which the feature fails.
    const TWO_FOUR: Policy = Policy {
        next: |parts| match parts {
            [] => 2,
            [first] => {
                assert_ne!(first.tiles, 1, "the mod's own work failed");
                4
            }
            _ => usize::MAX,
        },
        done: |placed| DONE.lock().unwrap().push(placed.clone()),
    };

    fn go(stretches: &[u32], regions: &[u32]) -> (Vec<Call>, Option<Placed>) {
        let stretches = list(layout::STRETCH_BYTES, layout::STRETCH_TILES, stretches);
        let regions = list(layout::REGION_BYTES, layout::REGION_TILES, regions);
        let (stretches, regions) = (of(&stretches), of(&regions));
        // SAFETY: the stand in reads the two lists alone, which outlive the call.
        unsafe { on_place(1, 2, &raw const stretches, 3, &raw const regions) };
        let calls = std::mem::take(&mut *CALLS.lock().unwrap());
        (calls, DONE.lock().unwrap().pop())
    }

    fn tiles(placed: &Placed) -> Vec<usize> {
        placed.parts.iter().map(|part| part.tiles).collect()
    }

    #[test]
    #[expect(
        clippy::deref_addrof,
        reason = "a list made for one line is handed on by its place, as the game does it"
    )]
    fn a_texture_is_placed_in_parts_that_together_are_the_call_as_it_was() {
        let installed = Installed {
            place,
            policy: TWO_FOUR,
        };
        assert!(INSTALLED.set(installed).is_ok());
        assert!(matches!(
            install(TWO_FOUR),
            Err(InstallError::AlreadyInstalled)
        ));
        assert!(watch(|placed| WATCHED.lock().unwrap().push(placed.tiles)));
        assert!(!watch(|_| {}));

        // ten tiles, each a stretch and a region of its own
        let (calls, placed) = go(&[1; 10], &[1; 10]);
        let placed = placed.unwrap();
        assert_eq!(tiles(&placed), [2, 4, 4]);
        assert_eq!(
            [placed.tiles, placed.stretches, placed.regions],
            [10, 10, 10]
        );
        assert_eq!(calls.len(), 3);
        for list in [0, 1] {
            let all: Vec<_> = calls
                .iter()
                .flat_map(|call| if list == 0 { &call.0 } else { &call.1 })
                .copied()
                .collect();
            let whole: Vec<_> = (0..10).map(|number| (number, 1)).collect();
            assert_eq!(all, whole);
        }

        // a region of several stretches is never cut in two
        let (calls, placed) = go(&[1, 1, 1, 1, 1, 1, 1, 1], &[1, 3, 4]);
        assert_eq!(tiles(&placed.unwrap()), [1, 7]);
        assert_eq!(calls[0], (vec![(0, 1)], vec![(0, 1)]));
        assert_eq!(calls[1].1, [(1, 3), (2, 4)]);
        assert_eq!(calls[1].0.len(), 7);
        // nor is a stretch of several regions
        let (calls, placed) = go(&[5, 2, 6], &[1, 1, 3, 2, 6]);
        assert_eq!(tiles(&placed.unwrap()), [5, 2, 6]);
        assert_eq!(calls[0], (vec![(0, 5)], vec![(0, 1), (1, 1), (2, 3)]));
        assert_eq!(calls[2], (vec![(2, 6)], vec![(4, 6)]));
        // one that has no cut goes whole
        let (calls, placed) = go(&[3, 4], &[4, 3]);
        assert_eq!(tiles(&placed.unwrap()), [7]);
        assert_eq!(calls.len(), 1);

        // lists that do not fit each other are the game's own business
        for (stretches, regions) in [
            (&[1, 1][..], &[1, 1, 1][..]),
            (&[1, 1, 1], &[1, 1]),
            (&[2], &[1]),
            (&[1, 0, 1], &[1, 1]),
        ] {
            let (stretches, regions) = (
                list(layout::STRETCH_BYTES, layout::STRETCH_TILES, stretches),
                list(layout::REGION_BYTES, layout::REGION_TILES, regions),
            );
            assert!(Cut::of(&raw const *&of(&stretches), &raw const *&of(&regions)).is_none());
        }
        // SAFETY: the stand in does not look at lists that are not there.
        unsafe { on_place(1, 2, ptr::null(), 3, ptr::null()) };
        assert_eq!(CALLS.lock().unwrap().len(), 1);
        assert!(DONE.lock().unwrap().is_empty());
        assert_eq!(*WATCHED.lock().unwrap(), [10, 8, 13, 7]);
    }

    #[test]
    fn a_list_that_does_not_read_as_one_is_left_alone() {
        let bytes = list(layout::STRETCH_BYTES, layout::STRETCH_TILES, &[1, 1]);
        let whole = of(&bytes);
        let read = |list: List| {
            entries(
                &raw const list,
                layout::STRETCH_BYTES,
                layout::STRETCH_TILES,
            )
        };
        assert_eq!(read(whole).unwrap().1, [1, 1]);
        for (start, end) in [
            (whole.start, whole.start),
            (whole.end, whole.start),
            (whole.start, whole.end - 1),
            (0, 0),
            (0, layout::STRETCH_BYTES),
            (whole.start, whole.start + 65_537 * layout::STRETCH_BYTES),
        ] {
            assert_eq!(
                read(List {
                    start,
                    end,
                    ..whole
                }),
                None,
                "{start:#X}"
            );
        }
    }

    #[test]
    fn a_list_is_cut_up_to_65_536_entries() {
        let bytes = list_of_ones(65_537);
        let whole = of(&bytes);
        let most = List {
            end: whole.end - layout::REGION_BYTES,
            ..whole
        };
        let count = |list: List| {
            let list = entries(&raw const list, layout::REGION_BYTES, layout::REGION_TILES);
            list.map(|(entries, _)| entries.count)
        };
        assert_eq!(count(most), Some(65_536));
        assert_eq!(count(whole), None);
    }

    /// So many regions of one tile each.
    fn list_of_ones(count: usize) -> Vec<u8> {
        let mut all = vec![0; count * layout::REGION_BYTES];
        for entry in all.chunks_mut(layout::REGION_BYTES) {
            entry[layout::REGION_TILES] = 1;
        }
        all
    }

    #[test]
    fn a_program_whose_bytes_differ_is_left_alone() {
        // the test's own program has none of the game's code
        let placing = game::V0_10_2.tile_placing.as_ref().unwrap();
        assert!(matches!(
            check(Image::main().unwrap(), placing),
            Err(PatchError::BytesDiffer { rva }) if rva == placing.load.run
        ));
    }
}
