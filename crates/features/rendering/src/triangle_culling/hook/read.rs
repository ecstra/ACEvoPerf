//! What the game is about to hand the card for a pass, read where the pass's
//! recording reads it.

use std::ffi::c_void;
use std::ptr;

use engine::com;
use engine::process::{read_counts, read_pointer, read_words};

use super::card::Values;
use super::plan::Tables;
use crate::shared::pass_draws::Stretch;
use crate::triangle_culling::places;

/// The texture of Direct3D's whose depth the pass draws into, a live
/// `ID3D12Resource`.
pub(super) fn depth(stretch: &Stretch) -> Option<*mut c_void> {
    let direct = depth_address(stretch.at)?;
    let direct = ptr::with_exposed_provenance_mut(direct);
    com::plausible(direct).then_some(direct)
}

fn depth_address(pass: usize) -> Option<usize> {
    let view = pointer(pass, places::PASS_DEPTH)?;
    let texture = pointer(view, places::VIEW_TEXTURE)?;
    pointer(texture, places::TEXTURE_DIRECT)
}

/// The card's addresses of the pass's values and tables, or none where one of
/// them is not there.
pub(super) fn values(stretch: &Stretch) -> Option<Values> {
    let [frame, pass] = [places::VALUES_FRAME, places::VALUES_PASS]
        .map(|at| word(stretch.values, at).filter(|&address| address != 0));
    let shared = pointer(stretch.renderer, places::RENDERER_SHARED)?;
    let things = pointer(shared, places::SHARED_THINGS)?;
    // the buffer names the heap its entry lies in
    if pointer(things, places::THINGS_SHARED)? != shared {
        return None;
    }
    let heap = shared.checked_add(places::SHARED_HEAP)?;
    let tables = Tables {
        start: word(heap, places::HEAP_START).filter(|&start| start != 0)?,
        step: word(heap, places::HEAP_STEP)?,
    };
    Some(Values {
        frame: frame?,
        pass: pass?,
        things: table(tables, things, places::THINGS_ENTRY)?,
        heap: ptr::with_exposed_provenance_mut(pointer(heap, places::HEAP_DIRECT)?),
        tables,
    })
}

/// The card's address of the entry whose number stands `at` bytes into
/// `owner`, none for a number of -1.
fn table(tables: Tables, owner: usize, at: usize) -> Option<u64> {
    let [number] = read_counts(owner.checked_add(at)?)?;
    let number = i32::try_from(number).ok()?;
    u64::try_from(number)
        .ok()?
        .checked_mul(tables.step)?
        .checked_add(tables.start)
}

fn word(object: usize, at: usize) -> Option<u64> {
    let [word] = read_words(object.checked_add(at)?)?;
    Some(word)
}

fn pointer(object: usize, at: usize) -> Option<usize> {
    read_pointer(object.checked_add(at)?).filter(|&pointer| pointer != 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::pass_draws::Pass;

    /// The game's objects, laid out as it has them, in words of eight bytes.
    struct Game {
        renderer: Vec<u64>,
        shared: Vec<u64>,
        things: Vec<u64>,
        values: Vec<u64>,
    }

    fn address(object: &[u64]) -> u64 {
        object.as_ptr().expose_provenance() as u64
    }

    /// Writes an `i32` into the lower or the upper half of its word.
    fn put(object: &mut [u64], at: usize, number: i32) {
        let word = &mut object[at / 8];
        let shift = at % 8 * 8;
        *word &= !(0xFFFF_FFFF << shift);
        *word |= u64::from(number.cast_unsigned()) << shift;
    }

    impl Game {
        /// With the numbers of the frame captured at 50 fps, whose heap has
        /// 32 bytes an entry.
        fn new() -> Game {
            let mut game = Game {
                renderer: vec![0; 0x30 / 8],
                shared: vec![0; 0xD3B8 / 8],
                things: vec![0; 0x48 / 8],
                values: vec![0xF000, 0xF800],
            };
            put(&mut game.things, 0x40, 606_212);
            game.shared[(0x2D8 + 0x08) / 8] = 32;
            game.shared[(0x2D8 + 0x18) / 8] = 0x10_0000;
            game.shared[(0x2D8 + 0x20) / 8] = 0x7000;
            game.shared[0xD3B0 / 8] = address(&game.things);
            game.things[0x20 / 8] = address(&game.shared);
            game.renderer[0x28 / 8] = address(&game.shared);
            game
        }

        fn stretch(&self) -> Stretch {
            Stretch {
                pass: Pass {
                    kind: 10,
                    picture: [0, 0, 1443, 812],
                },
                at: 0,
                renderer: usize::try_from(address(&self.renderer)).unwrap(),
                list: 0,
                values: usize::try_from(address(&self.values)).unwrap(),
                opens: true,
                view: 0,
                both_eyes: false,
            }
        }
    }

    #[test]
    fn the_depth_of_a_pass_is_two_objects_away() {
        let texture = [0, 0, 0xD000];
        let view = [0, 0, 0, 0, address(&texture)];
        let mut pass = [0; 0x60 / 8];
        pass[0x58 / 8] = address(&view);
        let at = |pass: &[u64]| depth_address(usize::try_from(address(pass)).unwrap());
        assert_eq!(at(&pass), Some(0xD000));
        // a pass with no depth
        assert_eq!(at(&[0; 0x60 / 8]), None);
        // and an address that is no object of Direct3D's is none
        let mut stretch = Game::new().stretch();
        stretch.at = usize::try_from(address(&pass)).unwrap();
        assert_eq!(depth(&stretch), None);
        // where one that is comes back
        let device = engine::software_gpu::device().unwrap();
        let object = device.as_ptr();
        let texture = [0, 0, object.expose_provenance() as u64];
        let view = [0, 0, 0, 0, address(&texture)];
        let mut pass = [0; 0x60 / 8];
        pass[0x58 / 8] = address(&view);
        stretch.at = usize::try_from(address(&pass)).unwrap();
        assert_eq!(depth(&stretch), Some(object));
    }

    #[test]
    fn the_values_of_the_pass_are_the_ones_the_game_sets() {
        let game = Game::new();
        let values = values(&game.stretch()).unwrap();
        assert_eq!((values.frame, values.pass), (0xF000, 0xF800));
        assert_eq!(values.things, 0x10_0000 + 606_212 * 32);
        assert_eq!(values.heap.addr(), 0x7000);
        let (start, step) = (0x10_0000, 32);
        assert_eq!(values.tables, Tables { start, step });
    }

    type Change = fn(&mut Game);

    #[test]
    fn a_pass_with_something_missing_has_no_values() {
        let cases: [(&str, Change); 8] = [
            ("no frame", |game| game.values[0] = 0),
            ("no pass", |game| game.values[1] = 0),
            ("no entry for the things", |game| {
                put(&mut game.things, 0x40, -1);
            }),
            ("no buffer of things", |game| game.shared[0xD3B0 / 8] = 0),
            ("things of another heap", |game| game.things[0x20 / 8] = 8),
            ("no heap", |game| game.shared[(0x2D8 + 0x20) / 8] = 0),
            ("a heap that is nowhere", |game| {
                game.shared[(0x2D8 + 0x18) / 8] = 0;
            }),
            ("nothing shared", |game| game.renderer[0x28 / 8] = 0),
        ];
        for (name, change) in cases {
            let mut game = Game::new();
            change(&mut game);
            assert!(values(&game.stretch()).is_none(), "{name}");
        }
    }
}
