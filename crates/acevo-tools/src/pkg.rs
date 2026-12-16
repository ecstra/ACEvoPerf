//! The game's `content.kspkg` package, its table of contents, its cipher and
//! the commands of `tools/kspkg.py`.
//!
//! The file data starts at offset 0 and a table of contents fills the last
//! 64 MB of the file, or 32 MB in older builds. The table is a run of 256 byte
//! slots sorted by path hash, with the used slots first and zero slots after
//! them. A slot holds the path (UTF-8, NUL padded, 0xE4 bytes), then the
//! flags and the path length as `u16`, then the path hash, the size and the
//! offset as `u64`, all little endian. Flag bit 0 marks a folder and bit 8 a
//! payload stored XOR ciphered. The hash is FNV-1a 64 over the path as
//! UTF-16LE. The cipher XORs byte `i` of an entry with `KEY[i % 8]`, counting
//! from the start of the entry, and the whole table is ciphered the same way
//! from its first byte. Every payload is ciphered except the big streamed
//! `.texturemips` tile files, which are stored plain so DirectStorage can copy
//! them straight into the GPU's tile pools.
//!
//! A slot that does not read is left out and counted, an entry that runs past
//! the end of the package fails with an error, and `extract` never writes
//! outside its output folder.

use std::cmp::Reverse;
use std::collections::HashMap;
use std::fmt;
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use crate::glob;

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

/// How much of an entry is read at a time.
const CHUNK: usize = 8 << 20;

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

/// How many hash mismatches `verify` names.
const MISMATCHES_SHOWN: usize = 20;

/// The names Windows keeps for devices in every folder, whatever extension
/// follows them.
const DEVICE_NAMES: [&str; 32] = [
    "con",
    "prn",
    "aux",
    "nul",
    "conin$",
    "conout$",
    "com0",
    "com1",
    "com2",
    "com3",
    "com4",
    "com5",
    "com6",
    "com7",
    "com8",
    "com9",
    "com\u{b9}",
    "com\u{b2}",
    "com\u{b3}",
    "lpt0",
    "lpt1",
    "lpt2",
    "lpt3",
    "lpt4",
    "lpt5",
    "lpt6",
    "lpt7",
    "lpt8",
    "lpt9",
    "lpt\u{b9}",
    "lpt\u{b2}",
    "lpt\u{b3}",
];

/// Why a package could not be read or a command could not finish.
#[derive(Debug, thiserror::Error)]
pub enum PkgError {
    #[error("could not open {}, {source}", .path.display())]
    Open { path: PathBuf, source: io::Error },
    #[error("could not read the package, {0}")]
    Read(#[source] io::Error),
    #[error("could not locate a valid table of contents (unknown package layout)")]
    NoTable,
    #[error(
        "{path} runs past the end of the package, {} of its {} bytes are missing",
        thousands(.missing),
        thousands(.size)
    )]
    PastEnd {
        path: String,
        missing: u64,
        size: u64,
    },
    #[error("not found: {0}")]
    NotFound(String),
    #[error("could not create {}, {source}", .path.display())]
    Create { path: PathBuf, source: io::Error },
    #[error("could not remove the partly written {}, {source}", .path.display())]
    Remove { path: PathBuf, source: io::Error },
    #[error("could not write the output, {0}")]
    Write(#[source] io::Error),
    /// What a command line tool reports after `extract` refused some paths.
    #[error("{0} file(s) refused for paths outside the output folder")]
    Refused(usize),
}

/// FNV-1a 64 over `path` encoded as UTF-16LE, the hash the table keeps.
pub fn fnv1a64_utf16(path: &str) -> u64 {
    path.encode_utf16()
        .flat_map(u16::to_le_bytes)
        .fold(FNV_OFFSET_BASIS, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(FNV_PRIME)
        })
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

    /// The letter `list` shows, `D` for a folder, `X` for a ciphered file and
    /// `P` for a plain one.
    fn kind(&self) -> char {
        if self.is_dir() {
            'D'
        } else if self.is_ciphered() {
            'X'
        } else {
            'P'
        }
    }
}

/// An open package and its table of contents.
pub struct Package {
    file: File,
    size: u64,
    toc_size: u64,
    entries: Vec<Entry>,
    unreadable: usize,
}

impl Package {
    /// Opens the package at `path`, looking for a table of each size in
    /// [`TOC_SIZES`].
    pub fn open(path: &Path) -> Result<Self, PkgError> {
        Self::open_with(path, &TOC_SIZES)
    }

    /// Opens the package at `path`, trying each of `toc_sizes` in turn. A size
    /// is taken when it is smaller than the file and the first slot of the
    /// table it gives reads and lies inside the file.
    pub fn open_with(path: &Path, toc_sizes: &[u64]) -> Result<Self, PkgError> {
        let file = File::open(path).map_err(|source| PkgError::Open {
            path: path.to_path_buf(),
            source,
        })?;
        let size = file.metadata().map_err(PkgError::Read)?.len();
        for &toc_size in toc_sizes {
            if toc_size >= size {
                continue;
            }
            let table = read_table(&file, size, toc_size)?;
            let Some(first) = table.get(..SLOT).and_then(parse_slot) else {
                continue;
            };
            if first
                .offset
                .checked_add(first.size)
                .is_none_or(|end| end > size)
            {
                continue;
            }
            let (entries, unreadable) = parse_table(&table);
            return Ok(Self {
                file,
                size,
                toc_size,
                entries,
                unreadable,
            });
        }
        Err(PkgError::NoTable)
    }

    /// The entries in table order, the unreadable slots left out.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// How many slots held bytes but did not read as an entry.
    pub fn unreadable(&self) -> usize {
        self.unreadable
    }

    /// The size of the package file in bytes.
    pub fn size(&self) -> u64 {
        self.size
    }

    /// The size of the table of contents in bytes.
    pub fn toc_size(&self) -> u64 {
        self.toc_size
    }

    /// The first entry named `path`, ignoring letter case and taking `/` as
    /// `\`.
    pub fn find(&self, path: &str) -> Option<&Entry> {
        let wanted = path.replace('/', "\\").to_lowercase();
        self.entries
            .iter()
            .find(|entry| entry.path.to_lowercase() == wanted)
    }

    /// Writes the payload of `entry` to `out`, deciphered where it is stored
    /// ciphered, a piece at a time.
    pub fn read_entry(&self, entry: &Entry, out: &mut dyn Write) -> Result<(), PkgError> {
        self.copy_entry(entry, out, CHUNK)
    }

    /// The payload of `entry`, deciphered where it is stored ciphered.
    pub fn read_entry_bytes(&self, entry: &Entry) -> Result<Vec<u8>, PkgError> {
        let mut bytes = Vec::new();
        self.read_entry(entry, &mut bytes)?;
        Ok(bytes)
    }

    /// Writes the payload of `entry` to `out`, `chunk` bytes at a time at
    /// most, where `chunk` is not zero. The cipher counts from the start of
    /// the entry across pieces. A piece that comes back short is written and
    /// then fails the copy.
    fn copy_entry(&self, entry: &Entry, out: &mut dyn Write, chunk: usize) -> Result<(), PkgError> {
        let mut file = &self.file;
        file.seek(SeekFrom::Start(entry.offset))
            .map_err(PkgError::Read)?;
        let mut piece =
            Vec::with_capacity(usize::try_from(entry.size).map_or(chunk, |size| size.min(chunk)));
        // The pieces are counted from the size, so the loop ends whatever the reads return.
        for start in (0..entry.size).step_by(chunk) {
            let remaining = entry.size.saturating_sub(start);
            let wanted = remaining.min(chunk as u64);
            piece.clear();
            file.take(wanted)
                .read_to_end(&mut piece)
                .map_err(PkgError::Read)?;
            if entry.is_ciphered() {
                xor_at(&mut piece, start);
            }
            out.write_all(&piece).map_err(PkgError::Write)?;
            let got = piece.len() as u64;
            if got < wanted {
                return Err(PkgError::PastEnd {
                    path: entry.path.clone(),
                    missing: remaining.saturating_sub(got),
                    size: entry.size,
                });
            }
        }
        Ok(())
    }
}

