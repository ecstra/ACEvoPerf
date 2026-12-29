//! The lowest and highest point of a ground tile, from the heights the
//! game draws it with. A square's file holds them as levels of a texture,
//! the finest first, each cut into blocks of 128 by 128 texels that lie row
//! by row. The height is the low 16 bits of a texel, in 1/64 m. The ground's
//! shader takes the height of each corner of a tile's cells from exactly one
//! texel, so the range of those texels is the range of what is drawn.

use crate::shared::tiles::{CELLS, Tile};

/// The size of a block in bytes.
pub const BLOCK_BYTES: usize = 0x1_0000;

/// The blocks a whole file holds.
pub const FILE_BLOCKS: u64 = 1566;

/// The texels along a block's side.
pub(crate) const BLOCK_TEXELS: u32 = 128;

/// A texel's bytes, and those of one row of a block.
const TEXEL_BYTES: usize = 4;
const ROW_BYTES: usize = 512;

/// The first block of each level a tile can have, and the blocks along the
/// level's side.
pub(crate) const LEVELS: [(u32, u32); 7] = [
    (0, 34),
    (1156, 17),
    (1445, 9),
    (1526, 5),
    (1551, 3),
    (1560, 2),
    (1564, 1),
];

/// The ground between its lowest and highest point, in metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Range {
    pub low: f32,
    pub high: f32,
}

/// The range of the ground in `tile`. `read` fills a buffer with the block of
/// this number from the tile's file.
pub fn range<E>(
    tile: Tile,
    mut read: impl FnMut(u32, &mut [u8]) -> Result<(), E>,
) -> Result<Option<Range>, E> {
    let Some(&(first_block, across)) = LEVELS.get(usize::from(tile.level())) else {
        return Ok(None);
    };
    let (first_x, first_z) = tile.first_texel();
    let mut block = vec![0; BLOCK_BYTES];
    let mut lowest = u16::MAX;
    let mut highest = u16::MIN;
    for (block_z, rows) in in_blocks(first_z) {
        for (block_x, columns) in in_blocks(first_x) {
            let number = first_block + block_z * across + block_x;
            read(number, &mut block)?;
            for row in block
                .chunks(ROW_BYTES)
                .skip(rows.start)
                .take(rows.end - rows.start)
            {
                for texel in row
                    .chunks(TEXEL_BYTES)
                    .skip(columns.start)
                    .take(columns.end - columns.start)
                {
                    if let [low, high, ..] = *texel {
                        let height = u16::from_le_bytes([low, high]);
                        lowest = lowest.min(height);
                        highest = highest.max(height);
                    }
                }
            }
        }
    }
    Ok(Some(Range {
        low: metres(lowest),
        high: metres(highest),
    }))
}

/// The blocks a tile's corners lie in along one side from texel `first` on,
/// each with the texels of it they take, counted past the block's end where
/// the corners go on in the next.
fn in_blocks(first: u32) -> impl Iterator<Item = (u32, std::ops::Range<usize>)> {
    // 64 cells have 65 corners, which lie in two blocks at most
    let last = first + CELLS;
    let nearest = first / BLOCK_TEXELS;
    [nearest, nearest + 1].into_iter().filter_map(move |block| {
        let start = block * BLOCK_TEXELS;
        let from = first.saturating_sub(start);
        (start <= last).then(|| (block, from as usize..(last - start + 1) as usize))
    })
}

