//! The file the finished shaders are kept in. It stands in the player's own
//! folder and may be cut off or changed by anything, so it has a checksum over
//! all of it, and nothing in it is used before that fits.

use std::fs::{self, OpenOptions};
use std::io::{self, ErrorKind, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;

use acevo_core::package::fnv1a64;

use super::names::Names;

/// The file, and the one that is written before it takes its place.
const FILE: &str = "finished-shaders.bin";
const BESIDE: &str = "finished-shaders.new";

/// How each file starts. The last byte counts the ways it was laid out.
const HEAD: [u8; 8] = *b"ACEshad1";

/// The bytes of a name with how many share it.
const ENTRY: usize = 12;

/// The largest one read, several times what the most shaders take.
const LARGEST: u64 = 1 << 29;

/// What was kept, the names and the library Direct3D wrote.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Kept {
    pub names: Names,
    pub library: Vec<u8>,
}

/// Why a file is not used, so that it starts over.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    #[error("it is broken or cut off")]
    Broken,
    #[error("it is of another version of the game")]
    OtherGame,
    #[error("it is full")]
    Full,
}

/// Lays out the file for the game's build of this stamp.
pub fn pack(stamp: u32, kept: &Kept) -> Vec<u8> {
    let names = kept.names.all();
    let many = u64::try_from(names.len()).unwrap_or(u64::MAX);
    let mut body = Vec::with_capacity(kept.library.len() + names.len() * 12 + 12);
    body.extend(stamp.to_le_bytes());
    body.extend(many.to_le_bytes());
    for (name, sharing) in names {
        body.extend(name.to_le_bytes());
        body.extend(sharing.to_le_bytes());
    }
    body.extend(&kept.library);
    [
        &HEAD[..],
        &fnv1a64(body.iter().copied()).to_le_bytes(),
        &body,
    ]
    .concat()
}

/// Reads what `pack` laid out for the same build of the game.
pub fn unpack(stamp: u32, bytes: &[u8]) -> Result<Kept, Refusal> {
    let body = body(bytes).ok_or(Refusal::Broken)?;
    let (own, many, rest) = start(body).ok_or(Refusal::Broken)?;
    if own != stamp {
        return Err(Refusal::OtherGame);
    }
    let length = many.checked_mul(ENTRY).ok_or(Refusal::Broken)?;
    let (entries, library) = rest.split_at_checked(length).ok_or(Refusal::Broken)?;
    let mut names = Names::new();
    for entry in entries.as_chunks::<ENTRY>().0 {
        let (name, sharing) = entry.split_first_chunk().ok_or(Refusal::Broken)?;
        let sharing = sharing.first_chunk().ok_or(Refusal::Broken)?;
        names.add_all(u64::from_le_bytes(*name), u32::from_le_bytes(*sharing));
    }
    if names.is_full() {
        return Err(Refusal::Full);
    }
    Ok(Kept {
        names,
        library: library.to_vec(),
    })
}

/// What stands behind the head and the checksum, where both fit.
fn body(bytes: &[u8]) -> Option<&[u8]> {
    let (sum, body) = bytes.strip_prefix(&HEAD)?.split_first_chunk()?;
    (u64::from_le_bytes(*sum) == fnv1a64(body.iter().copied())).then_some(body)
}

/// The build's stamp and the number of names, with what stands behind them.
fn start(body: &[u8]) -> Option<(u32, usize, &[u8])> {
    let (stamp, rest) = body.split_first_chunk()?;
    let (many, rest) = rest.split_first_chunk()?;
    let many = usize::try_from(u64::from_le_bytes(*many)).ok()?;
    Some((u32::from_le_bytes(*stamp), many, rest))
}

/// The file's bytes in this folder, or nothing where there is none yet.
pub fn read(folder: &Path) -> io::Result<Option<Vec<u8>>> {
    let file = folder.join(FILE);
    match fs::metadata(&file) {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
        Ok(about) if is_too_large(about.len()) => Err(ErrorKind::FileTooLarge.into()),
        Ok(_) => fs::read(&file).map(Some),
    }
}

fn is_too_large(bytes: u64) -> bool {
    bytes > LARGEST
}

