//! The game's `content.kspkg` package. The file data starts at offset 0 and
//! a table of contents fills the last 64 MB of the file, or 32 MB in older
//! builds. The table is a run of 256 byte slots sorted by path hash, with the
//! used slots first and zero slots after them. A slot holds the path (UTF-8,
//! NUL padded, 0xE4 bytes), then the flags and the path length as `u16`, then
//! the path hash, the size and the offset as `u64`, all little endian. Flag
//! bit 0 marks a folder and bit 8 a payload stored XOR ciphered. The hash is
//! FNV-1a 64 over the path as UTF-16LE. The cipher XORs byte `i` of an entry
//! with `KEY[i % 8]`, counting from the start of the entry, and the whole
//! table is ciphered the same way from its first byte. Every payload is
//! ciphered except the big streamed `.texturemips` tile files, which are
//! stored plain so DirectStorage can copy them straight into the GPU's tile
//! pools.
//!
//! [`Catalogue`] reads single entries inside the game, looking each up in the
//! table on disk. The tools read the whole table instead.

use std::cmp::Ordering;
use std::fs::File;
use std::io;
use std::os::windows::fs::FileExt;
use std::path::Path;

/// The table sizes the game has used, newest first.
pub const TOC_SIZES: [u64; 2] = [0x400_0000, 0x200_0000];

/// The key of the XOR cipher.
pub const KEY: [u8; 8] = [0xC1, 0x35, 0x11, 0x7D, 0xA9, 0x21, 0x97, 0x9F];

/// The size of a table slot in bytes.
pub const SLOT: usize = 256;

/// The flag bit of a folder.
pub const FLAG_DIR: u16 = 1;

/// The flag bit of a payload stored XOR ciphered.
pub const FLAG_XOR: u16 = 1 << 8;

/// The bytes a slot gives its path.
const PATH_BYTES: usize = 0xE4;

/// Where a slot keeps each field after its path.
const FLAGS_AT: usize = 0xE4;
const LENGTH_AT: usize = 0xE6;
const HASH_AT: usize = 0xE8;
const SIZE_AT: usize = 0xF0;
const OFFSET_AT: usize = 0xF8;

const FNV_OFFSET_BASIS: u64 = 0xCBF2_9CE4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01B3;

/// Why the package or an entry of it could not be read.
#[derive(Debug, thiserror::Error)]
pub enum PackageError {
    #[error("the game's package could not be opened, {0}")]
    Open(#[source] io::Error),
    #[error("the game's package could not be read, {0}")]
    Read(#[source] io::Error),
    #[error("the game's package has no table of contents the mod knows")]
    NoTable,
    #[error("{0} is shorter than what was asked of it")]
    PastEnd(String),
}

/// FNV-1a 64 over `bytes`.
pub fn fnv1a64(bytes: impl IntoIterator<Item = u8>) -> u64 {
    bytes.into_iter().fold(FNV_OFFSET_BASIS, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(FNV_PRIME)
    })
}

/// The hash of `path` the table keeps, over its UTF-16LE bytes.
pub fn fnv1a64_utf16(path: &str) -> u64 {
    fnv1a64(path.encode_utf16().flat_map(u16::to_le_bytes))
}

/// XORs `data` with the key, where `data` starts `offset_in_entry` bytes
/// into its entry, so byte `i` takes `KEY[(offset_in_entry + i) % 8]`.
pub fn xor_at(data: &mut [u8], offset_in_entry: u64) {
    let mut key = KEY;
    key.rotate_left((offset_in_entry % 8) as usize);
    for block in data.chunks_mut(KEY.len()) {
        for (byte, key_byte) in block.iter_mut().zip(key) {
            *byte ^= key_byte;
        }
    }
}

/// One slot of the table of contents.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// The path inside the package, with `\` between folders.
    pub path: String,
    pub flags: u16,
    /// The hash of the path as the table stores it.
    pub hash: u64,
    pub size: u64,
    /// Where the payload starts in the package.
    pub offset: u64,
}

impl Entry {
    /// Whether the entry is a folder.
    pub fn is_dir(&self) -> bool {
        self.flags & FLAG_DIR != 0
    }

