//! The heights files in the game's package, one for each square of the map
//! that has ground.

use std::collections::HashMap;
use std::path::Path;

use acevo_core::package::{Catalogue, Entry, PackageError, fnv1a64};

use crate::shared::blocks::Block;
use crate::shared::heights::{self, BLOCK_BYTES, FILE_BLOCKS, Range};
use crate::shared::tiles::{Square, Tile};

/// The game's package, beside its exe.
const PACKAGE: &str = "content.kspkg";

/// The folder of the only world with this ground.
const FOLDER: &str = "content\\tracks\\eifel\\generated\\terrain";

/// The header beside each heights file, which gives the texture's size,
/// format, levels and blocks.
#[derive(Clone, Copy, Debug)]
pub struct Header {
    pub size: u64,
    /// FNV-1a 64 of its bytes.
    pub digest: u64,
}

/// The header of all 230 files on 0.10.2, the same to the byte. A file with
/// any other is not read, since its heights would come out wrong.
const HEADER: Header = Header {
    size: 3209,
    digest: 0x3C9F_79E6_1EC3_51B4,
};

/// Why the ground is not measured any further.
#[derive(Debug, thiserror::Error)]
pub enum GroundError {
    #[error(transparent)]
    Package(#[from] PackageError),
    #[error("the heights in splatmap_{x}_{z} are not laid out as the mod knows")]
    Layout { x: i32, z: i32 },
    #[error("the game's package has no heights for the square splatmap_{x}_{z}")]
    NoHeights { x: i32, z: i32 },
}

/// Where a block starts in its file.
fn start_of(block: u32) -> u64 {
    u64::from(block) * BLOCK_BYTES as u64
}

/// Where files are looked up and read.
pub trait Files {
    fn find(&self, path: &str) -> Result<Option<Entry>, PackageError>;

    /// Fills `into` from the file `at` bytes in.
    fn read(&self, entry: &Entry, at: u64, into: &mut [u8]) -> Result<(), PackageError>;
}

/// The heights of the world's ground, read from its files as they are
/// asked for.
pub struct Ground<F> {
    files: F,
    /// The header a heights file must have.
    header: Header,
    /// The heights file of each square met so far, none where it has no
    /// ground.
    squares: HashMap<Square, Option<Entry>>,
}

// #[gamma::skip(reason = "only the game's own package can be opened, which the tests run by hand read")]
impl Files for Catalogue {
    fn find(&self, path: &str) -> Result<Option<Entry>, PackageError> {
        Catalogue::find(self, path)
    }

    fn read(&self, entry: &Entry, at: u64, into: &mut [u8]) -> Result<(), PackageError> {
        Catalogue::read(self, entry, at, into)
    }
}

impl Ground<Catalogue> {
    /// The ground in the package of the game in this folder. Each thread that
    /// reads it opens one of its own, since Windows does one read after the
    /// other for all who share an open file.
    pub fn open(game_folder: &Path) -> Result<Ground<Catalogue>, PackageError> {
        let files = Catalogue::open(&game_folder.join(PACKAGE))?;
        Ok(Ground::new(files, HEADER))
    }
}

impl<F: Files> Ground<F> {
    pub fn new(files: F, header: Header) -> Ground<F> {
        Ground {
            files,
            header,
            squares: HashMap::new(),
        }
    }

    /// The range of the ground in `tile`, none where its square has no
    /// heights file.
    pub fn measure(&mut self, tile: Tile) -> Result<Option<Range>, GroundError> {
        let square = tile.square();
        self.look_up(square)?;
        let Some(Some(entry)) = self.squares.get(&square) else {
            return Ok(None);
        };
        let read = |block: u32, into: &mut [u8]| self.files.read(entry, start_of(block), into);
        Ok(heights::range(tile, read)?)
    }

    /// The bytes of one block of the square's heights.
    pub fn block(&mut self, square: Square, block: Block) -> Result<Vec<u8>, GroundError> {
        self.look_up(square)?;
        let Some(Some(entry)) = self.squares.get(&square) else {
            let Square { x, z } = square;
            return Err(GroundError::NoHeights { x, z });
        };
        let mut bytes = vec![0; BLOCK_BYTES];
        self.files
            .read(entry, start_of(block.number()), &mut bytes)?;
        Ok(bytes)
    }

    /// Looks up the square's heights file where it was not yet.
    fn look_up(&mut self, square: Square) -> Result<(), GroundError> {
        if !self.squares.contains_key(&square) {
            let entry = self.heights_of(square)?;
            self.squares.insert(square, entry);
        }
        Ok(())
    }

