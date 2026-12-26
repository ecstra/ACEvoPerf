//! What the game is about to hand the card for a pass, read where the pass's
//! recording reads it.

use std::ffi::c_void;
use std::ptr;

use acevo_sys::d3d12::{D3d12ResourceDesc, DXGI_FORMAT_D32_FLOAT, DXGI_FORMAT_R32_TYPELESS};
use acevo_sys::game::layout;

use super::card::Values;
use super::plan::Rest;
use crate::gpu_timer::com;
use crate::pass_draws::Stretch;
use crate::process::{read_counts, read_pointer, read_words};

/// The size of the picture the pass draws into, where it draws into all of it.
pub(super) fn picture(stretch: &Stretch) -> Option<[u32; 2]> {
    let [left, top, right, bottom] = stretch.pass.picture;
    if left != 0 || top != 0 {
        return None;
    }
    Some([u32::try_from(right).ok()?, u32::try_from(bottom).ok()?])
}

/// The texture of Direct3D's whose depth the pass draws into, a live
/// `ID3D12Resource`.
pub(super) fn depth(stretch: &Stretch) -> Option<*mut c_void> {
    let direct = depth_address(stretch.at)?;
    let direct = ptr::with_exposed_provenance_mut(direct);
    com::plausible(direct).then_some(direct)
}

fn depth_address(pass: usize) -> Option<usize> {
    let view = pointer(pass, layout::PASS_DEPTH)?;
    let texture = pointer(view, layout::VIEW_TEXTURE)?;
    pointer(texture, layout::TEXTURE_DIRECT)
}

/// Why the check rests for a pass with a depth like this and a picture of
/// this size, if it does.
pub(super) fn rests_for(depth: &D3d12ResourceDesc, picture: [u32; 2]) -> Option<Rest> {
    let [wide, high] = picture;
    let same_size = depth.width == u64::from(wide) && depth.height == high;
    let known = [DXGI_FORMAT_D32_FLOAT, DXGI_FORMAT_R32_TYPELESS].contains(&depth.format);
    if depth.sample_desc.count > 1 {
        Some(Rest::Samples)
    } else if !same_size || !known {
        Some(Rest::OtherPicture)
    } else {
        None
    }
}

/// The card's addresses of the pass's values and tables, or none where one of
/// them is not there.
pub(super) fn values(stretch: &Stretch) -> Option<Values> {
    let [frame, pass] = [layout::VALUES_FRAME, layout::VALUES_PASS]
        .map(|at| word(stretch.values, at).filter(|&address| address != 0));
    let shared = pointer(stretch.renderer, layout::RENDERER_SHARED)?;
    let things = pointer(shared, layout::SHARED_THINGS)?;
    // the buffer names the heap its entry lies in, which is the textures' too
    if pointer(things, layout::THINGS_SHARED)? != shared {
        return None;
    }
    let heap = shared.checked_add(layout::SHARED_HEAP)?;
    Some(Values {
        frame: frame?,
        pass: pass?,
        things: table(heap, things, layout::THINGS_ENTRY)?,
        textures: table(heap, shared, layout::SHARED_TEXTURES)?,
        heap: ptr::with_exposed_provenance_mut(pointer(heap, layout::HEAP_DIRECT)?),
    })
}

/// The card's address of the entry whose number stands `at` bytes into
/// `owner`, none for a number of -1.
fn table(heap: usize, owner: usize, at: usize) -> Option<u64> {
    let [number] = read_counts(owner.checked_add(at)?)?;
    let number = i32::try_from(number).ok()?;
    let start = word(heap, layout::HEAP_START).filter(|&start| start != 0)?;
    let step = word(heap, layout::HEAP_STEP)?;
    u64::try_from(number)
        .ok()?
        .checked_mul(step)?
        .checked_add(start)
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
    use crate::pass_draws::Pass;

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
            put(&mut game.shared, 0xA9C8, 606_208);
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
        let device = crate::software_gpu::device().unwrap();
        let object = device.as_ptr();
        let texture = [0, 0, object.expose_provenance() as u64];
        let view = [0, 0, 0, 0, address(&texture)];
        let mut pass = [0; 0x60 / 8];
        pass[0x58 / 8] = address(&view);
        stretch.at = usize::try_from(address(&pass)).unwrap();
        assert_eq!(depth(&stretch), Some(object));
    }

    #[test]
    fn the_check_rests_for_a_depth_it_cannot_copy() {
        let own = D3d12ResourceDesc {
            width: 1443,
            height: 812,
            format: 39,
            sample_desc: acevo_sys::d3d12::DxgiSampleDesc {
                count: 1,
                quality: 0,
            },
            ..D3d12ResourceDesc::default()
        };
        let with = |change: fn(&mut D3d12ResourceDesc)| {
            let mut desc = own;
            change(&mut desc);
            rests_for(&desc, [1443, 812])
        };
        let other = Some(Rest::OtherPicture);
        assert_eq!(with(|_| {}), None);
        assert_eq!(with(|desc| desc.format = 40), None);
        assert_eq!(with(|desc| desc.format = 41), other);
        assert_eq!(with(|desc| desc.width = 1444), other);
        assert_eq!(with(|desc| desc.height = 811), other);
        let samples = |desc: &mut D3d12ResourceDesc| desc.sample_desc.count = 2;
        assert_eq!(with(samples), Some(Rest::Samples));
    }

    #[test]
    fn the_values_of_the_pass_are_the_ones_the_game_sets() {
        let game = Game::new();
        let values = values(&game.stretch()).unwrap();
        assert_eq!((values.frame, values.pass), (0xF000, 0xF800));
        assert_eq!(values.textures, 0x10_0000 + 606_208 * 32);
        assert_eq!(values.things, 0x10_0000 + 606_212 * 32);
        assert_eq!(values.heap.addr(), 0x7000);
    }

    type Change = fn(&mut Game);

    #[test]
    fn a_pass_with_something_missing_has_no_values() {
        let cases: [(&str, Change); 9] = [
            ("no frame", |game| game.values[0] = 0),
            ("no pass", |game| game.values[1] = 0),
            ("no entry for the things", |game| {
                put(&mut game.things, 0x40, -1);
            }),
            ("no entry for the textures", |game| {
                put(&mut game.shared, 0xA9C8, -1);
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

    #[test]
    fn a_pass_into_a_part_of_its_picture_has_none() {
        let game = Game::new();
        let with = |own| {
            let mut stretch = game.stretch();
            stretch.pass.picture = own;
            picture(&stretch)
        };
        assert_eq!(with([0, 0, 1443, 812]), Some([1443, 812]));
        assert_eq!(with([1, 0, 1443, 812]), None);
        assert_eq!(with([0, 1, 1443, 812]), None);
        assert_eq!(with([0, 0, -1, 812]), None);
    }
}