    /// Whether the payload is stored XOR ciphered.
    pub fn is_ciphered(&self) -> bool {
        self.flags & FLAG_XOR != 0
    }

    /// Whether the payload ends inside a package of `size` bytes.
    pub fn fits(&self, size: u64) -> bool {
        self.offset
            .checked_add(self.size)
            .is_some_and(|end| end <= size)
    }
}

/// The entry in one slot, or `None` when its path is empty, disagrees with
/// its length field, is not UTF-8 or holds a control character.
pub fn parse_slot(raw: &[u8]) -> Option<Entry> {
    let path_bytes = raw.get(..PATH_BYTES)?.split(|&byte| byte == 0).next()?;
    let length = u16::from_le_bytes(field(raw, LENGTH_AT)?);
    if path_bytes.is_empty() || usize::from(length) != path_bytes.len() {
        return None;
    }
    let path = std::str::from_utf8(path_bytes).ok()?;
    if path.chars().any(|char| char < ' ') {
        return None;
    }
    Some(Entry {
        path: path.to_owned(),
        flags: u16::from_le_bytes(field(raw, FLAGS_AT)?),
        hash: u64::from_le_bytes(field(raw, HASH_AT)?),
        size: u64::from_le_bytes(field(raw, SIZE_AT)?),
        offset: u64::from_le_bytes(field(raw, OFFSET_AT)?),
    })
}

/// The `N` bytes of a slot from `at`.
fn field<const N: usize>(raw: &[u8], at: usize) -> Option<[u8; N]> {
    raw.get(at..at + N)?.try_into().ok()
}

/// An open package whose entries are looked up in the table on disk, so
/// nothing of its 64 MB is kept in memory.
pub struct Catalogue {
    file: File,
    table_at: u64,
    slots: u64,
}

impl Catalogue {
    /// Opens the package at `path`, looking for a table of each size in
    /// [`TOC_SIZES`].
    pub fn open(path: &Path) -> Result<Catalogue, PackageError> {
        Catalogue::open_with(path, &TOC_SIZES)
    }

    /// Opens the package at `path`, trying each of `toc_sizes` in turn. A
    /// size is taken when the first slot of the table it gives reads and lies
    /// inside the file.
    fn open_with(path: &Path, toc_sizes: &[u64]) -> Result<Catalogue, PackageError> {
        let file = File::open(path).map_err(PackageError::Open)?;
        let size = file.metadata().map_err(PackageError::Read)?.len();
        let mut catalogue = Catalogue {
            file,
            table_at: 0,
            slots: 0,
        };
        for &toc_size in toc_sizes {
            let Some(table_at) = size.checked_sub(toc_size) else {
                continue;
            };
            catalogue.table_at = table_at;
            catalogue.slots = toc_size / SLOT as u64;
            if parse_slot(&catalogue.slot(0)?).is_some_and(|first| first.fits(size)) {
                return Ok(catalogue);
            }
        }
        Err(PackageError::NoTable)
    }

    /// The entry stored under exactly this path, found by its hash.
    pub fn find(&self, path: &str) -> Result<Option<Entry>, PackageError> {
        let wanted = fnv1a64_utf16(path);
        let (mut low, mut high) = (0, self.slots);
        // the range halves every time, so it is empty before the bits run out
        for _ in 0..u64::BITS {
            if low >= high {
                break;
            }
            let middle = low.midpoint(high);
            let raw = self.slot(middle)?;
            match place_of(&raw, wanted) {
                Ordering::Less => low = middle.saturating_add(1),
                Ordering::Greater => high = middle,
                Ordering::Equal => return Ok(parse_slot(&raw).filter(|entry| entry.path == path)),
            }
        }
        Ok(None)
    }

    /// Fills `into` from the entry's payload `at` bytes in, deciphered where
    /// it is stored ciphered.
    pub fn read(&self, entry: &Entry, at: u64, into: &mut [u8]) -> Result<(), PackageError> {
        let start = at
            .checked_add(into.len() as u64)
            .filter(|&end| end <= entry.size)
            .and_then(|_| entry.offset.checked_add(at))
            .ok_or_else(|| PackageError::PastEnd(entry.path.clone()))?;
        self.read_exact(start, into)?;
        if entry.is_ciphered() {
            xor_at(into, at);
        }
        Ok(())
    }

