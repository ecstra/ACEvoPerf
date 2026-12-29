//! What a load of the ground asks for, read from the game's texture and its
//! tile pool.

use engine::process::{read_counts, read_pointer, read_words};
use game::layout;

use super::frame_of;
use super::places::{LEVEL_TILES_SO_FAR, TEXTURE_STREAMING};

/// A texture of the ground that wants a finer level.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GroundLoad {
    /// The texture, which tells one square's loads from another's.
    pub texture: usize,
    /// Whether nothing of it is loaded yet.
    pub first: bool,
    /// The tiles of 64 KB the levels up to the wanted one take beyond those
    /// already loaded.
    pub needs: u32,
    /// The tiles neither in use nor promised to a load under way.
    pub free: u32,
    pub frame: u32,
}

impl GroundLoad {
    /// Reads what the load of `texture` up to `level` asks for, or nothing
    /// where the memory does not read as the mod knows it.
    pub(super) fn read(texture: usize, level: i32) -> Option<GroundLoad> {
        let streaming = read_pointer(texture.checked_add(TEXTURE_STREAMING)?)?;
        let loaded = usize::try_from(loaded_level(texture)?).ok();
        let wanted = usize::try_from(level).ok()?;
        let has = match loaded {
            Some(loaded) => tiles_up_to(texture, loaded)?,
            None => 0,
        };
        Some(GroundLoad {
            texture,
            first: loaded.is_none(),
            needs: tiles_up_to(texture, wanted)?.saturating_sub(has),
            free: free_tiles(streaming)?,
            frame: frame_of(streaming)?,
        })
    }
}

/// The level to load of `texture` where `wanted` is asked for and `most` is
/// the finest allowed, none where it has all of that. The levels count from
/// the coarsest on.
pub(super) fn level_to_load(texture: usize, wanted: i32, most: Option<i32>) -> Option<i32> {
    let Some(most) = most.filter(|&most| wanted > most) else {
        return Some(wanted);
    };
    (loaded_level(texture).is_none_or(|loaded| loaded < most)).then_some(most)
}

/// The finest level the game has loaded of a texture, -1 before the first.
fn loaded_level(texture: usize) -> Option<i32> {
    let [loaded] = read_counts(texture.checked_add(layout::TEXTURE_LEVEL)?)?;
    Some(loaded.cast_signed())
}

/// The tiles a texture's levels take together up to this one, which the game
/// holds to its finest.
fn tiles_up_to(texture: usize, level: usize) -> Option<u32> {
    let [start, end] = read_words(texture.checked_add(layout::TEXTURE_LEVELS)?)?
        .map(|address| usize::try_from(address).ok());
    let (start, end) = start.zip(end)?;
    let finest = end
        .checked_sub(start)?
        .checked_div(layout::LEVEL_BYTES)?
        .checked_sub(1)?;
    let at = level
        .min(finest)
        .checked_mul(layout::LEVEL_BYTES)?
        .checked_add(start)?
        .checked_add(LEVEL_TILES_SO_FAR)?;
    let [tiles] = read_counts(at)?;
    Some(tiles)
}

