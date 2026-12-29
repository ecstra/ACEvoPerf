//! Which version of the game the mod runs in, read from the link time stamp
//! in the exe's header.

use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

/// A version of the game the mod has been read against. Whatever holds an
/// address in the game answers for each of them, so a new one here fails the
/// build at every place that has to be looked at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Version {
    V0_10_1,
    V0_10_2,
}

impl Version {
    pub const ALL: [Version; 2] = [Version::V0_10_1, Version::V0_10_2];

    /// The version whose exe has this time stamp, where the mod knows it.
    pub fn of(stamp: u32) -> Option<Version> {
        Version::ALL
            .into_iter()
            .find(|version| version.stamp() == stamp)
    }

    /// The link time stamp of its exe.
    pub fn stamp(self) -> u32 {
        match self {
            Version::V0_10_1 => 0x6B1B_DFE2,
            Version::V0_10_2 => 0x6B22_C5E3,
        }
    }

    /// Its name, as the exe writes it.
    pub fn name(self) -> &'static str {
        match self {
            Version::V0_10_1 => "0.10.1+release.112",
            Version::V0_10_2 => "0.10.2+release.122",
        }
    }
}

/// Why a header held no time stamp.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum HeaderError {
    #[error("the header ends before its time stamp")]
    TooShort,
    #[error("the file does not start with MZ")]
    NotMz,
    #[error("there is no PE signature where the DOS header points")]
    NotPe,
}

/// Why the exe's time stamp could not be read.
#[derive(Debug, thiserror::Error)]
pub enum StampError {
    #[error("could not read the exe, {0}")]
    Read(#[from] io::Error),
    #[error(transparent)]
    Header(#[from] HeaderError),
}

/// Where the DOS header keeps the offset of the PE header.
const PE_OFFSET_AT: usize = 0x3C;

/// How far into the exe its headers are read, which covers the PE header of
/// any exe a linker writes.
const HEADER_BYTES: u64 = 4096;

/// The COFF header's time stamp, eight bytes after the `PE\0\0` signature.
pub fn stamp_from_header(bytes: &[u8]) -> Result<u32, HeaderError> {
    if bytes.get(..2).ok_or(HeaderError::TooShort)? != b"MZ" {
        return Err(HeaderError::NotMz);
    }
    let offset = read_u32(bytes, PE_OFFSET_AT).ok_or(HeaderError::TooShort)?;
    let offset = usize::try_from(offset).ok().ok_or(HeaderError::TooShort)?;
    let signature_end = offset.checked_add(4).ok_or(HeaderError::TooShort)?;
    if bytes
        .get(offset..signature_end)
        .ok_or(HeaderError::TooShort)?
        != b"PE\0\0"
    {
        return Err(HeaderError::NotPe);
    }
    let stamp_at = offset.checked_add(8).ok_or(HeaderError::TooShort)?;
    read_u32(bytes, stamp_at).ok_or(HeaderError::TooShort)
}

/// The time stamp of the exe at `path`.
pub fn read_exe_stamp(path: &Path) -> Result<u32, StampError> {
    let mut header = Vec::new();
    File::open(path)?
        .take(HEADER_BYTES)
        .read_to_end(&mut header)?;
    Ok(stamp_from_header(&header)?)
}

/// The little endian `u32` at `at`, where the bytes reach that far.
fn read_u32(bytes: &[u8], at: usize) -> Option<u32> {
    let end = at.checked_add(4)?;
    let word: [u8; 4] = bytes.get(at..end)?.try_into().ok()?;
    Some(u32::from_le_bytes(word))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The smallest header the reader accepts: `MZ`, the offset of the PE
    /// header at 0x3C, the `PE\0\0` signature there, and the COFF header's
    /// time stamp eight bytes after the signature.
    fn header(pe_offset: u32, signature: &[u8], stamp: u32) -> Vec<u8> {
        let mut bytes = vec![0_u8; 0x100];
        bytes[0..2].copy_from_slice(b"MZ");
        bytes[0x3C..0x40].copy_from_slice(&pe_offset.to_le_bytes());
        let at = pe_offset as usize;
        bytes[at..at + 4].copy_from_slice(signature);
        bytes[at + 8..at + 12].copy_from_slice(&stamp.to_le_bytes());
        bytes
    }

    #[test]
    fn reads_the_stamp_from_a_pe_header() {
        let bytes = header(0x80, b"PE\0\0", 0x6B1B_DFE2);
        assert_eq!(stamp_from_header(&bytes), Ok(0x6B1B_DFE2));
    }

    #[test]
    fn refuses_a_file_too_short_for_the_dos_header() {
        assert_eq!(stamp_from_header(b"MZ"), Err(HeaderError::TooShort));
    }

    #[test]
    fn refuses_a_file_without_mz() {
        let mut bytes = header(0x80, b"PE\0\0", 1);
        bytes[0] = b'X';
        assert_eq!(stamp_from_header(&bytes), Err(HeaderError::NotMz));
    }

    #[test]
    fn refuses_a_header_without_the_pe_signature() {
        let bytes = header(0x80, b"NE\0\0", 1);
        assert_eq!(stamp_from_header(&bytes), Err(HeaderError::NotPe));
    }

    #[test]
    fn refuses_a_pe_offset_past_the_end() {
        let mut bytes = header(0x80, b"PE\0\0", 1);
        bytes[0x3C..0x40].copy_from_slice(&0xFE_u32.to_le_bytes());
        assert_eq!(stamp_from_header(&bytes), Err(HeaderError::TooShort));
    }

    #[test]
    fn reads_the_stamp_from_an_exe_on_disk() {
        let path = std::env::temp_dir().join("acevoperf-reads-the-stamp.exe");
        std::fs::write(&path, header(0x80, b"PE\0\0", 0x1234_5678)).unwrap();
        let stamp = read_exe_stamp(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert_eq!(stamp, 0x1234_5678);
    }

    /// The name the exe with this stamp goes by.
    fn name_of(stamp: u32) -> Option<&'static str> {
        Version::of(stamp).map(Version::name)
    }

    #[test]
    fn knows_0_10_1() {
        assert_eq!(name_of(0x6B1B_DFE2), Some("0.10.1+release.112"));
    }

    #[test]
    fn knows_0_10_2() {
        assert_eq!(name_of(0x6B22_C5E3), Some("0.10.2+release.122"));
    }

    #[test]
    fn does_not_know_another_stamp() {
        assert_eq!(Version::of(0x6A9E_C72A), None);
    }

    #[test]
    fn every_version_is_found_by_its_own_stamp() {
        for version in Version::ALL {
            assert_eq!(Version::of(version.stamp()), Some(version));
        }
    }
}
