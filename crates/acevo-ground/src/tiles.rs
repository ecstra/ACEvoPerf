//! Where a ground tile lies on the map and in the files its heights come
//! from. The world is cut into squares of 2,048 m with a file each, and a
//! tile is 32 m wide at the finest detail level and twice as wide at each
//! next one.

/// The cells along one side of a tile, whatever its level.
pub const CELLS: u32 = 64;

/// The coarsest level, whose one tile fills a square.
const COARSEST: u8 = 6;

/// How wide the finest tile is, in metres.
const FINEST_WIDTH: u16 = 32;

/// The texels before a square's own first one, at the finest level.
const BORDER: u32 = 128;

/// A tile by its level and its place among the tiles of that level.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Tile {
    level: u8,
    x: i32,
    z: i32,
}

/// A square of the map, 2,048 m wide, by its place among them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Square {
    pub x: i32,
    pub z: i32,
}

impl Tile {
    /// The tile of `level` whose corner lies at `x` and `z` metres, where
    /// one does.
    pub fn at(x: f32, z: f32, level: u8) -> Option<Tile> {
        if level > COARSEST {
            return None;
        }
        let width = f32::from(FINEST_WIDTH << level);
        Some(Tile {
            level,
            x: whole(x / width)?,
            z: whole(z / width)?,
        })
    }

    pub fn level(self) -> u8 {
        self.level
    }

    /// The square the tile lies in.
    pub fn square(self) -> Square {
        let across = self.across_a_square();
        Square {
            x: self.x.div_euclid(across),
            z: self.z.div_euclid(across),
        }
    }

    /// The tile's first texel in its square's file, at the tile's level.
    pub fn first_texel(self) -> (u32, u32) {
        let across = self.across_a_square();
        let border = BORDER >> self.level;
        let texel = |place: i32| {
            place
                .rem_euclid(across)
                .unsigned_abs()
                .saturating_mul(CELLS)
                .saturating_add(border)
        };
        (texel(self.x), texel(self.z))
    }

    /// How many tiles of this level lie side by side in a square.
    fn across_a_square(self) -> i32 {
        1 << COARSEST.saturating_sub(self.level)
    }
}

/// The number, where it is a whole one a map could hold.
fn whole(value: f32) -> Option<i32> {
    // past this a float no longer tells one whole number from the next
    const LARGEST: f32 = 16_777_216.0;
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a whole number this small is an i32 exactly"
    )]
    (value.fract() == 0.0 && value.abs() < LARGEST).then_some(value as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tile_knows_its_square_and_its_first_texel() {
        // place in metres, level, square, first texel
        let cases = [
            ((0.0, 0.0), 0, (0, 0), (128, 128)),
            ((32.0, 2016.0), 0, (0, 0), (192, 4160)),
            ((2048.0, 4096.0), 0, (1, 2), (128, 128)),
            ((3264.0, 4864.0), 0, (1, 2), (2560, 1664)),
            ((3264.0, 4864.0), 1, (1, 2), (1280, 832)),
            ((-32.0, -2048.0), 0, (-1, -1), (4160, 128)),
            ((-4096.0, -2080.0), 0, (-2, -2), (128, 4160)),
            ((3072.0, 5120.0), 5, (1, 2), (68, 68)),
            ((-4096.0, 6144.0), 6, (-2, 3), (2, 2)),
        ];
        for ((x, z), level, (square_x, square_z), texel) in cases {
            let tile = Tile::at(x, z, level).unwrap();
            assert_eq!(tile.level(), level);
            assert_eq!(
                tile.square(),
                Square {
                    x: square_x,
                    z: square_z
                }
            );
            assert_eq!(tile.first_texel(), texel);
        }
    }

    #[test]
    fn a_place_that_is_no_tile_s_corner_gives_none() {
        for (x, z, level) in [
            (16.0, 0.0, 0),
            (0.0, 16.0, 0),
            (32.0, 0.0, 1),
            (0.0, 0.0, 7),
            (0.0, 0.0, 255),
            (f32::NAN, 0.0, 0),
            (0.0, f32::INFINITY, 0),
            (1e30, 0.0, 0),
            (0.0, -536_870_912.0, 0),
        ] {
            assert_eq!(Tile::at(x, z, level), None, "{x} {z} {level}");
        }
    }
}