/// The pool's tiles less the ones in use and the ones loads under way still
/// wait for.
fn free_tiles(streaming: usize) -> Option<u32> {
    let pool = read_pointer(streaming.checked_add(layout::STREAMING_TILE_POOL)?)?;
    let [capacity, used] = read_words(pool.checked_add(layout::TILE_POOL_COUNTS)?)?;
    let [pending] = read_counts(streaming.checked_add(layout::STREAMING_TILES_PENDING)?)?;
    let free = capacity
        .saturating_sub(used)
        .saturating_sub(u64::from(pending));
    u32::try_from(free).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The levels of a square's heights, as the game has them.
    const LEVELS: [u32; 5] = [14, 39, 120, 409, 1565];

    /// A texture, its levels, its streaming object, the pool and the frame
    /// counter, laid out as the game's.
    struct Laid {
        texture: Vec<u8>,
        streaming: Vec<u8>,
        _levels: Vec<u8>,
        _pool: Vec<u8>,
        _frame: Box<u32>,
    }

    fn put(buffer: &mut [u8], at: usize, bytes: &[u8]) {
        buffer[at..at + bytes.len()].copy_from_slice(bytes);
    }

    fn laid(loaded: i32, used: u64, pending: u32) -> Laid {
        let mut levels = vec![0_u8; LEVELS.len() * layout::LEVEL_BYTES];
        for (index, tiles) in LEVELS.iter().enumerate() {
            put(
                &mut levels,
                index * layout::LEVEL_BYTES + LEVEL_TILES_SO_FAR,
                &tiles.to_le_bytes(),
            );
        }
        let mut pool = vec![0_u8; layout::TILE_POOL_COUNTS + 24];
        put(
            &mut pool,
            layout::TILE_POOL_COUNTS,
            &20_192_u64.to_le_bytes(),
        );
        put(&mut pool, layout::TILE_POOL_COUNTS + 8, &used.to_le_bytes());
        let frame = Box::new(17_174_u32);
        let mut streaming = vec![0_u8; layout::FRAME_COUNTER_POINTER + 8];
        put(
            &mut streaming,
            layout::STREAMING_TILE_POOL,
            &pool.as_ptr().addr().to_le_bytes(),
        );
        put(
            &mut streaming,
            layout::STREAMING_TILES_PENDING,
            &pending.to_le_bytes(),
        );
        put(
            &mut streaming,
            layout::FRAME_COUNTER_POINTER,
            &(&raw const *frame).addr().to_le_bytes(),
        );
        let mut texture = vec![0_u8; layout::TEXTURE_LEVEL + 4];
        let start = levels.as_ptr().addr();
        put(
            &mut texture,
            TEXTURE_STREAMING,
            &streaming.as_ptr().addr().to_le_bytes(),
        );
        put(&mut texture, layout::TEXTURE_LEVELS, &start.to_le_bytes());
        put(
            &mut texture,
            layout::TEXTURE_LEVELS + 8,
            &(start + levels.len()).to_le_bytes(),
        );
        put(&mut texture, layout::TEXTURE_LEVEL, &loaded.to_le_bytes());
        Laid {
            texture,
            streaming,
            _levels: levels,
            _pool: pool,
            _frame: frame,
        }
    }

    #[test]
    fn a_square_asks_for_the_levels_it_has_not() {
        for (loaded, wanted, first, needs) in [
            (3, 4, false, 1156),
            (2, 4, false, 1445),
            (0, 1, false, 25),
            (-1, 0, true, 14),
            (-1, 4, true, 1565),
            // the game holds a level past the finest to the finest
            (3, 9, false, 1156),
            (4, 2, false, 0),
        ] {
            let laid = laid(loaded, 19_168, 0);
            let texture = laid.texture.as_ptr().addr();
            assert_eq!(
                GroundLoad::read(texture, wanted),
                Some(GroundLoad {
                    texture,
                    first,
                    needs,
                    free: 1024,
                    frame: 17_174,
                }),
                "from {loaded} to {wanted}"
            );
        }
    }

    #[test]
    fn heights_load_no_finer_than_they_may() {
        // the level loaded, the one wanted, the finest allowed, the one to load
        for (loaded, wanted, most, level) in [
            (0, 4, None, Some(4)),
            (0, 4, Some(2), Some(2)),
            (-1, 4, Some(2), Some(2)),
            (-1, 0, Some(2), Some(0)),
            (1, 2, Some(2), Some(2)),
            // a load the mod has nothing against goes on as the game asked
            (2, 2, Some(2), Some(2)),
            (2, 3, Some(2), None),
            (2, 4, Some(2), None),
            // already finer, from before the mod held them
            (3, 4, Some(2), None),
            (3, 4, None, Some(4)),
        ] {
            let laid = laid(loaded, 0, 0);
            assert_eq!(
                level_to_load(laid.texture.as_ptr().addr(), wanted, most),
                level,
                "{loaded} {wanted} {most:?}"
            );
        }
        // a texture that does not read as one still loads no finer
        assert_eq!(level_to_load(0x1000, 4, Some(2)), Some(2));
    }

    #[test]
    fn tiles_promised_to_other_loads_are_not_free() {
        for (used, pending, free) in [
            (19_168, 1_000, 24),
            (19_168, 1_024, 0),
            (19_168, 5_000, 0),
            (20_192, 0, 0),
            (30_000, 0, 0),
        ] {
            let laid = laid(3, used, pending);
            let load = GroundLoad::read(laid.texture.as_ptr().addr(), 4).unwrap();
            assert_eq!(load.free, free, "{used} used and {pending} pending");
        }
    }

    #[test]
    fn a_texture_that_does_not_read_as_one_gives_nothing() {
        assert_eq!(GroundLoad::read(0x1000, 4), None);
        let good = laid(3, 19_168, 0);
        assert_eq!(GroundLoad::read(good.texture.as_ptr().addr(), -1), None);
        let mut no_levels = laid(3, 19_168, 0);
        let start = no_levels.texture[layout::TEXTURE_LEVELS..][..8].to_vec();
        put(&mut no_levels.texture, layout::TEXTURE_LEVELS + 8, &start);
        assert_eq!(GroundLoad::read(no_levels.texture.as_ptr().addr(), 4), None);
    }

    #[test]
    fn the_frame_is_read_through_the_streaming_object() {
        let laid = laid(3, 0, 0);
        assert_eq!(frame_of(laid.streaming.as_ptr().addr()), Some(17_174));
        assert_eq!(frame_of(0x1000), None);
    }
}