fn metres(height: u16) -> f32 {
    f32::from(height) / 64.0
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::convert::Infallible;

    use super::*;

    /// A file whose heights are all 500 m but for the texels given, by their
    /// level and place in it. The upper bits hold what the ground is made of.
    struct Map(HashMap<u32, Vec<u8>>);

    impl Map {
        fn with(texels: &[(usize, (u32, u32), u16)]) -> Map {
            let mut map = Map(HashMap::new());
            for &(level, (x, z), height) in texels {
                let (first, across) = LEVELS[level];
                let number = first + z / 128 * across + x / 128;
                let block = map.0.entry(number).or_insert_with(flat);
                let at = (z % 128 * 128 + x % 128) as usize * 4;
                block[at..at + 2].copy_from_slice(&height.to_le_bytes());
            }
            map
        }

        fn range(&self, tile: Tile) -> (f32, f32) {
            let read = |number, into: &mut [u8]| {
                into.copy_from_slice(self.0.get(&number).unwrap_or(&flat()));
                Ok::<_, Infallible>(())
            };
            let range = range(tile, read).unwrap().unwrap();
            (range.low, range.high)
        }
    }

    fn flat() -> Vec<u8> {
        let texel = (0xAB17_0000 | (500 * 64_u32)).to_le_bytes();
        texel.repeat(128 * 128)
    }

    #[test]
    fn the_levels_lie_one_behind_the_other_in_a_file() {
        let mut next = 0;
        for (level, (first, across)) in LEVELS.into_iter().enumerate() {
            assert_eq!(first, next);
            assert_eq!(across, (4352_u32 >> level).div_ceil(128));
            next += across * across;
        }
        // one more level follows that no tile is drawn with, a single block
        assert_eq!(u64::from(next) + 1, FILE_BLOCKS);
    }

    #[test]
    fn every_corner_of_a_tile_counts_and_no_texel_beside_it() {
        for (x, z, level) in [
            (0.0, 0.0, 0),
            (3264.0, 4864.0, 0),
            (3296.0, 4896.0, 0),
            (2016.0, 2016.0, 0),
            (3264.0, 4864.0, 1),
            (3072.0, 5120.0, 4),
            (3072.0, 5120.0, 5),
            (-4096.0, 6144.0, 6),
        ] {
            let tile = Tile::at(x, z, level).unwrap();
            let (left, top) = tile.first_texel();
            let level = usize::from(level);
            for inside in [
                (left, top),
                (left + 64, top),
                (left, top + 64),
                (left + 64, top + 64),
                (left + 31, top + 33),
            ] {
                let map = Map::with(&[(level, inside, 100 * 64)]);
                assert_eq!(map.range(tile), (100.0, 500.0), "{inside:?} of {tile:?}");
                let map = Map::with(&[(level, inside, 900 * 64 + 16)]);
                assert_eq!(map.range(tile), (500.0, 900.25), "{inside:?} of {tile:?}");
            }
            for beside in [
                (left - 1, top),
                (left, top - 1),
                (left + 65, top + 64),
                (left + 64, top + 65),
            ] {
                let map = Map::with(&[(level, beside, 0)]);
                assert_eq!(map.range(tile), (500.0, 500.0), "{beside:?} of {tile:?}");
            }
        }
    }

    #[test]
    fn a_tile_reads_only_the_blocks_it_lies_in() {
        let blocks = |x, z, level| {
            let mut read = Vec::new();
            let tile = Tile::at(x, z, level).unwrap();
            range(tile, |number, _: &mut [u8]| {
                read.push(number);
                Ok::<_, Infallible>(())
            })
            .unwrap();
            read
        };
        assert_eq!(blocks(0.0, 0.0, 0), [35]);
        assert_eq!(blocks(32.0, 0.0, 0), [35, 36]);
        assert_eq!(blocks(0.0, 32.0, 0), [35, 69]);
        assert_eq!(blocks(32.0, 32.0, 0), [35, 36, 69, 70]);
        assert_eq!(blocks(0.0, 0.0, 1), [1156, 1157, 1173, 1174]);
        assert_eq!(blocks(0.0, 0.0, 6), [1564]);
    }

    #[test]
    fn a_block_that_cannot_be_read_ends_the_measuring() {
        let tile = Tile::at(32.0, 32.0, 0).unwrap();
        let read = |number, _: &mut [u8]| if number == 69 { Err("gone") } else { Ok(()) };
        assert_eq!(range(tile, read), Err("gone"));
    }
}