/// The table of `toc_size` bytes at the end of a file of `size` bytes,
/// deciphered.
fn read_table(file: &File, size: u64, toc_size: u64) -> Result<Vec<u8>, PkgError> {
    let mut reader = file;
    reader
        .seek(SeekFrom::Start(size.saturating_sub(toc_size)))
        .map_err(PkgError::Read)?;
    let mut table = Vec::with_capacity(usize::try_from(toc_size).unwrap_or(0));
    reader
        .take(toc_size)
        .read_to_end(&mut table)
        .map_err(PkgError::Read)?;
    xor_at(&mut table, 0);
    Ok(table)
}

/// The entries of a deciphered table up to its first zero slot, and how many
/// slots with bytes in them did not read.
fn parse_table(table: &[u8]) -> (Vec<Entry>, usize) {
    let mut entries = Vec::new();
    let mut unreadable = 0;
    let (slots, _) = table.as_chunks::<SLOT>();
    for raw in slots
        .iter()
        .take_while(|raw| raw.iter().any(|&byte| byte != 0))
    {
        match parse_slot(raw) {
            Some(entry) => entries.push(entry),
            None => unreadable += 1,
        }
    }
    (entries, unreadable)
}

/// The entry in one slot, or `None` when its path is empty, disagrees with
/// its length field, is not UTF-8 or holds a control character.
fn parse_slot(raw: &[u8]) -> Option<Entry> {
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

/// How `list` orders the entries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    /// By path, ignoring letter case.
    Path,
    /// By size, the largest first.
    Size,
    /// By offset in the package.
    Offset,
}

/// What `extract` did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExtractReport {
    /// The files written.
    pub extracted: usize,
    /// The files refused for a path that would land outside the folder.
    pub refused: usize,
}

/// Writes the warning about unreadable slots to `log`, where there are any.
pub fn warn_unreadable(pkg: &Package, log: &mut dyn Write) -> Result<(), PkgError> {
    if pkg.unreadable > 0 {
        line(
            log,
            format_args!(
                "warning: {} table slot(s) could not be read and are left out of everything below",
                pkg.unreadable
            ),
        )?;
    }
    Ok(())
}

/// Writes the package's size, its table, its payload and its roots.
pub fn info(pkg: &Package, path_shown: &str, out: &mut dyn Write) -> Result<(), PkgError> {
    let files: Vec<&Entry> = pkg.entries.iter().filter(|entry| !entry.is_dir()).collect();
    let dirs = pkg.entries.len() - files.len();
    let ciphered = files.iter().filter(|entry| entry.is_ciphered()).count();
    let payload: u128 = files.iter().map(|entry| u128::from(entry.size)).sum();
    let sorted = if pkg.entries.is_sorted_by_key(|entry| entry.hash) {
        "True"
    } else {
        "False"
    };
    let roots = roots(&pkg.entries)
        .iter()
        .map(|(root, count)| format!("{root} ({count})"))
        .collect::<Vec<_>>()
        .join(", ");
    line(out, format_args!("package      : {path_shown}"))?;
    line(
        out,
        format_args!(
            "size         : {} bytes ({} GiB)",
            thousands(pkg.size),
            one_decimal(u128::from(pkg.size), 30)
        ),
    )?;
    line(
        out,
        format_args!(
            "toc          : last {} MB, {} slots, {} used ({} files, {} dirs)",
            pkg.toc_size >> 20,
            thousands(pkg.toc_size / SLOT as u64),
            thousands(pkg.entries.len()),
            thousands(files.len()),
            thousands(dirs)
        ),
    )?;
    line(
        out,
        format_args!(
            "toc start    : {:#x}",
            pkg.size.saturating_sub(pkg.toc_size)
        ),
    )?;
    line(
        out,
        format_args!(
            "payload      : {} bytes; xor-ciphered files: {}, plain: {}",
            thousands(payload),
            thousands(ciphered),
            thousands(files.len() - ciphered)
        ),
    )?;
    line(
        out,
        format_args!("sorted by    : hash ascending -> {sorted}"),
    )?;
    line(out, format_args!("roots        : {roots}"))
}

/// Each first path part and how many entries start with it, the most first
/// and in the order they first appear where the counts tie.
fn roots(entries: &[Entry]) -> Vec<(&str, usize)> {
    let mut counts: Vec<(&str, usize)> = Vec::new();
    let mut index: HashMap<&str, usize> = HashMap::new();
    for entry in entries {
        let root = entry
            .path
            .split_once('\\')
            .map_or(entry.path.as_str(), |(root, _)| root);
        let at = *index.entry(root).or_insert_with(|| {
            counts.push((root, 0));
            counts.len() - 1
        });
        if let Some((_, count)) = counts.get_mut(at) {
            *count += 1;
        }
    }
    counts.sort_by_key(|&(_, count)| Reverse(count));
    counts
}

/// Writes one line per entry matching `filter` to `out`, in `sort` order,
/// and the count to `log`. An empty filter matches every entry.
pub fn list(
    pkg: &Package,
    filter: Option<&str>,
    sort: Sort,
    out: &mut dyn Write,
    log: &mut dyn Write,
) -> Result<(), PkgError> {
    let pattern = filter.filter(|pattern| !pattern.is_empty());
    let mut selected: Vec<&Entry> = pkg
        .entries
        .iter()
        .filter(|entry| pattern.is_none_or(|pattern| glob::matches(pattern, &entry.path)))
        .collect();
    match sort {
        Sort::Path => selected.sort_by_cached_key(|entry| entry.path.to_lowercase()),
        Sort::Size => selected.sort_by_key(|entry| Reverse(entry.size)),
        Sort::Offset => selected.sort_by_key(|entry| entry.offset),
    }
    for entry in &selected {
        line(
            out,
            format_args!(
                "{} {:>12} {:>14}  {}",
                entry.kind(),
                thousands(entry.size),
                thousands(entry.offset),
                entry.path
            ),
        )?;
    }
    line(log, format_args!("{} entries", thousands(selected.len())))
}

/// Writes every file matching one of `globs` under `out_dir`, deciphered,
/// and refuses each one whose path would land outside it. The refusals, the
/// paths written when `verbose` and the count go to `log`. A file that fails
/// part way is removed and stops the run.
pub fn extract(
    pkg: &Package,
    globs: &[String],
    out_dir: &Path,
    verbose: bool,
    log: &mut dyn Write,
) -> Result<ExtractReport, PkgError> {
    let mut report = ExtractReport {
        extracted: 0,
        refused: 0,
    };
    for entry in &pkg.entries {
        if entry.is_dir()
            || !globs
                .iter()
                .any(|pattern| glob::matches(pattern, &entry.path))
        {
            continue;
        }
        // The path comes from the package, so a crafted one could name a drive or climb out of the folder.
        let Some(target) = target_inside(out_dir, &entry.path) else {
            line(
                log,
                format_args!(
                    "refused {}, it would be written outside {}",
                    entry.path,
                    out_dir.display()
                ),
            )?;
            report.refused += 1;
            continue;
        };
        write_file(pkg, entry, &target)?;
        report.extracted += 1;
        if verbose {
            line(log, format_args!("{}", entry.path))?;
        }
    }
    line(
        log,
        format_args!(
            "extracted {} file(s) to {}",
            report.extracted,
            out_dir.display()
        ),
    )?;
    Ok(report)
}

/// Where `entry_path` lands under `root`, or `None` when it could land
/// anywhere else. A leading `\`, a part that is empty or only dots and spaces
/// (which Windows trims, so `.. ` is `..`), a part with a colon (a drive or a
/// stream) or a device name refuses the whole path.
fn target_inside(root: &Path, entry_path: &str) -> Option<PathBuf> {
    let mut target = root.to_path_buf();
    for part in entry_path.split(['\\', '/']) {
        let trimmed = part.trim_end_matches(['.', ' ']);
        if trimmed.is_empty() || part.contains(':') || is_device(trimmed) {
            return None;
        }
        target.push(part);
    }
    Some(target)
}