    /// The square's heights file, checked against the layout the mod knows.
    fn heights_of(&self, square: Square) -> Result<Option<Entry>, GroundError> {
        let Square { x, z } = square;
        let path = format!("{FOLDER}\\splatmap_{x}_{z}");
        let Some(entry) = self.files.find(&format!("{path}.texturemips"))? else {
            return Ok(None);
        };
        let known = entry.size == FILE_BLOCKS * BLOCK_BYTES as u64
            && self.has_the_header(&format!("{path}.texture"))?;
        if known {
            Ok(Some(entry))
        } else {
            Err(GroundError::Layout { x, z })
        }
    }

    /// Whether the file at `path` is the header the mod knows.
    fn has_the_header(&self, path: &str) -> Result<bool, PackageError> {
        let found = self.files.find(path)?;
        let Some(header) = found.filter(|found| found.size == self.header.size) else {
            return Ok(false);
        };
        let mut bytes = vec![0; usize::try_from(header.size).unwrap_or_default()];
        self.files.read(&header, 0, &mut bytes)?;
        Ok(fnv1a64(bytes) == self.header.digest)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::path::PathBuf;

    use acevo_core::package::Catalogue;

    use super::*;

    /// A package of one square's files, whose every block holds one height,
    /// its own number in metres.
    struct Fake {
        heights_bytes: u64,
        header: Option<Vec<u8>>,
        looked_up: RefCell<Vec<String>>,
    }

    impl Fake {
        fn with_header(header: Option<Vec<u8>>) -> Fake {
            Fake {
                heights_bytes: 1566 * 65536,
                header,
                looked_up: RefCell::new(Vec::new()),
            }
        }
    }

    impl Files for &Fake {
        fn find(&self, path: &str) -> Result<Option<Entry>, PackageError> {
            self.looked_up.borrow_mut().push(path.to_owned());
            let size = match path {
                "content\\tracks\\eifel\\generated\\terrain\\splatmap_-2_3.texturemips" => {
                    Some(self.heights_bytes)
                }
                "content\\tracks\\eifel\\generated\\terrain\\splatmap_-2_3.texture" => {
                    self.header.as_ref().map(|header| header.len() as u64)
                }
                _ => None,
            };
            Ok(size.map(|size| Entry {
                path: path.to_owned(),
                flags: 0,
                hash: 0,
                size,
                offset: 0,
            }))
        }

        fn read(&self, entry: &Entry, at: u64, into: &mut [u8]) -> Result<(), PackageError> {
            if entry.path.ends_with(".texture") {
                into.copy_from_slice(self.header.as_ref().unwrap());
                return Ok(());
            }
            assert_eq!(at % 65536, 0);
            let height = u16::try_from(at / 65536 % 1000).unwrap() * 64;
            for texel in into.chunks_mut(4) {
                texel[..2].copy_from_slice(&height.to_le_bytes());
            }
            Ok(())
        }
    }

    /// A header of the test's own, with its digest worked out by hand from
    /// FNV-1a's definition.
    const TEST_HEADER: [u8; 1] = *b"a";
    const KNOWN: Header = Header {
        size: 1,
        digest: 0xAF63_DC4C_8601_EC8C,
    };

    /// The one tile of the square that has a file.
    fn tile() -> Tile {
        Tile::at(-4096.0, 6144.0, 6).unwrap()
    }

    #[test]
    fn a_square_s_files_are_looked_up_once() {
        let fake = Fake::with_header(Some(TEST_HEADER.to_vec()));
        let mut ground = Ground::new(&fake, KNOWN);
        for _ in 0..3 {
            ground.measure(tile()).unwrap();
        }
        assert_eq!(fake.looked_up.borrow().len(), 2);
    }

    #[test]
    fn a_square_without_a_heights_file_has_no_range_and_is_asked_once() {
        let fake = Fake::with_header(Some(TEST_HEADER.to_vec()));
        let mut ground = Ground::new(&fake, KNOWN);
        for _ in 0..3 {
            let sea = Tile::at(8192.0, 6144.0, 6).unwrap();
            assert_eq!(ground.measure(sea).unwrap(), None);
        }
        assert_eq!(
            *fake.looked_up.borrow(),
            ["content\\tracks\\eifel\\generated\\terrain\\splatmap_4_3.texturemips"]
        );
    }

    #[test]
    fn a_heights_file_laid_out_otherwise_is_refused() {
        let other = |header: Option<&[u8]>| Fake::with_header(header.map(<[u8]>::to_vec));
        let short = Fake {
            heights_bytes: 1566 * 65536 - 1,
            ..other(Some(&TEST_HEADER))
        };
        for fake in [other(None), other(Some(b"b")), other(Some(b"aa")), short] {
            let error = Ground::new(&fake, KNOWN).measure(tile()).unwrap_err();
            assert_eq!(
                error.to_string(),
                "the heights in splatmap_-2_3 are not laid out as the mod knows"
            );
        }
    }

    #[test]
    fn a_tile_is_measured_in_its_own_square_s_file() {
        let fake = Fake::with_header(Some(TEST_HEADER.to_vec()));
        let mut ground = Ground::new(&fake, KNOWN);
        let tile = tile();
        let range = ground.measure(tile).unwrap();
        assert_eq!(
            range,
            Some(Range {
                low: 564.0,
                high: 564.0
            })
        );
    }

    #[test]
    fn a_block_comes_whole_from_its_own_place_in_the_file() {
        let fake = Fake::with_header(Some(TEST_HEADER.to_vec()));
        let mut ground = Ground::new(&fake, KNOWN);
        let square = Square { x: -2, z: 3 };
        // the third row of the second level, which starts at block 1156 and is 17 wide
        for (block, metres) in [((1, 3, 2), 193), ((0, 1, 0), 1), ((0, 33, 33), 155)] {
            let (level, x, z) = block;
            let bytes = ground.block(square, Block { level, x, z }).unwrap();
            assert_eq!(bytes.len(), 65536);
            let height = u16::from_le_bytes([bytes[0], bytes[1]]);
            assert_eq!(height, metres * 64, "{block:?}");
            assert_eq!(bytes[65532..65534], bytes[..2]);
        }
        assert_eq!(fake.looked_up.borrow().len(), 2);
    }

    #[test]
    fn a_block_of_a_square_without_heights_is_an_error_that_names_it() {
        let fake = Fake::with_header(Some(TEST_HEADER.to_vec()));
        let mut ground = Ground::new(&fake, KNOWN);
        let block = Block {
            level: 0,
            x: 0,
            z: 0,
        };
        let error = ground.block(Square { x: 4, z: -3 }, block).unwrap_err();
        assert_eq!(
            error.to_string(),
            "the game's package has no heights for the square splatmap_4_-3"
        );
    }

    #[test]
    #[ignore = "reads the game's package through ACEVO_GAME_DIR, run by hand with --ignored"]
    fn the_real_ground_meets_at_its_seams() {
        let folder =
            std::env::var_os("ACEVO_GAME_DIR").expect("ACEVO_GAME_DIR names the game folder");
        let files = Catalogue::open(&PathBuf::from(folder).join("content.kspkg")).unwrap();
        let mut ground = Ground::new(files, HEADER);
        assert!(
            ground
                .measure(Tile::at(3264.0, 4864.0, 0).unwrap())
                .unwrap()
                .is_some()
        );
        // tiles side by side share a row of corners, so their ranges touch, across the squares' edges too
        let (mut squares, mut blank) = (0, 0);
        for x in -20..20_i16 {
            for z in -20..20_i16 {
                let at = |east: f32| {
                    Tile::at(f32::from(x) * 2048.0 + east, f32::from(z) * 2048.0, 0).unwrap()
                };
                let (inner, outer) = (at(2016.0), at(2048.0));
                let (Some(inner), Some(outer)) = (
                    ground.measure(inner).unwrap(),
                    ground.measure(outer).unwrap(),
                ) else {
                    continue;
                };
                // the map's edge has blank squares, all zeros
                if inner.low == 0.0 || outer.low == 0.0 {
                    blank += 1;
                    continue;
                }
                squares += 1;
                assert!(
                    inner.low <= outer.high && outer.low <= inner.high,
                    "{x} {z}: {inner:?} and {outer:?}"
                );
                assert!(inner.low > 0.0 && inner.high < 1000.0, "{x} {z}: {inner:?}");
            }
        }
        assert!(squares > 100, "only {squares} squares lie side by side");
        assert!(blank < 20, "{blank} squares are blank");
    }

    /// Holds the ranges against ones measured elsewhere, a CSV with a line
    /// `x,z,level,low,high` for each tile, such as the replay of a captured
    /// frame writes from the heights on the graphics card.
    #[test]
    #[ignore = "reads the game's package through ACEVO_GAME_DIR and the ranges ACEVO_TILE_RANGES names, run by hand with --ignored"]
    fn the_real_ground_has_the_ranges_the_graphics_card_saw() {
        let named =
            |name| PathBuf::from(std::env::var_os(name).unwrap_or_else(|| panic!("{name} is set")));
        let files = Catalogue::open(&named("ACEVO_GAME_DIR").join("content.kspkg")).unwrap();
        let ranges = std::fs::read_to_string(named("ACEVO_TILE_RANGES")).unwrap();
        let mut ground = Ground::new(files, HEADER);
        let mut tiles = 0;
        for line in ranges.lines().skip(1) {
            let fields: Vec<&str> = line.split(',').collect();
            let [x, z, level, low, high] = fields[..] else {
                panic!("{line} is no tile");
            };
            let [x, z, low, high] = [x, z, low, high].map(|metres| metres.parse().unwrap());
            let tile = Tile::at(x, z, level.parse().unwrap()).unwrap();
            assert_eq!(
                ground.measure(tile).unwrap(),
                Some(Range { low, high }),
                "{line}"
            );
            tiles += 1;
        }
        assert!(
            tiles > 100,
            "only {tiles} tiles were held against each other"
        );
    }
}
