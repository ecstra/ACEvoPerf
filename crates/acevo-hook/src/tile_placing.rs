//! How a loading thread of the game places a texture's tiles, at each known
//! build's own spot. The graphics driver keeps a lock for all the tiles it is
//! handed in one call, and a frame that needs the driver meanwhile waits
//! (BUG-034). Here a feature says how many go in each part of the call. A
//! part names the whole of the texture's region and tells the driver to leave
//! all tiles but its own as they are, so any call can be cut anywhere.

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

/// One stretch of the pool, its kind, its first tile and how many it has,
/// each in the low half of a word.
type Stretch = [u64; 3];

const _: () = assert!(size_of::<Stretch>() == layout::STRETCH_BYTES);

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
        (placing.kind, &placing.kind_bytes),
        (placing.skipped, &placing.skipped_bytes),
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
    let whole = || {
        // SAFETY: the game's own function with the arguments the game passed.
        unsafe { (installed.place)(queue, texture, stretches, pool, regions) };
    };
    let Some(call) = guard(None, || Call::of(stretches, regions)) else {
        whole();
        return;
    };
    let mut placed = Placed {
        tiles: call.all,
        stretches: call.stretches.len(),
        regions: call.regions,
        parts: Vec::new(),
    };
    let mut from = 0;
    while from < call.stretches.len() {
        // a rule that fails has the rest go at once
        let tiles = guard(usize::MAX, || (installed.policy.next)(&placed.parts));
        // whatever it says, each round is one stretch further at least
        let to = call.reach(from, tiles).max(from.saturating_add(1));
        let all = from == 0 && to == call.stretches.len();
        let part = if all {
            None
        } else {
            guard(None, || call.part(from, to))
        };
        let since = Instant::now();
        let to = if let Some(part) = &part {
            let part = list_of(part);
            // SAFETY: the game's own function with the game's arguments, but for a list of the mod's own that outlives the call and names as many tiles as the game's.
            unsafe { (installed.place)(queue, texture, &raw const part, pool, regions) };
            to
        } else {
            // the whole of it puts each tile where a part has put it already
            whole();
            call.stretches.len()
        };
        placed.parts.push(Part {
            tiles: call.tiles_between(from, to),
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

/// The stretches as the game's function takes a list.
fn list_of(stretches: &[Stretch]) -> List {
    let start = stretches.as_ptr().expose_provenance();
    let end = start.saturating_add(size_of_val(stretches));
    List {
        start,
        end,
        room: end,
    }
}

/// What a call of the game's asks for.
#[derive(Debug, PartialEq, Eq)]
struct Call {
    stretches: Vec<Stretch>,
    /// How many tiles each of those has.
    tiles: Vec<usize>,
    /// And all of them together.
    all: usize,
    /// How many regions of the texture they go to.
    regions: usize,
}

impl Call {
    /// None where the lists do not read as such or do not have as many tiles
    /// as each other.
    fn of(stretches: *const List, regions: *const List) -> Option<Call> {
        let (bytes, tiles) = entries(stretches, layout::STRETCH_BYTES, layout::STRETCH_TILES)?;
        let (_, of_regions) = entries(regions, layout::REGION_BYTES, layout::REGION_TILES)?;
        let sum = |tiles: &[usize]| {
            tiles
                .iter()
                .try_fold(0_usize, |sum, tiles| sum.checked_add(*tiles))
        };
        let all = sum(&tiles)?;
        let (words, _) = bytes.as_chunks::<8>();
        let (stretches, _) = words.as_chunks::<3>();
        let stretches = stretches
            .iter()
            .map(|stretch| stretch.map(u64::from_le_bytes))
            .collect();
        (sum(&of_regions)? == all).then_some(Call {
            stretches,
            tiles,
            all,
            regions: of_regions.len(),
        })
    }

    fn tiles_between(&self, from: usize, to: usize) -> usize {
        self.tiles.get(from..to).unwrap_or_default().iter().sum()
    }

    /// The farthest stretch up to which there are at most `tiles` from
    /// `from` on, and at least the next one.
    fn reach(&self, from: usize, tiles: usize) -> usize {
        let mut left = tiles;
        let fit = self
            .tiles
            .iter()
            .skip(from)
            .take_while(|own| {
                let fits = left.checked_sub(**own);
                left = fits.unwrap_or(0);
                fits.is_some()
            })
            .count();
        from.saturating_add(fit.max(1))
    }

    /// The stretches from one to another, with all others left as they are.
    fn part(&self, from: usize, to: usize) -> Option<Vec<Stretch>> {
        let skipped = |from: usize, to: usize| {
            let tiles = u64::try_from(self.tiles_between(from, to)).ok()?;
            Some((tiles > 0).then_some([u64::from(layout::STRETCH_SKIPPED), 0, tiles]))
        };
        let before = skipped(0, from)?;
        let behind = skipped(to, self.tiles.len())?;
        let own = self.stretches.get(from..to)?;
        Some(
            before
                .into_iter()
                .chain(own.iter().copied())
                .chain(behind)
                .collect(),
        )
    }
}

/// The bytes of a list of the game's, and how many tiles each entry of `each`
/// bytes names at `tiles` in it.
fn entries(list: *const List, each: usize, tiles: usize) -> Option<(Vec<u8>, Vec<usize>)> {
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
    Some((all, of_each?))
}

#[cfg(test)]
mod tests {
    use std::ptr;
    use std::sync::Mutex;

    use super::*;

    /// The kind of a stretch that names places in the pool.
    const PLACES: u32 = 0;

    /// Stretches by their kind, their first tile and how many they have, with
    /// something in the bytes nobody reads.
    fn stretches(own: &[(u32, u32, u32)]) -> Vec<u8> {
        own.iter()
            .flat_map(|&(kind, first, tiles)| [kind, 0xAB, first, 0xCD, tiles, 0xEF])
            .flat_map(u32::to_le_bytes)
            .collect()
    }

    /// Single tiles from these places in the pool.
    fn singles(places: &[u32]) -> Vec<u8> {
        let own: Vec<_> = places.iter().map(|place| (PLACES, *place, 1)).collect();
        stretches(&own)
    }

    fn regions(tiles: &[u32]) -> Vec<u8> {
        let mut all = vec![0; layout::REGION_BYTES * tiles.len()];
        for (entry, tiles) in all.chunks_mut(layout::REGION_BYTES).zip(tiles) {
            entry[layout::REGION_TILES..][..4].copy_from_slice(&tiles.to_le_bytes());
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

    /// The texture of a test, the place in the pool that each of its tiles
    /// has, and how many tiles each call of the game's function set.
    static TEXTURE: Mutex<(Vec<Option<u32>>, Vec<usize>)> = Mutex::new((Vec::new(), Vec::new()));
    static DONE: Mutex<Vec<Placed>> = Mutex::new(Vec::new());
    static WATCHED: Mutex<Vec<usize>> = Mutex::new(Vec::new());

    /// Places tiles as the driver does, over a texture that is one region
    /// after the other.
    unsafe extern "system-unwind" fn place(
        queue: usize,
        texture: usize,
        stretches: *const List,
        pool: usize,
        regions: *const List,
    ) {
        assert_eq!([queue, texture, pool], [1, 2, 3]);
        let mut own = TEXTURE.lock().unwrap();
        if stretches.is_null() {
            own.1.push(0);
            return;
        }
        let (bytes, tiles) =
            entries(stretches, layout::STRETCH_BYTES, layout::STRETCH_TILES).unwrap();
        let (_, of_regions) = entries(regions, layout::REGION_BYTES, layout::REGION_TILES).unwrap();
        // the driver wants both lists to have as many
        assert_eq!(tiles.iter().sum::<usize>(), of_regions.iter().sum());
        let (mut at, mut set) = (0, 0);
        for (stretch, tiles) in bytes.chunks(layout::STRETCH_BYTES).zip(tiles) {
            let word = |at: usize| u32::from_le_bytes(stretch[at..at + 4].try_into().unwrap());
            for tile in 0..tiles {
                if word(0) != layout::STRETCH_SKIPPED {
                    own.0[at] = Some(word(8) + u32::try_from(tile).unwrap());
                    set += 1;
                }
                at += 1;
            }
        }
        own.1.push(set);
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

    /// Where each tile of the texture ends up, how many each call set and
    /// what the feature was told.
    fn go(
        stretches: &[u8],
        regions: &[u8],
        tiles: usize,
    ) -> (Vec<Option<u32>>, Vec<usize>, Option<Placed>) {
        *TEXTURE.lock().unwrap() = (vec![None; tiles], Vec::new());
        let (stretches, regions) = (of(stretches), of(regions));
        // SAFETY: the stand in reads the two lists alone, which outlive the call.
        unsafe { on_place(1, 2, &raw const stretches, 3, &raw const regions) };
        let (texture, calls) = std::mem::take(&mut *TEXTURE.lock().unwrap());
        (texture, calls, DONE.lock().unwrap().pop())
    }

    fn some(places: &[u32]) -> Vec<Option<u32>> {
        places.iter().copied().map(Some).collect()
    }

    #[test]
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

        // ten tiles from all over the pool for one region, as the ground has them
        let spots = [70, 3, 912, 44, 5, 16_000, 8, 23, 1, 0];
        let (texture, calls, placed) = go(&singles(&spots), &regions(&[10]), 10);
        assert_eq!(texture, some(&spots));
        assert_eq!(calls, [2, 4, 4]);
        let placed = placed.unwrap();
        let tiles: Vec<_> = placed.parts.iter().map(|part| part.tiles).collect();
        assert_eq!(tiles, [2, 4, 4]);
        assert_eq!(
            [placed.tiles, placed.stretches, placed.regions],
            [10, 10, 1]
        );
        // and for a region each
        let (texture, calls, placed) = go(&singles(&spots), &regions(&[1; 10]), 10);
        assert_eq!((texture, calls), (some(&spots), vec![2, 4, 4]));
        assert_eq!(placed.unwrap().regions, 10);

        // a stretch of several tiles stays whole, and what the game itself leaves as it is does too
        let mixed = stretches(&[
            (PLACES, 50, 3),
            (layout::STRETCH_SKIPPED, 0, 2),
            (PLACES, 9, 1),
        ]);
        let (texture, calls, placed) = go(&mixed, &regions(&[4, 2]), 6);
        assert_eq!(texture, [Some(50), Some(51), Some(52), None, None, Some(9)]);
        assert_eq!(calls, [3, 1]);
        let placed = placed.unwrap();
        let tiles: Vec<_> = placed.parts.iter().map(|part| part.tiles).collect();
        assert_eq!(tiles, [3, 3]);

        // a rule that fails has the rest go at once
        let one_first = stretches(&[(PLACES, 7, 1), (PLACES, 20, 2), (PLACES, 30, 5)]);
        let (texture, calls, _) = go(&one_first, &regions(&[8]), 8);
        assert_eq!(texture, some(&[7, 20, 21, 30, 31, 32, 33, 34]));
        assert_eq!(calls, [1, 7]);
        // and one that fits the first part goes as the game asked for it
        let (texture, calls, _) = go(&singles(&[6, 4]), &regions(&[2]), 2);
        assert_eq!((texture, calls), (some(&[6, 4]), vec![2]));

        // lists that are not there are the game's own business
        // SAFETY: the stand in does not look at them.
        unsafe { on_place(1, 2, ptr::null(), 3, ptr::null()) };
        assert_eq!(TEXTURE.lock().unwrap().1, [0]);
        assert!(DONE.lock().unwrap().is_empty());
        assert_eq!(*WATCHED.lock().unwrap(), [10, 10, 6, 8, 2]);
    }

    #[test]
    fn a_part_leaves_all_tiles_but_its_own_as_they_are() {
        let bytes = stretches(&[(PLACES, 50, 3), (PLACES, 8, 1), (PLACES, 9, 1)]);
        let texture = regions(&[5]);
        let (own, texture) = (of(&bytes), of(&texture));
        let call = Call::of(&raw const own, &raw const texture).unwrap();
        let skipped = |tiles| [2, 0, tiles];
        let part = |from, to| call.part(from, to).unwrap();
        assert_eq!(part(0, 1), [call.stretches[0], skipped(2)]);
        assert_eq!(part(1, 2), [skipped(3), call.stretches[1], skipped(1)]);
        assert_eq!(
            part(1, 3)[..],
            [&[skipped(3)], &call.stretches[1..]].concat()
        );
        assert_eq!(part(0, 3), call.stretches);
        assert_eq!(call.part(1, 4), None);
    }

    #[test]
    fn a_part_reaches_as_far_as_its_tiles_go_and_one_stretch_at_least() {
        let bytes = stretches(&[
            (PLACES, 0, 2),
            (PLACES, 5, 1),
            (PLACES, 9, 4),
            (PLACES, 20, 1),
        ]);
        let texture = regions(&[8]);
        let (own, texture) = (of(&bytes), of(&texture));
        let call = Call::of(&raw const own, &raw const texture).unwrap();
        for (from, tiles, to) in [
            (0, 0, 1),
            (0, 2, 1),
            (0, 3, 2),
            (0, 6, 2),
            (0, 7, 3),
            (0, usize::MAX, 4),
            (1, 1, 2),
            (2, 1, 3),
            (2, 4, 3),
            (2, 5, 4),
            (3, 9, 4),
        ] {
            assert_eq!(call.reach(from, tiles), to, "{tiles} from {from}");
        }
    }

    #[test]
    fn lists_of_other_lengths_are_left_to_the_game() {
        for (own, texture) in [(&[1, 2][..], &[3][..]), (&[1, 2, 3], &[1, 1]), (&[1], &[2])] {
            let (own, texture) = (singles(own), regions(texture));
            let (own, texture) = (of(&own), of(&texture));
            assert_eq!(Call::of(&raw const own, &raw const texture), None);
        }
    }

    #[test]
    fn a_list_that_does_not_read_as_one_is_left_alone() {
        let bytes = singles(&[4, 5]);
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
        let bytes = regions(&vec![1; 65_537]);
        let whole = of(&bytes);
        let most = List {
            end: whole.end - layout::REGION_BYTES,
            ..whole
        };
        let count = |list: List| {
            let list = entries(&raw const list, layout::REGION_BYTES, layout::REGION_TILES);
            list.map(|(_, tiles)| tiles.len())
        };
        assert_eq!(count(most), Some(65_536));
        assert_eq!(count(whole), None);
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