/// Whether Windows takes the file `name` for a device.
fn is_device(name: &str) -> bool {
    let stem = name
        .split_once('.')
        .map_or(name, |(stem, _)| stem)
        .trim_end_matches(' ')
        .to_lowercase();
    DEVICE_NAMES.contains(&stem.as_str())
}

/// Writes the payload of `entry` to `target`, and removes what was written
/// when the payload could not be read whole.
fn write_file(pkg: &Package, entry: &Entry, target: &Path) -> Result<(), PkgError> {
    if let Some(folder) = target.parent() {
        fs::create_dir_all(folder).map_err(|source| PkgError::Create {
            path: folder.to_path_buf(),
            source,
        })?;
    }
    let mut file = File::create(target).map_err(|source| PkgError::Create {
        path: target.to_path_buf(),
        source,
    })?;
    let written = pkg.read_entry(entry, &mut file);
    drop(file);
    if written.is_err() {
        fs::remove_file(target).map_err(|source| PkgError::Remove {
            path: target.to_path_buf(),
            source,
        })?;
    }
    written
}

/// Writes the decoded payload of the entry named `path`, ignoring letter
/// case and taking `/` as `\`.
pub fn cat(pkg: &Package, path: &str, out: &mut dyn Write) -> Result<(), PkgError> {
    let entry = pkg
        .find(path)
        .ok_or_else(|| PkgError::NotFound(path.to_owned()))?;
    pkg.read_entry(entry, out)
}

/// Writes how many entries hash to a value other than the one the table
/// keeps, and names the first twenty.
pub fn verify(pkg: &Package, out: &mut dyn Write) -> Result<(), PkgError> {
    let mismatches: Vec<(&Entry, u64)> = pkg
        .entries
        .iter()
        .map(|entry| (entry, fnv1a64_utf16(&entry.path)))
        .filter(|(entry, computed)| *computed != entry.hash)
        .collect();
    line(
        out,
        format_args!(
            "{} entries, {} hash mismatches",
            thousands(pkg.entries.len()),
            mismatches.len()
        ),
    )?;
    for (entry, computed) in mismatches.iter().take(MISMATCHES_SHOWN) {
        line(
            out,
            format_args!("   {} {:#x} {computed:#x}", entry.path, entry.hash),
        )?;
    }
    Ok(())
}

/// The files and bytes of one extension, plain and ciphered apart.
#[derive(Default)]
struct Totals {
    plain: usize,
    ciphered: usize,
    plain_bytes: u128,
    ciphered_bytes: u128,
}

impl Totals {
    fn bytes(&self) -> u128 {
        self.plain_bytes + self.ciphered_bytes
    }
}

/// Writes the files and megabytes of each extension, plain and ciphered
/// apart, the largest total first.
pub fn stats(pkg: &Package, out: &mut dyn Write) -> Result<(), PkgError> {
    let mut totals: Vec<(String, Totals)> = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();
    for entry in pkg.entries.iter().filter(|entry| !entry.is_dir()) {
        let at = *index
            .entry(extension(&entry.path))
            .or_insert_with_key(|extension| {
                totals.push((extension.clone(), Totals::default()));
                totals.len() - 1
            });
        let Some((_, total)) = totals.get_mut(at) else {
            continue;
        };
        if entry.is_ciphered() {
            total.ciphered += 1;
            total.ciphered_bytes += u128::from(entry.size);
        } else {
            total.plain += 1;
            total.plain_bytes += u128::from(entry.size);
        }
    }
    totals.sort_by_key(|(_, total)| Reverse(total.bytes()));
    line(
        out,
        format_args!(
            "{:<28} {:>8} {:>8} {:>10} {:>10}",
            "ext", "plain#", "xor#", "plain MB", "xor MB"
        ),
    )?;
    for (extension, total) in &totals {
        line(
            out,
            format_args!(
                "{extension:<28} {:>8} {:>8} {:>10} {:>10}",
                total.plain,
                total.ciphered,
                one_decimal(total.plain_bytes, 20),
                one_decimal(total.ciphered_bytes, 20)
            ),
        )?;
    }
    Ok(())
}

/// The lowercased extension of the file name at the end of `path`, or
/// `<none>` when the name has no dot.
fn extension(path: &str) -> String {
    let name = path.rsplit_once('\\').map_or(path, |(_, name)| name);
    name.rsplit_once('.').map_or_else(
        || "<none>".to_owned(),
        |(_, extension)| extension.to_lowercase(),
    )
}

/// Writes `text` and a line break to `out`.
fn line(out: &mut dyn Write, text: fmt::Arguments<'_>) -> Result<(), PkgError> {
    writeln!(out, "{text}").map_err(PkgError::Write)
}

/// `value` in decimal with a comma between groups of three digits.
fn thousands(value: impl fmt::Display) -> String {
    let digits = value.to_string();
    let mut grouped = String::new();
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    grouped
}

