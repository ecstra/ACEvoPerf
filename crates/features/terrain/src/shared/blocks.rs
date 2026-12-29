//! Which blocks of a square's heights the ground around the car reads. The
//! game loads a level of a square whole, 72 MB at the finest, and the mod
//! brings in only the blocks that are read.

use crate::shared::heights::{BLOCK_TEXELS, LEVELS};
use crate::shared::tiles::{CELLS, Tile};

/// How many levels the mod brings in by block, from the finest on. The rest
/// are small and the game loads them whole.
pub const LEVELS_IN_BLOCKS: u8 = 2;

/// The texels the ground's shaders read before a tile's first corner and
/// past its last.
const BEFORE: u32 = 1;
const PAST: u32 = 2;

/// One block of a square's heights, by its level and its place in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Block {
    pub level: u8,
    pub x: u32,
    pub z: u32,
}

impl Block {
    /// The block's number in the square's file.
    pub fn number(self) -> u32 {
        LEVELS
            .get(usize::from(self.level))
            .map_or(0, |&(first, across)| first + self.z * across + self.x)
    }
}

/// The blocks read by the four tiles that `coarser` lies over, none where
/// the game loads their level itself.
pub fn under(coarser: Tile) -> impl Iterator<Item = Block> {
    coarser
        .finer()
        .filter(|first| first.level() < LEVELS_IN_BLOCKS)
        .into_iter()
        .flat_map(|first| {
            let level = first.level();
            let (x, z) = first.first_texel();
            along(z).flat_map(move |z| along(x).map(move |x| Block { level, x, z }))
        })
}

/// The blocks two tiles side by side read along one side, from their first
/// texel on.
fn along(first: u32) -> impl Iterator<Item = u32> {
    // two tiles end at the corner that begins a third
    let last = first + 2 * CELLS;
    let blocks = first.saturating_sub(BEFORE) / BLOCK_TEXELS..=(last + PAST) / BLOCK_TEXELS;
    // 132 texels lie in three blocks at most
    blocks.take(3)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    fn numbers(level: u8, x: i32, z: i32) -> Vec<u32> {
        under(Tile::new(level, x, z).unwrap())
            .map(Block::number)
            .collect()
    }

    #[test]
    fn four_tiles_read_the_blocks_under_them_and_at_their_edges() {
        // the finest level is 34 blocks wide, the next one 17 from block 1156 on
        assert_eq!(numbers(1, 0, 0), [0, 1, 2, 34, 35, 36, 68, 69, 70]);
        assert_eq!(
            numbers(1, 31, 31),
            [1085, 1086, 1087, 1119, 1120, 1121, 1153, 1154, 1155]
        );
        assert_eq!(numbers(2, 0, 0), [1156, 1157, 1173, 1174]);
        assert_eq!(numbers(2, 15, 15), [1426, 1427, 1443, 1444]);
        // the same places in the square before
        assert_eq!(numbers(1, -32, -32), numbers(1, 0, 0));
        assert_eq!(numbers(2, -1, 31), numbers(2, 15, 15));
    }

    #[test]
    fn the_levels_the_game_loads_have_no_blocks() {
        for level in [0, 3, 4, 5, 6] {
            assert_eq!(numbers(level, 0, 0), [], "{level}");
        }
    }

    #[test]
    fn four_tiles_read_exactly_these_blocks() {
        for (level, across) in [(0_u8, 64), (1, 32)] {
            for x in (0..across).step_by(2) {
                for z in [0, 2, across / 2, across - 2] {
                    let mut read = HashSet::new();
                    for (x, z) in [(x, z), (x + 1, z), (x, z + 1), (x + 1, z + 1)] {
                        let tile = Tile::new(level, x, z).unwrap();
                        let (texel_x, texel_z) = tile.first_texel();
                        // one texel before the first corner and two past the last of 65
                        for z in texel_z - 1..=texel_z + 66 {
                            for x in texel_x - 1..=texel_x + 66 {
                                read.insert((x / 128, z / 128));
                            }
                        }
                    }
                    let four = Tile::new(level + 1, x / 2, z / 2).unwrap();
                    let blocks: Vec<Block> = under(four).collect();
                    assert_eq!(blocks.len(), read.len(), "{level} {x} {z}");
                    for block in blocks {
                        assert_eq!(block.level, level);
                        assert!(read.contains(&(block.x, block.z)), "{level} {x} {z}");
                    }
                }
            }
        }
    }
}