    /// The bytes of one slot, deciphered.
    fn slot(&self, index: u64) -> Result<[u8; SLOT], PackageError> {
        let mut raw = [0; SLOT];
        let at = index.saturating_mul(SLOT as u64);
        self.read_exact(self.table_at.saturating_add(at), &mut raw)?;
        // a slot starts at a whole number of keys into the table
        xor_at(&mut raw, 0);
        Ok(raw)
    }

    /// Fills `into` from `at` bytes into the file.
    fn read_exact(&self, at: u64, into: &mut [u8]) -> Result<(), PackageError> {
        let wanted = into.len();
        let read = self.file.seek_read(into, at).map_err(PackageError::Read)?;
        if read == wanted {
            Ok(())
        } else {
            Err(PackageError::Read(io::ErrorKind::UnexpectedEof.into()))
        }
    }
}

/// Where a slot stands against the hash `wanted`. The zero slots fill the
/// table's end, so they stand behind every hash.
fn place_of(raw: &[u8], wanted: u64) -> Ordering {
    let used = raw.iter().any(|&byte| byte != 0);
    match field(raw, HASH_AT) {
        Some(hash) if used => u64::from_le_bytes(hash).cmp(&wanted),
        _ => Ordering::Greater,
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use super::*;

    /// The key as the package's notes write it down.
    const TEST_KEY: [u8; 8] = [0xC1, 0x35, 0x11, 0x7D, 0xA9, 0x21, 0x97, 0x9F];

    #[test]
    fn the_constants_are_the_documented_ones() {
        assert_eq!(KEY, TEST_KEY);
        assert_eq!(SLOT, 256);
        assert_eq!((FLAG_DIR, FLAG_XOR), (0x0001, 0x0100));
        assert_eq!(TOC_SIZES, [64 << 20, 32 << 20]);
    }

    #[test]
    fn the_hash_is_fnv1a_64_over_utf16le() {
        assert_eq!(fnv1a64_utf16(""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a64_utf16("a"), 0x089b_e207_b544_f1e4);
        assert_eq!(fnv1a64_utf16("\u{e9}\u{20ac}"), 0xa763_47ef_d8eb_ad60);
    }

    #[test]
    fn the_cipher_starts_at_the_key_byte_of_its_place_in_the_entry() {
        let mut data = [0_u8; 10];
        xor_at(&mut data, 11);
        assert_eq!(
            data,
            [0x7d, 0xa9, 0x21, 0x97, 0x9f, 0xc1, 0x35, 0x11, 0x7d, 0xa9]
        );
        xor_at(&mut data, 11);
        assert_eq!(data, [0; 10]);
    }

    /// One slot, every field given.
    fn raw_slot(path: &[u8], flags: u16, length: u16, numbers: [u64; 3]) -> [u8; SLOT] {
        let mut raw = [0; SLOT];
        raw[..path.len()].copy_from_slice(path);
        raw[0xE4..0xE6].copy_from_slice(&flags.to_le_bytes());
        raw[0xE6..0xE8].copy_from_slice(&length.to_le_bytes());
        for (at, number) in numbers.into_iter().enumerate() {
            raw[0xE8 + at * 8..0xF0 + at * 8].copy_from_slice(&number.to_le_bytes());
        }
        raw
    }

    #[test]
    fn a_slot_reads_every_field_from_its_place() {
        assert_eq!(
            parse_slot(&raw_slot(b"content\\a.txt", 0x0102, 13, [7, 0x99, 0xAABB])),
            Some(Entry {
                path: "content\\a.txt".to_owned(),
                flags: 0x0102,
                hash: 7,
                size: 0x99,
                offset: 0xAABB,
            })
        );
        let longest = [b'a'; 0xE4];
        let entry = parse_slot(&raw_slot(&longest, 0, 0xE4, [1, 2, 3])).unwrap();
        assert_eq!(entry.path, "a".repeat(0xE4));
        assert_eq!(
            parse_slot(&raw_slot(b"my file", 0, 7, [1, 2, 3])).map(|entry| entry.path),
            Some("my file".to_owned())
        );
    }

    #[test]
    fn a_slot_whose_path_is_no_path_does_not_read() {
        let cases: [(&[u8], u16); 5] = [
            (b"", 0),
            (b"abc", 2),
            (b"abc", 4),
            (b"a\xffb", 3),
            (b"a\x1fb", 3),
        ];
        for (path, length) in cases {
            assert_eq!(parse_slot(&raw_slot(path, 0, length, [1, 2, 3])), None);
        }
    }

    fn entry(flags: u16, size: u64, offset: u64) -> Entry {
        Entry {
            path: "a".to_owned(),
            flags,
            hash: 0,
            size,
            offset,
        }
    }

    #[test]
    fn the_flag_bits_name_a_folder_and_a_ciphered_payload() {
        for (flags, folder, ciphered) in [
            (0x0000, false, false),
            (0x0001, true, false),
            (0x0100, false, true),
            (0x0101, true, true),
            (0x0202, false, false),
        ] {
            assert_eq!(entry(flags, 0, 0).is_dir(), folder);
            assert_eq!(entry(flags, 0, 0).is_ciphered(), ciphered);
        }
    }

    #[test]
    fn an_entry_fits_where_it_ends_inside_the_package() {
        assert!(entry(0, 10, 90).fits(100));
        assert!(!entry(0, 11, 90).fits(100));
        assert!(!entry(0, u64::MAX, 90).fits(u64::MAX));
    }

    const FILES: [(&str, &[u8]); 7] = [
        ("content\\a.txt", b"the first file"),
        ("content\\b.bin", b"a second one, ciphered"),
        ("content\\c.bin", b"3"),
        ("content\\d.bin", b"four"),
        ("system\\e.ini", b"x=1"),
        ("system\\f.ini", b"y=22"),
        ("system\\g.ini", b"z=333"),
    ];
    const CIPHERED: &str = "content\\b.bin";

    fn cipher(bytes: &mut [u8]) {
        for (at, byte) in bytes.iter_mut().enumerate() {
            *byte ^= TEST_KEY[at % 8];
        }
    }

    /// A package with the files above behind five bytes of nothing, and a
    /// table of `slots` slots.
    fn package(slots: usize) -> Vec<u8> {
        let mut data = vec![0; 5];
        let mut table: Vec<(u64, [u8; SLOT])> = FILES
            .iter()
            .map(|&(path, bytes)| {
                let mut bytes = bytes.to_vec();
                let mut flags = 0;
                if path == CIPHERED {
                    cipher(&mut bytes);
                    flags = 0x0100;
                }
                let hash = fnv1a64_utf16(path);
                let numbers = [hash, bytes.len() as u64, data.len() as u64];
                data.extend_from_slice(&bytes);
                let length = u16::try_from(path.len()).unwrap();
                (hash, raw_slot(path.as_bytes(), flags, length, numbers))
            })
            .collect();
        table.sort_unstable_by_key(|&(hash, _)| hash);
        let mut raw: Vec<u8> = table.iter().flat_map(|(_, slot)| *slot).collect();
        raw.resize(slots * SLOT, 0);
        cipher(&mut raw);
        data.extend_from_slice(&raw);
        data
    }

    /// A file of this name that goes when the test ends.
    struct Scratch(PathBuf);

    impl Scratch {
        fn with(name: &str, bytes: &[u8]) -> Scratch {
            let path = std::env::temp_dir().join(format!("acevo-core-package-{name}.kspkg"));
            fs::write(&path, bytes).unwrap();
            Scratch(path)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            fs::remove_file(&self.0).unwrap();
        }
    }

    fn text(catalogue: &Catalogue, path: &str) -> String {
        let entry = catalogue.find(path).unwrap().unwrap();
        let mut bytes = vec![0; usize::try_from(entry.size).unwrap()];
        catalogue.read(&entry, 0, &mut bytes).unwrap();
        String::from_utf8(bytes).unwrap()
    }

    #[test]
    fn every_file_is_found_by_its_path_and_reads_as_it_was_stored() {
        // from a table with no slot left over to one that is nearly empty
        for slots in [7, 8, 9, 64] {
            let file = Scratch::with(&format!("found-{slots}"), &package(slots));
            let catalogue = Catalogue::open_with(&file.0, &[slots as u64 * 256]).unwrap();
            for (path, bytes) in FILES {
                assert_eq!(text(&catalogue, path).as_bytes(), bytes);
            }
            for number in 0..50 {
                let missing = format!("content\\none{number}.txt");
                assert_eq!(catalogue.find(&missing).unwrap(), None);
            }
        }
    }

    #[test]
    fn a_path_whose_hash_belongs_to_another_file_is_not_found() {
        let mut bytes = package(16);
        // the first slot keeps its hash and names another file
        let table_at = bytes.len() - 16 * SLOT;
        let mut slot = bytes[table_at..table_at + SLOT].to_vec();
        cipher(&mut slot);
        let path = parse_slot(&slot).unwrap().path;
        slot[0] = b'C';
        cipher(&mut slot);
        bytes[table_at..table_at + SLOT].copy_from_slice(&slot);
        let file = Scratch::with("collision", &bytes);
        let catalogue = Catalogue::open_with(&file.0, &[16 * 256]).unwrap();
        assert_eq!(catalogue.find(&path).unwrap(), None);
    }

    #[test]
    fn a_part_of_a_file_reads_from_its_place() {
        let file = Scratch::with("part", &package(16));
        let catalogue = Catalogue::open_with(&file.0, &[16 * 256]).unwrap();
        for (path, expected) in [("content\\a.txt", b"first"), (CIPHERED, b"cond ")] {
            let entry = catalogue.find(path).unwrap().unwrap();
            let mut bytes = [0; 5];
            catalogue.read(&entry, 4, &mut bytes).unwrap();
            assert_eq!(&bytes, expected);
        }
    }

    #[test]
    fn reading_past_a_file_s_end_is_an_error_that_names_it() {
        let file = Scratch::with("past", &package(16));
        let catalogue = Catalogue::open_with(&file.0, &[16 * 256]).unwrap();
        let entry = catalogue.find("system\\e.ini").unwrap().unwrap();
        let mut two = [0; 2];
        catalogue.read(&entry, 1, &mut two).unwrap();
        assert_eq!(&two, b"=1");
        for at in [2, 3, u64::MAX] {
            let error = catalogue.read(&entry, at, &mut two).unwrap_err();
            assert_eq!(
                error.to_string(),
                "system\\e.ini is shorter than what was asked of it"
            );
        }
        let cut = Entry {
            offset: 1 << 40,
            ..entry
        };
        assert!(matches!(
            catalogue.read(&cut, 0, &mut two),
            Err(PackageError::Read(_))
        ));
    }

    #[test]
    fn a_table_is_looked_for_at_each_size() {
        let file = Scratch::with("sizes", &package(16));
        let sizes = [1 << 30, 8 * 256, 16 * 256];
        let catalogue = Catalogue::open_with(&file.0, &sizes).unwrap();
        assert_eq!(text(&catalogue, "system\\g.ini"), "z=333");
        assert!(matches!(
            Catalogue::open_with(&file.0, &sizes[..2]),
            Err(PackageError::NoTable)
        ));
        // the real sizes, far larger than this file
        assert!(matches!(
            Catalogue::open(&file.0),
            Err(PackageError::NoTable)
        ));
    }

    #[test]
    fn a_first_slot_past_the_file_s_end_is_no_table() {
        let mut table = vec![0; 4 * SLOT];
        table[..SLOT].copy_from_slice(&raw_slot(b"a", 0, 1, [1, 2, 4 * 256 - 1]));
        cipher(&mut table);
        let file = Scratch::with("first-slot", &table);
        assert!(matches!(
            Catalogue::open_with(&file.0, &[4 * 256]),
            Err(PackageError::NoTable)
        ));
    }

    #[test]
    fn a_missing_package_says_so() {
        let error = Catalogue::open(Path::new("no\\such\\content.kspkg")).err();
        assert!(matches!(error, Some(PackageError::Open(_))));
    }
}