/// Writes the file beside the one that is there and puts it in its place. Where
/// another copy of the game is at it right now that is an error.
pub fn write(folder: &Path, bytes: &[u8]) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    let beside = folder.join(BESIDE);
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .share_mode(0)
        .open(&beside)?;
    file.write_all(bytes)?;
    drop(file);
    fs::rename(&beside, folder.join(FILE))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn kept() -> Kept {
        let mut names = Names::new();
        names.add(7);
        names.add_all(u64::MAX, 3);
        Kept {
            names,
            library: vec![1, 2, 3],
        }
    }

    #[test]
    fn what_is_kept_comes_back() {
        for kept in [kept(), Kept::default()] {
            let bytes = pack(5, &kept);
            assert_eq!(unpack(5, &bytes), Ok(kept));
        }
    }

    #[test]
    fn a_file_with_one_wrong_bit_or_cut_off_is_broken() {
        let bytes = pack(5, &kept());
        for at in 0..bytes.len() {
            assert_eq!(unpack(5, &bytes[..at]), Err(Refusal::Broken), "to {at}");
            let mut wrong = bytes.clone();
            wrong[at] ^= 1;
            assert_eq!(unpack(5, &wrong), Err(Refusal::Broken), "at {at}");
        }
        assert_eq!(
            unpack(5, &[&bytes[..], &[0]].concat()),
            Err(Refusal::Broken)
        );
    }

    /// The checksum fits, and what it stands over cannot be.
    #[test]
    fn a_file_that_names_more_than_it_has_is_broken() {
        for many in [1, u64::MAX, u64::MAX / 12 + 1] {
            let body = [&5_u32.to_le_bytes()[..], &many.to_le_bytes(), &[0; 11]].concat();
            let sum = fnv1a64(body.iter().copied()).to_le_bytes();
            let bytes = [&HEAD[..], &sum, &body].concat();
            assert_eq!(unpack(5, &bytes), Err(Refusal::Broken), "{many}");
        }
    }

    #[test]
    fn a_file_of_another_build_of_the_game_is_not_used() {
        assert_eq!(unpack(6, &pack(5, &kept())), Err(Refusal::OtherGame));
    }

    #[test]
    fn a_full_file_starts_over() {
        let mut full = kept();
        for name in 100..4_096 {
            full.names.add(name);
        }
        assert_eq!(full.names.count(), 4_000);
        assert_eq!(unpack(5, &pack(5, &full)), Err(Refusal::Full));
        // names that share more than there can be
        let mut many = kept();
        many.names.add_all(9, u32::MAX);
        assert_eq!(unpack(5, &pack(5, &many)), Err(Refusal::Full));
    }

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Folder {
            let folder = std::env::temp_dir().join(format!("acevo-kept-shaders-{name}"));
            if folder.exists() {
                fs::remove_dir_all(&folder).unwrap();
            }
            Folder(folder)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    #[test]
    fn a_file_takes_the_place_of_the_one_before() {
        let folder = Folder::new("place");
        assert_eq!(read(&folder.0).unwrap(), None);
        write(&folder.0, &[1, 2, 3]).unwrap();
        assert_eq!(read(&folder.0).unwrap(), Some(vec![1, 2, 3]));
        write(&folder.0, &[4]).unwrap();
        assert_eq!(read(&folder.0).unwrap(), Some(vec![4]));
        // and nothing else stays behind
        assert_eq!(fs::read_dir(&folder.0).unwrap().count(), 1);
    }

    #[test]
    fn two_copies_of_the_game_do_not_write_at_once() {
        let folder = Folder::new("two");
        write(&folder.0, &[1]).unwrap();
        let other = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .share_mode(0)
            .open(folder.0.join(BESIDE))
            .unwrap();
        assert!(write(&folder.0, &[2]).is_err());
        drop(other);
        assert_eq!(read(&folder.0).unwrap(), Some(vec![1]));
    }

    #[test]
    fn a_file_that_cannot_be_read_or_is_far_too_large_is_an_error() {
        let folder = Folder::new("unread");
        let file = folder.0.join(FILE);
        fs::create_dir_all(&file).unwrap();
        assert!(read(&folder.0).is_err());
        fs::remove_dir(&file).unwrap();
        let sized = |bytes| {
            let file = fs::File::create(&file).unwrap();
            // the room is set aside and nothing is written into it
            file.set_len(bytes).unwrap();
        };
        sized((1 << 29) + 1);
        assert!(read(&folder.0).is_err());
        // a folder no Windows can have is more than a file that is not there
        assert!(read(Path::new("no\0folder")).is_err());
    }

    #[test]
    fn a_file_of_half_a_gigabyte_is_the_largest_one_read() {
        assert!(!is_too_large(1 << 29));
        assert!(is_too_large((1 << 29) + 1));
    }
}