/// `value` divided by `2^shift` with one decimal, rounded half to even like
/// Python's `.1f` on that exact quotient.
fn one_decimal(value: u128, shift: u32) -> String {
    let unit = 1_u128 << shift;
    let half = unit / 2;
    let scaled = value.saturating_mul(10);
    let mut tenths = scaled / unit;
    let rest = scaled % unit;
    if rest > half || (rest == half && tenths % 2 == 1) {
        tenths += 1;
    }
    format!("{}.{}", tenths / 10, tenths % 10)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    /// The cipher key and flag bits as the format documents them, kept apart
    /// from the code's own constants.
    const TEST_KEY: [u8; 8] = [0xc1, 0x35, 0x11, 0x7d, 0xa9, 0x21, 0x97, 0x9f];
    const DIR: u16 = 0x0001;
    const XOR: u16 = 0x0100;

    /// A table of 16 slots, the small size the tests give `open_with`.
    const TABLE: u64 = 16 * 256;

    /// XOR with the key from the first byte on, the way the game stores a
    /// ciphered entry or the table.
    fn cipher(bytes: &mut [u8]) {
        for (at, byte) in bytes.iter_mut().enumerate() {
            *byte ^= TEST_KEY[at % 8];
        }
    }

    /// One 256 byte slot, every field given.
    fn raw_slot(
        path: &[u8],
        flags: u16,
        length: u16,
        hash: u64,
        size: u64,
        offset: u64,
    ) -> Vec<u8> {
        let mut raw = vec![0_u8; 256];
        raw[..path.len()].copy_from_slice(path);
        raw[0xE4..0xE6].copy_from_slice(&flags.to_le_bytes());
        raw[0xE6..0xE8].copy_from_slice(&length.to_le_bytes());
        raw[0xE8..0xF0].copy_from_slice(&hash.to_le_bytes());
        raw[0xF0..0xF8].copy_from_slice(&size.to_le_bytes());
        raw[0xF8..0x100].copy_from_slice(&offset.to_le_bytes());
        raw
    }

    /// A slot the way the game writes it, with the right length and hash.
    fn slot(path: &str, flags: u16, size: u64, offset: u64) -> Vec<u8> {
        let length = u16::try_from(path.len()).unwrap();
        raw_slot(
            path.as_bytes(),
            flags,
            length,
            fnv1a64_utf16(path),
            size,
            offset,
        )
    }

    /// A whole package file, the data region and then a table of
    /// `table_slots` slots holding `slots` first, ciphered as a whole.
    fn package_bytes(data: &[u8], slots: &[Vec<u8>], table_slots: usize) -> Vec<u8> {
        let mut table = vec![0_u8; table_slots * 256];
        for (at, raw) in slots.iter().enumerate() {
            table[at * 256..(at + 1) * 256].copy_from_slice(raw);
        }
        cipher(&mut table);
        let mut bytes = data.to_vec();
        bytes.extend_from_slice(&table);
        bytes
    }

    /// A fresh folder for one test, emptied first in case an earlier run
    /// left it behind.
    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("acevo-tools-pkg-test-{name}"));
        if dir.exists() {
            fs::remove_dir_all(&dir).unwrap();
        }
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_package(dir: &Path, bytes: &[u8]) -> PathBuf {
        let path = dir.join("content.kspkg");
        fs::write(&path, bytes).unwrap();
        path
    }

    fn text(bytes: Vec<u8>) -> String {
        String::from_utf8(bytes).unwrap()
    }

    const PLAIN: &[u8] = b"plain payload!";
    const CIPHERED: &[u8] = b"ciphered payload that spans chunks";
    const SCENE: &[u8] = b"scene data!!!!";
    const CONFIG: &[u8] = b"x=1\n";

    /// The sample package: 5000 bytes of data, then a table of 16 slots,
    /// 9096 bytes in all. Its slots are a folder, a plain file at offset 5,
    /// a ciphered file at offset 21 and one at offset 60 (neither a multiple
    /// of 8, so the cipher must count from the entry), a slot whose length
    /// field is wrong, a plain file in a second root, a file that runs past
    /// the end of the package, a zero slot, and a file after it.
    fn sample_bytes() -> Vec<u8> {
        let mut data = vec![0_u8; 5000];
        data[5..19].copy_from_slice(PLAIN);
        let mut ciphered = CIPHERED.to_vec();
        cipher(&mut ciphered);
        data[21..55].copy_from_slice(&ciphered);
        let mut scene = SCENE.to_vec();
        cipher(&mut scene);
        data[60..74].copy_from_slice(&scene);
        data[80..84].copy_from_slice(CONFIG);
        let slots = vec![
            slot("content", DIR, 0, 0),
            slot("content\\cars\\a.txt", 0, 14, 5),
            slot("content\\cars\\B.bin", XOR, 34, 21),
            raw_slot(b"content\\bad", 0, 99, 1, 4, 80),
            slot("content\\tracks\\eifel\\eifel.scene", XOR, 14, 60),
            slot("system\\config.ini", 0, 4, 80),
            slot("content\\past_end.bin", 0, 1000, 9000),
            vec![0_u8; 256],
            slot("content\\after_gap.txt", 0, 4, 80),
        ];
        package_bytes(&data, &slots, 16)
    }

    fn open_sample(name: &str) -> (PathBuf, Package) {
        let dir = scratch(name);
        let path = write_package(&dir, &sample_bytes());
        let pkg = Package::open_with(&path, &[TABLE]).unwrap();
        (dir, pkg)
    }

    fn finish(dir: PathBuf, pkg: Package) {
        drop(pkg);
        fs::remove_dir_all(dir).unwrap();
    }

    fn entry(pkg: &Package, path: &str) -> Entry {
        pkg.entries()
            .iter()
            .find(|entry| entry.path == path)
            .unwrap()
            .clone()
    }

    // The hash and the cipher.

    #[test]
    fn the_constants_are_the_documented_ones() {
        assert_eq!(KEY, TEST_KEY);
        assert_eq!(SLOT, 256);
        assert_eq!(FLAG_DIR, DIR);
        assert_eq!(FLAG_XOR, XOR);
        assert_eq!(TOC_SIZES, [64 << 20, 32 << 20]);
    }

    #[test]
    fn the_hash_is_fnv1a_64_over_utf16le() {
        assert_eq!(fnv1a64_utf16(""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a64_utf16("a"), 0x089b_e207_b544_f1e4);
        assert_eq!(fnv1a64_utf16("content\\cars\\x.txt"), 0xf5e2_a7d9_5141_d229);
        assert_eq!(fnv1a64_utf16("\u{e9}\u{20ac}"), 0xa763_47ef_d8eb_ad60);
    }

    #[test]
    fn xor_at_offset_zero_lays_the_key_from_its_first_byte() {
        let mut data = [0_u8; 10];
        xor_at(&mut data, 0);
        assert_eq!(
            data,
            [0xc1, 0x35, 0x11, 0x7d, 0xa9, 0x21, 0x97, 0x9f, 0xc1, 0x35]
        );
    }

    #[test]
    fn xor_at_an_offset_starts_at_that_key_byte() {
        let mut data = [0_u8; 10];
        xor_at(&mut data, 3);
        assert_eq!(
            data,
            [0x7d, 0xa9, 0x21, 0x97, 0x9f, 0xc1, 0x35, 0x11, 0x7d, 0xa9]
        );
        let mut again = [0_u8; 10];
        xor_at(&mut again, 11);
        assert_eq!(again, data);
        let mut last = [0_u8; 3];
        xor_at(&mut last, u64::MAX);
        assert_eq!(last, [0x9f, 0xc1, 0x35]);
    }

    #[test]
    fn xor_at_twice_gives_back_the_data() {
        let mut data = *b"some text";
        xor_at(&mut data, 5);
        assert_ne!(&data, b"some text");
        xor_at(&mut data, 5);
        assert_eq!(&data, b"some text");
        let mut empty: [u8; 0] = [];
        xor_at(&mut empty, 5);
    }

    // Slots.

    #[test]
    fn a_slot_reads_every_field_from_its_place() {
        let raw = raw_slot(
            b"content\\a.txt",
            0x0102,
            13,
            0x1122_3344_5566_7788,
            0x99,
            0xAABB,
        );
        assert_eq!(
            parse_slot(&raw),
            Some(Entry {
                path: "content\\a.txt".to_owned(),
                flags: 0x0102,
                hash: 0x1122_3344_5566_7788,
                size: 0x99,
                offset: 0xAABB,
            })
        );
    }

    #[test]
    fn a_slot_path_may_fill_all_of_its_bytes() {
        let path = [b'a'; 0xE4];
        let entry = parse_slot(&raw_slot(&path, 0, 0xE4, 1, 2, 3)).unwrap();
        assert_eq!(entry.path, "a".repeat(0xE4));
    }

    #[test]
    fn a_slot_length_counts_utf8_bytes() {
        let entry = parse_slot(&raw_slot("\u{e9}".as_bytes(), 0, 2, 1, 2, 3)).unwrap();
        assert_eq!(entry.path, "\u{e9}");
        assert_eq!(
            parse_slot(&raw_slot("\u{e9}".as_bytes(), 0, 1, 1, 2, 3)),
            None
        );
    }

    #[test]
    fn a_slot_with_an_empty_path_does_not_read() {
        assert_eq!(parse_slot(&raw_slot(b"", 0, 0, 1, 2, 3)), None);
    }

    #[test]
    fn a_slot_whose_length_disagrees_does_not_read() {
        assert_eq!(parse_slot(&raw_slot(b"abc", 0, 2, 1, 2, 3)), None);
        assert_eq!(parse_slot(&raw_slot(b"abc", 0, 4, 1, 2, 3)), None);
    }

    #[test]
    fn a_slot_that_is_not_utf8_does_not_read() {
        assert_eq!(parse_slot(&raw_slot(b"a\xffb", 0, 3, 1, 2, 3)), None);
    }

    #[test]
    fn a_slot_with_a_control_character_does_not_read() {
        assert_eq!(parse_slot(&raw_slot(b"a\x1fb", 0, 3, 1, 2, 3)), None);
        assert_eq!(parse_slot(&raw_slot(b"a\tb", 0, 3, 1, 2, 3)), None);
        assert_eq!(parse_slot(&raw_slot(b"\x01", 0, 1, 1, 2, 3)), None);
        let spaced = parse_slot(&raw_slot(b"my file", 0, 7, 1, 2, 3)).unwrap();
        assert_eq!(spaced.path, "my file");
        let tilde = parse_slot(&raw_slot(b"a~\x7f", 0, 3, 1, 2, 3)).unwrap();
        assert_eq!(tilde.path, "a~\u{7f}");
    }

    #[test]
    fn the_flag_bits_name_a_folder_and_a_ciphered_payload() {
        let with = |flags| Entry {
            path: "a".to_owned(),
            flags,
            hash: 0,
            size: 0,
            offset: 0,
        };
        assert!(with(0x0001).is_dir());
        assert!(!with(0x0001).is_ciphered());
        assert!(with(0x0100).is_ciphered());
        assert!(!with(0x0100).is_dir());
        assert!(with(0x0101).is_dir());
        assert!(with(0x0101).is_ciphered());
        assert!(!with(0x0000).is_dir());
        assert!(!with(0x0000).is_ciphered());
        assert!(!with(0x0202).is_dir());
        assert!(!with(0x0202).is_ciphered());
    }

    // Finding the table.

    #[test]
    fn opens_the_sample_and_reads_its_table() {
        let (dir, pkg) = open_sample("opens");
        assert_eq!(pkg.size(), 9096);
        assert_eq!(pkg.toc_size(), TABLE);
        let paths: Vec<&str> = pkg
            .entries()
            .iter()
            .map(|entry| entry.path.as_str())
            .collect();
        assert_eq!(
            paths,
            [
                "content",
                "content\\cars\\a.txt",
                "content\\cars\\B.bin",
                "content\\tracks\\eifel\\eifel.scene",
                "system\\config.ini",
                "content\\past_end.bin",
            ]
        );
        let scene = entry(&pkg, "content\\tracks\\eifel\\eifel.scene");
        assert_eq!(scene.flags, XOR);
        assert_eq!(scene.size, 14);
        assert_eq!(scene.offset, 60);
        assert_eq!(
            scene.hash,
            fnv1a64_utf16("content\\tracks\\eifel\\eifel.scene")
        );
        finish(dir, pkg);
    }

    #[test]
    fn an_unreadable_slot_is_counted_and_left_out() {
        let (dir, pkg) = open_sample("unreadable");
        assert_eq!(pkg.unreadable(), 1);
        assert!(
            pkg.entries()
                .iter()
                .all(|entry| entry.path != "content\\bad")
        );
        let mut log = Vec::new();
        warn_unreadable(&pkg, &mut log).unwrap();
        assert_eq!(
            text(log),
            "warning: 1 table slot(s) could not be read and are left out of everything below\n"
        );
        finish(dir, pkg);
    }

    #[test]
    fn a_table_with_every_slot_readable_warns_of_nothing() {
        let dir = scratch("no-warning");
        let path = write_package(&dir, &package_bytes(&[0; 64], &[slot("a", 0, 1, 0)], 16));
        let pkg = Package::open_with(&path, &[TABLE]).unwrap();
        assert_eq!(pkg.unreadable(), 0);
        let mut log = Vec::new();
        warn_unreadable(&pkg, &mut log).unwrap();
        assert_eq!(log, b"");
        finish(dir, pkg);
    }

    #[test]
    fn several_unreadable_slots_are_all_counted() {
        let dir = scratch("several-unreadable");
        let slots = [
            slot("a", 0, 1, 0),
            raw_slot(b"b", 0, 5, 1, 1, 0),
            raw_slot(b"c\x02", 0, 2, 1, 1, 0),
            slot("d", 0, 1, 0),
        ];
        let path = write_package(&dir, &package_bytes(&[0; 64], &slots, 16));
        let pkg = Package::open_with(&path, &[TABLE]).unwrap();
        assert_eq!(pkg.unreadable(), 2);
        assert_eq!(pkg.entries().len(), 2);
        finish(dir, pkg);
    }

    #[test]
    fn the_table_ends_at_the_first_zero_slot() {
        let (dir, pkg) = open_sample("zero-slot");
        assert!(pkg.find("content\\after_gap.txt").is_none());
        assert_eq!(pkg.entries().len(), 6);
        finish(dir, pkg);
    }

    #[test]
    fn a_table_size_not_smaller_than_the_file_is_skipped() {
        let dir = scratch("only-a-table");
        let path = write_package(&dir, &package_bytes(&[], &[slot("a", 0, 1, 0)], 16));
        assert!(matches!(
            Package::open_with(&path, &[TABLE]),
            Err(PkgError::NoTable)
        ));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_larger_table_size_whose_first_slot_does_not_read_falls_back() {
        let dir = scratch("falls-back");
        let path = write_package(&dir, &sample_bytes());
        let pkg = Package::open_with(&path, &[2 * TABLE, TABLE]).unwrap();
        assert_eq!(pkg.toc_size(), TABLE);
        assert_eq!(pkg.entries().len(), 6);
        drop(pkg);
        let pkg = Package::open_with(&path, &[9096, TABLE]).unwrap();
        assert_eq!(pkg.toc_size(), TABLE);
        finish(dir, pkg);
    }

    #[test]
    fn a_first_slot_past_the_end_of_the_file_rejects_the_table() {
        let dir = scratch("first-past-end");
        let size = 64 + TABLE;
        let path = write_package(
            &dir,
            &package_bytes(&[0; 64], &[slot("a", 0, 2, size - 1)], 16),
        );
        assert!(matches!(
            Package::open_with(&path, &[TABLE]),
            Err(PkgError::NoTable)
        ));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_first_slot_ending_at_the_end_of_the_file_is_accepted() {
        let dir = scratch("first-at-end");
        let size = 64 + TABLE;
        let path = write_package(
            &dir,
            &package_bytes(&[0; 64], &[slot("a", 0, 1, size - 1)], 16),
        );
        let pkg = Package::open_with(&path, &[TABLE]).unwrap();
        assert_eq!(pkg.entries().len(), 1);
        finish(dir, pkg);
    }

    #[test]
    fn a_first_slot_whose_end_overflows_rejects_the_table() {
        let dir = scratch("first-overflows");
        let slots = [slot("a", 0, 2, u64::MAX)];
        let path = write_package(&dir, &package_bytes(&[0; 64], &slots, 16));
        assert!(matches!(
            Package::open_with(&path, &[TABLE]),
            Err(PkgError::NoTable)
        ));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_first_slot_that_does_not_read_rejects_the_table() {
        let dir = scratch("first-unreadable");
        let slots = [raw_slot(b"a", 0, 3, 1, 1, 0), slot("b", 0, 1, 0)];
        let path = write_package(&dir, &package_bytes(&[0; 64], &slots, 16));
        assert!(matches!(
            Package::open_with(&path, &[TABLE]),
            Err(PkgError::NoTable)
        ));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn open_uses_the_real_table_sizes() {
        let dir = scratch("real-sizes");
        let path = write_package(&dir, &sample_bytes());
        let error = Package::open(&path).err().unwrap();
        assert_eq!(
            error.to_string(),
            "could not locate a valid table of contents (unknown package layout)"
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn opening_a_missing_file_names_it() {
        let dir = scratch("missing");
        let path = dir.join("nothing.kspkg");
        let error = Package::open_with(&path, &[TABLE]).err().unwrap();
        assert!(matches!(error, PkgError::Open { .. }));
        assert!(
            error
                .to_string()
                .starts_with(&format!("could not open {}, ", path.display()))
        );
        fs::remove_dir_all(dir).unwrap();
    }

    // Reading entries.

    #[test]
    fn reads_a_plain_entry_as_stored() {
        let (dir, pkg) = open_sample("read-plain");
        let a = entry(&pkg, "content\\cars\\a.txt");
        assert_eq!(pkg.read_entry_bytes(&a).unwrap(), PLAIN);
        let config = entry(&pkg, "system\\config.ini");
        let mut out = Vec::new();
        pkg.read_entry(&config, &mut out).unwrap();
        assert_eq!(out, CONFIG);
        finish(dir, pkg);
    }

    #[test]
    fn deciphers_a_ciphered_entry_from_its_own_start() {
        let (dir, pkg) = open_sample("read-ciphered");
        let b = entry(&pkg, "content\\cars\\B.bin");
        assert_eq!(pkg.read_entry_bytes(&b).unwrap(), CIPHERED);
        let scene = entry(&pkg, "content\\tracks\\eifel\\eifel.scene");
        assert_eq!(pkg.read_entry_bytes(&scene).unwrap(), SCENE);
        finish(dir, pkg);
    }

    #[test]
    fn the_cipher_phase_carries_across_chunks() {
        let (dir, pkg) = open_sample("chunks");
        let b = entry(&pkg, "content\\cars\\B.bin");
        let a = entry(&pkg, "content\\cars\\a.txt");
        for chunk in [1, 3, 5, 8, 13, 34, 64] {
            let mut out = Vec::new();
            pkg.copy_entry(&b, &mut out, chunk).unwrap();
            assert_eq!(out, CIPHERED, "chunk {chunk}");
            let mut plain = Vec::new();
            pkg.copy_entry(&a, &mut plain, chunk).unwrap();
            assert_eq!(plain, PLAIN, "chunk {chunk}");
        }
        finish(dir, pkg);
    }

    #[test]
    fn a_folder_reads_as_nothing() {
        let (dir, pkg) = open_sample("read-folder");
        let folder = entry(&pkg, "content");
        assert_eq!(pkg.read_entry_bytes(&folder).unwrap(), b"");
        finish(dir, pkg);
    }

    #[test]
    fn an_entry_past_the_end_fails_naming_the_missing_bytes() {
        let (dir, pkg) = open_sample("read-past-end");
        let past = entry(&pkg, "content\\past_end.bin");
        let error = pkg.read_entry_bytes(&past).unwrap_err();
        assert_eq!(
            error.to_string(),
            "content\\past_end.bin runs past the end of the package, 904 of its 1,000 bytes are missing"
        );
        let mut out = Vec::new();
        let error = pkg.copy_entry(&past, &mut out, 7).unwrap_err();
        assert!(matches!(
            error,
            PkgError::PastEnd {
                missing: 904,
                size: 1000,
                ..
            }
        ));
        assert_eq!(out.len(), 96);
        finish(dir, pkg);
    }

    #[test]
    fn an_entry_starting_past_the_end_misses_all_its_bytes() {
        let (dir, pkg) = open_sample("read-beyond");
        let beyond = Entry {
            path: "x".to_owned(),
            flags: 0,
            hash: 0,
            size: 5,
            offset: 20_000,
        };
        let error = pkg.read_entry_bytes(&beyond).unwrap_err();
        assert_eq!(
            error.to_string(),
            "x runs past the end of the package, 5 of its 5 bytes are missing"
        );
        finish(dir, pkg);
    }

    #[test]
    fn finds_an_entry_ignoring_case_and_slash_direction() {
        let (dir, pkg) = open_sample("find");
        assert_eq!(
            pkg.find("content/CARS/A.TXT").unwrap().path,
            "content\\cars\\a.txt"
        );
        assert_eq!(
            pkg.find("Content\\Cars\\b.bin").unwrap().path,
            "content\\cars\\B.bin"
        );
        assert_eq!(pkg.find("CONTENT").unwrap().path, "content");
        assert!(pkg.find("content\\cars").is_none());
        assert!(pkg.find("content\\cars\\a.tx").is_none());
        finish(dir, pkg);
    }

    // Commands.

    #[test]
    fn info_describes_the_sample() {
        let (dir, pkg) = open_sample("info");
        let mut out = Vec::new();
        info(&pkg, "sample.kspkg", &mut out).unwrap();
        assert_eq!(
            text(out),
            "package      : sample.kspkg\n\
             size         : 9,096 bytes (0.0 GiB)\n\
             toc          : last 0 MB, 16 slots, 6 used (5 files, 1 dirs)\n\
             toc start    : 0x1388\n\
             payload      : 1,066 bytes; xor-ciphered files: 2, plain: 3\n\
             sorted by    : hash ascending -> False\n\
             roots        : content (5), system (1)\n"
        );
        finish(dir, pkg);
    }

    /// A package of 3 MiB with a table of 2 MiB, whose slots are sorted by
    /// hash (two of them equal) and whose roots tie.
    fn sorted_bytes() -> Vec<u8> {
        let slots = [
            raw_slot(b"b\\1", 0, 3, 1, 10, 0),
            raw_slot(b"a\\1", XOR, 3, 2, 20, 0),
            raw_slot(b"a\\2", DIR, 3, 2, 0, 0),
            raw_slot(b"c\\1", 0, 3, 3, 1, 0),
            raw_slot(b"c\\2", 0, 3, 4, 2, 0),
            raw_slot(b"c\\3", XOR, 3, 5, 1_000_000, 0),
            raw_slot(b"b", DIR, 1, 6, 0, 0),
        ];
        package_bytes(&vec![0_u8; 1 << 20], &slots, 8192)
    }

    #[test]
    fn info_counts_megabytes_slots_and_tied_roots() {
        let dir = scratch("info-sorted");
        let path = write_package(&dir, &sorted_bytes());
        let pkg = Package::open_with(&path, &[2 << 20]).unwrap();
        let mut out = Vec::new();
        info(&pkg, "sorted.kspkg", &mut out).unwrap();
        assert_eq!(
            text(out),
            "package      : sorted.kspkg\n\
             size         : 3,145,728 bytes (0.0 GiB)\n\
             toc          : last 2 MB, 8,192 slots, 7 used (5 files, 2 dirs)\n\
             toc start    : 0x100000\n\
             payload      : 1,000,033 bytes; xor-ciphered files: 2, plain: 3\n\
             sorted by    : hash ascending -> True\n\
             roots        : c (3), b (2), a (2)\n"
        );
        finish(dir, pkg);
    }

    fn listed(pkg: &Package, filter: Option<&str>, sort: Sort) -> (String, String) {
        let mut out = Vec::new();
        let mut log = Vec::new();
        list(pkg, filter, sort, &mut out, &mut log).unwrap();
        (text(out), text(log))
    }

    const LINE_FOLDER: &str = "D            0              0  content\n";
    const LINE_A: &str = "P           14              5  content\\cars\\a.txt\n";
    const LINE_B: &str = "X           34             21  content\\cars\\B.bin\n";
    const LINE_PAST: &str = "P        1,000          9,000  content\\past_end.bin\n";
    const LINE_SCENE: &str = "X           14             60  content\\tracks\\eifel\\eifel.scene\n";
    const LINE_CONFIG: &str = "P            4             80  system\\config.ini\n";

    #[test]
    fn list_sorts_by_path_ignoring_case() {
        let (dir, pkg) = open_sample("list-path");
        let (out, log) = listed(&pkg, None, Sort::Path);
        let expected = [
            LINE_FOLDER,
            LINE_A,
            LINE_B,
            LINE_PAST,
            LINE_SCENE,
            LINE_CONFIG,
        ]
        .concat();
        assert_eq!(out, expected);
        assert_eq!(log, "6 entries\n");
        finish(dir, pkg);
    }

    #[test]
    fn list_sorts_by_size_largest_first_keeping_table_order_on_ties() {
        let (dir, pkg) = open_sample("list-size");
        let (out, _) = listed(&pkg, None, Sort::Size);
        let expected = [
            LINE_PAST,
            LINE_B,
            LINE_A,
            LINE_SCENE,
            LINE_CONFIG,
            LINE_FOLDER,
        ]
        .concat();
        assert_eq!(out, expected);
        finish(dir, pkg);
    }

    #[test]
    fn list_sorts_by_offset() {
        let (dir, pkg) = open_sample("list-offset");
        let (out, _) = listed(&pkg, None, Sort::Offset);
        let expected = [
            LINE_FOLDER,
            LINE_A,
            LINE_B,
            LINE_SCENE,
            LINE_CONFIG,
            LINE_PAST,
        ]
        .concat();
        assert_eq!(out, expected);
        finish(dir, pkg);
    }

    #[test]
    fn list_filters_with_a_glob() {
        let (dir, pkg) = open_sample("list-filter");
        let (out, log) = listed(&pkg, Some("*EIFEL.scene"), Sort::Path);
        assert_eq!(out, LINE_SCENE);
        assert_eq!(log, "1 entries\n");
        let (out, log) = listed(&pkg, Some("content/cars/*"), Sort::Path);
        assert_eq!(out, [LINE_A, LINE_B].concat());
        assert_eq!(log, "2 entries\n");
        let (out, log) = listed(&pkg, Some("*.nothing"), Sort::Path);
        assert_eq!(out, "");
        assert_eq!(log, "0 entries\n");
        finish(dir, pkg);
    }

    #[test]
    fn list_treats_an_empty_filter_as_none() {
        let (dir, pkg) = open_sample("list-empty-filter");
        let (_, log) = listed(&pkg, Some(""), Sort::Path);
        assert_eq!(log, "6 entries\n");
        finish(dir, pkg);
    }

    /// The package `extract` is tried on: a folder, a plain and a ciphered
    /// file it may write, eight paths that must never be written, and a file
    /// that runs past the end.
    fn hostile_bytes() -> Vec<u8> {
        let mut data = vec![0_u8; 64];
        data[0..4].copy_from_slice(b"good");
        data[8..12].copy_from_slice(b"evil");
        let mut secret = b"secret".to_vec();
        cipher(&mut secret);
        data[13..19].copy_from_slice(&secret);
        let slots = vec![
            slot("content", DIR, 0, 0),
            slot("content\\good.txt", 0, 4, 0),
            slot("content\\sub\\xor.txt", XOR, 6, 13),
            slot("..\\..\\evil.txt", 0, 4, 8),
            slot("C:\\acevo-tools-pkg-evil.txt", 0, 4, 8),
            slot("\\acevo-tools-pkg-evil.txt", 0, 4, 8),
            slot("content\\..\\..\\evil2.txt", 0, 4, 8),
            slot("content/../../evil3.txt", 0, 4, 8),
            slot(".. \\evil4.txt", 0, 4, 8),
            slot("content\\stream:evil.txt", 0, 4, 8),
            slot("content\\con.txt", 0, 4, 8),
            slot("content\\past_end.bin", 0, 100, 4150),
        ];
        package_bytes(&data, &slots, 16)
    }

    fn open_hostile(name: &str) -> (PathBuf, Package, PathBuf) {
        let dir = scratch(name);
        let path = write_package(&dir, &hostile_bytes());
        let pkg = Package::open_with(&path, &[TABLE]).unwrap();
        let out = dir.join("a").join("b").join("out");
        (dir, pkg, out)
    }

    /// Every file under `dir`, relative to it, sorted.
    fn files_under(dir: &Path) -> Vec<String> {
        fn walk(root: &Path, at: &Path, found: &mut Vec<String>) {
            for item in fs::read_dir(at).unwrap() {
                let path = item.unwrap().path();
                if path.is_dir() {
                    walk(root, &path, found);
                } else {
                    let relative = path.strip_prefix(root).unwrap();
                    found.push(relative.to_string_lossy().replace('\\', "/"));
                }
            }
        }
        let mut found = Vec::new();
        walk(dir, dir, &mut found);
        found.sort();
        found
    }

    fn globs(patterns: &[&str]) -> Vec<String> {
        patterns
            .iter()
            .map(|pattern| (*pattern).to_owned())
            .collect()
    }

    #[test]
    fn extract_writes_matching_files_and_refuses_paths_outside_the_folder() {
        let (dir, pkg, out) = open_hostile("extract");
        let mut log = Vec::new();
        let report = extract(&pkg, &globs(&["*.txt"]), &out, true, &mut log).unwrap();
        assert_eq!(
            report,
            ExtractReport {
                extracted: 2,
                refused: 8
            }
        );
        assert_eq!(
            files_under(&dir),
            [
                "a/b/out/content/good.txt",
                "a/b/out/content/sub/xor.txt",
                "content.kspkg",
            ]
        );
        assert_eq!(
            fs::read(out.join("content").join("good.txt")).unwrap(),
            b"good"
        );
        assert_eq!(
            fs::read(out.join("content").join("sub").join("xor.txt")).unwrap(),
            b"secret"
        );
        assert!(!Path::new("C:\\acevo-tools-pkg-evil.txt").exists());
        assert!(!Path::new("\\acevo-tools-pkg-evil.txt").exists());
        let shown = out.display();
        let refused = |path: &str| format!("refused {path}, it would be written outside {shown}\n");
        let expected = [
            "content\\good.txt\n".to_owned(),
            "content\\sub\\xor.txt\n".to_owned(),
            refused("..\\..\\evil.txt"),
            refused("C:\\acevo-tools-pkg-evil.txt"),
            refused("\\acevo-tools-pkg-evil.txt"),
            refused("content\\..\\..\\evil2.txt"),
            refused("content/../../evil3.txt"),
            refused(".. \\evil4.txt"),
            refused("content\\stream:evil.txt"),
            refused("content\\con.txt"),
            format!("extracted 2 file(s) to {shown}\n"),
        ]
        .concat();
        assert_eq!(text(log), expected);
        finish(dir, pkg);
    }

    #[test]
    fn extract_names_nothing_but_the_count_unless_verbose() {
        let (dir, pkg, out) = open_hostile("extract-quiet");
        let mut log = Vec::new();
        let report = extract(
            &pkg,
            &globs(&["*good.txt", "*XOR.TXT"]),
            &out,
            false,
            &mut log,
        )
        .unwrap();
        assert_eq!(
            report,
            ExtractReport {
                extracted: 2,
                refused: 0
            }
        );
        assert_eq!(
            text(log),
            format!("extracted 2 file(s) to {}\n", out.display())
        );
        finish(dir, pkg);
    }

    #[test]
    fn extract_skips_folders() {
        let (dir, pkg, out) = open_hostile("extract-folder");
        let mut log = Vec::new();
        let report = extract(&pkg, &globs(&["content"]), &out, true, &mut log).unwrap();
        assert_eq!(
            report,
            ExtractReport {
                extracted: 0,
                refused: 0
            }
        );
        assert!(!out.exists());
        finish(dir, pkg);
    }

    #[test]
    fn extract_with_nothing_matching_writes_nothing() {
        let (dir, pkg, out) = open_hostile("extract-nothing");
        let mut log = Vec::new();
        let report = extract(&pkg, &globs(&["*.none"]), &out, true, &mut log).unwrap();
        assert_eq!(
            report,
            ExtractReport {
                extracted: 0,
                refused: 0
            }
        );
        assert_eq!(
            text(log),
            format!("extracted 0 file(s) to {}\n", out.display())
        );
        assert!(!out.exists());
        finish(dir, pkg);
    }

    #[test]
    fn extract_removes_a_file_that_runs_past_the_end() {
        let (dir, pkg, out) = open_hostile("extract-past-end");
        let mut log = Vec::new();
        let error = extract(&pkg, &globs(&["*.bin"]), &out, true, &mut log).unwrap_err();
        assert_eq!(
            error.to_string(),
            "content\\past_end.bin runs past the end of the package, 90 of its 100 bytes are missing"
        );
        assert!(!out.join("content").join("past_end.bin").exists());
        assert_eq!(files_under(&dir), ["content.kspkg"]);
        finish(dir, pkg);
    }

    #[test]
    fn the_refusal_error_counts_the_files() {
        assert_eq!(
            PkgError::Refused(3).to_string(),
            "3 file(s) refused for paths outside the output folder"
        );
    }

    #[test]
    fn a_path_inside_the_folder_lands_under_it() {
        let root = Path::new("out");
        assert_eq!(
            target_inside(root, "content\\a\\b.txt"),
            Some(root.join("content").join("a").join("b.txt"))
        );
        assert_eq!(
            target_inside(root, "content/a.txt"),
            Some(root.join("content").join("a.txt"))
        );
        assert_eq!(
            target_inside(root, "a.b\\c..d"),
            Some(root.join("a.b").join("c..d"))
        );
        assert_eq!(
            target_inside(root, "x\\auxiliary.bin"),
            Some(root.join("x").join("auxiliary.bin"))
        );
        for allowed in [
            "console.txt",
            "com10",
            "nullable",
            "lpt",
            "conin",
            "nul_x.txt",
        ] {
            assert_eq!(
                target_inside(root, allowed),
                Some(root.join(allowed)),
                "{allowed}"
            );
        }
    }

    /// Prints `info`, `list -f *eifel.scene`, `verify` and `stats` of the real
    /// package for a comparison with `kspkg.py`, and checks that `extract`
    /// would refuse none of its files. It reads only the table.
    #[test]
    #[ignore = "reads content.kspkg in the folder ACEVO_GAME_DIR names"]
    fn the_real_package() {
        let game = std::env::var_os("ACEVO_GAME_DIR").unwrap();
        let path = Path::new(&game).join("content.kspkg");
        let pkg = Package::open(&path).unwrap();
        let mut stdout = io::stdout().lock();
        let mut stderr = io::stderr().lock();
        warn_unreadable(&pkg, &mut stderr).unwrap();
        info(&pkg, &path.display().to_string(), &mut stdout).unwrap();
        writeln!(stdout, "----- list -f *eifel.scene").unwrap();
        list(
            &pkg,
            Some("*eifel.scene"),
            Sort::Path,
            &mut stdout,
            &mut stderr,
        )
        .unwrap();
        writeln!(stdout, "----- verify").unwrap();
        verify(&pkg, &mut stdout).unwrap();
        writeln!(stdout, "----- stats").unwrap();
        stats(&pkg, &mut stdout).unwrap();
        let refused: Vec<&str> = pkg
            .entries()
            .iter()
            .filter(|entry| !entry.is_dir())
            .filter(|entry| target_inside(Path::new("out"), &entry.path).is_none())
            .map(|entry| entry.path.as_str())
            .collect();
        assert_eq!(refused, Vec::<&str>::new());
    }

    #[test]
    fn a_path_that_climbs_or_names_a_root_is_refused() {
        let root = Path::new("out");
        for refused in [
            "..",
            "..\\x",
            "../x",
            "content\\..\\..\\x",
            "x\\..",
            ".\\x",
            "x\\.\\y",
            "...\\x",
            ".. \\x",
            ". .\\x",
            " \\x",
            "C:\\x",
            "C:x",
            "x\\y:z",
            "\\x",
            "/x",
            "\\\\server\\share\\x",
            "x\\\\y",
            "x\\",
        ] {
            assert_eq!(target_inside(root, refused), None, "{refused}");
        }
    }

    #[test]
    fn a_path_naming_a_windows_device_is_refused() {
        let root = Path::new("out");
        for refused in [
            "con",
            "CON.txt",
            "x\\nul",
            "Aux .log",
            "prn",
            "com1",
            "COM9.txt",
            "lpt1",
            "LPT9.txt",
            "com0",
            "lpt0",
            "conin$",
            "CONOUT$",
            "com\u{b9}",
            "lpt\u{b3}.x",
        ] {
            assert_eq!(target_inside(root, refused), None, "{refused}");
        }
    }

    #[test]
    fn cat_writes_the_decoded_bytes_of_a_path() {
        let (dir, pkg) = open_sample("cat");
        let mut out = Vec::new();
        cat(&pkg, "CONTENT/cars/b.BIN", &mut out).unwrap();
        assert_eq!(out, CIPHERED);
        let mut out = Vec::new();
        cat(&pkg, "content\\cars\\a.txt", &mut out).unwrap();
        assert_eq!(out, PLAIN);
        finish(dir, pkg);
    }

    #[test]
    fn cat_of_a_missing_path_is_an_error() {
        let (dir, pkg) = open_sample("cat-missing");
        let mut out = Vec::new();
        let error = cat(&pkg, "content/cars", &mut out).unwrap_err();
        assert_eq!(error.to_string(), "not found: content/cars");
        assert_eq!(out, b"");
        finish(dir, pkg);
    }

    #[test]
    fn cat_of_an_entry_past_the_end_is_an_error() {
        let (dir, pkg) = open_sample("cat-past-end");
        let mut out = Vec::new();
        let error = cat(&pkg, "content\\past_end.bin", &mut out).unwrap_err();
        assert!(matches!(error, PkgError::PastEnd { missing: 904, .. }));
        finish(dir, pkg);
    }

    #[test]
    fn verify_finds_no_mismatch_in_the_sample() {
        let (dir, pkg) = open_sample("verify");
        let mut out = Vec::new();
        verify(&pkg, &mut out).unwrap();
        assert_eq!(text(out), "6 entries, 0 hash mismatches\n");
        finish(dir, pkg);
    }

    #[test]
    fn verify_names_the_first_twenty_mismatches() {
        let dir = scratch("verify-bad");
        let mut slots = vec![slot("content", DIR, 0, 0), raw_slot(b"a", 0, 1, 1, 0, 0)];
        for at in 0..21 {
            let path = format!("bad\\{at}");
            let length = u16::try_from(path.len()).unwrap();
            slots.push(raw_slot(path.as_bytes(), 0, length, 0, 0, 0));
        }
        slots.push(slot("good", 0, 0, 0));
        let path = write_package(&dir, &package_bytes(&[0; 64], &slots, 32));
        let pkg = Package::open_with(&path, &[32 * 256]).unwrap();
        let mut out = Vec::new();
        verify(&pkg, &mut out).unwrap();
        let out = text(out);
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines.len(), 21);
        assert_eq!(lines[0], "24 entries, 22 hash mismatches");
        assert_eq!(lines[1], "   a 0x1 0x89be207b544f1e4");
        assert_eq!(
            lines[2],
            format!("   bad\\0 0x0 {:#x}", fnv1a64_utf16("bad\\0"))
        );
        assert_eq!(
            lines[20],
            format!("   bad\\18 0x0 {:#x}", fnv1a64_utf16("bad\\18"))
        );
        finish(dir, pkg);
    }

    /// A package for `stats`, its sizes large enough to show in megabytes.
    fn stats_bytes() -> Vec<u8> {
        let slots = [
            slot("content", DIR, 0, 0),
            slot("a\\x.tex", 0, 3 << 20, 0),
            slot("a\\y.TEX", XOR, 3 << 19, 0),
            slot("a\\noext", 0, 1 << 19, 0),
            slot("a\\b.c\\file", 0, 0, 0),
            slot("a\\.hidden", XOR, 10 << 20, 0),
            slot("a\\trail.", 0, 100, 0),
        ];
        package_bytes(&[0; 64], &slots, 16)
    }

    #[test]
    fn stats_sums_by_extension_largest_first() {
        let dir = scratch("stats");
        let path = write_package(&dir, &stats_bytes());
        let pkg = Package::open_with(&path, &[TABLE]).unwrap();
        let mut out = Vec::new();
        stats(&pkg, &mut out).unwrap();
        assert_eq!(
            text(out),
            "ext                            plain#     xor#   plain MB     xor MB\n\
             hidden                              0        1        0.0       10.0\n\
             tex                                 1        1        3.0        1.5\n\
             <none>                              2        0        0.5        0.0\n                                    1        0        0.0        0.0\n"
        );
        finish(dir, pkg);
    }

    #[test]
    fn stats_keeps_table_order_between_equal_totals() {
        let (dir, pkg) = open_sample("stats-sample");
        let mut out = Vec::new();
        stats(&pkg, &mut out).unwrap();
        let out = text(out);
        let names: Vec<&str> = out
            .lines()
            .skip(1)
            .map(|line| line.split(' ').next().unwrap())
            .collect();
        assert_eq!(names, ["bin", "txt", "scene", "ini"]);
        finish(dir, pkg);
    }

    // Number formatting.

    #[test]
    fn thousands_groups_digits_by_three() {
        assert_eq!(thousands(0_u64), "0");
        assert_eq!(thousands(7_u64), "7");
        assert_eq!(thousands(999_u64), "999");
        assert_eq!(thousands(1000_u64), "1,000");
        assert_eq!(thousands(12_345_u64), "12,345");
        assert_eq!(thousands(123_456_u64), "123,456");
        assert_eq!(thousands(1_234_567_usize), "1,234,567");
        assert_eq!(thousands(u64::MAX), "18,446,744,073,709,551,615");
    }

    #[test]
    fn one_decimal_rounds_like_python() {
        let gib = 1_u128 << 30;
        assert_eq!(one_decimal(0, 30), "0.0");
        assert_eq!(one_decimal(9096, 30), "0.0");
        assert_eq!(one_decimal(gib, 30), "1.0");
        assert_eq!(one_decimal(gib / 4, 30), "0.2");
        assert_eq!(one_decimal(gib * 3 / 4, 30), "0.8");
        assert_eq!(one_decimal(gib * 5 / 4, 30), "1.2");
        assert_eq!(one_decimal(gib * 7 / 4, 30), "1.8");
        assert_eq!(one_decimal(128_849_019, 30), "0.1");
        assert_eq!(one_decimal(171_798_692, 30), "0.2");
        assert_eq!(one_decimal(13_249_974_108, 30), "12.3");
        assert_eq!(one_decimal(3 << 19, 20), "1.5");
        assert_eq!(one_decimal(10 << 20, 20), "10.0");
    }
}
