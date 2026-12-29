//! Holds two passes of one replay against each other, as the testbench of a
//! development build wrote them, the speed, the texture memory and the
//! pictures. A second pass of the old version says how much of it differs by
//! itself.

pub mod look;
pub mod pass;
pub mod places;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{self, Write};
use std::num::NonZero;
use std::path::{Path, PathBuf};
use std::thread;

use base::bmp::{self, BmpError, Picture};

use crate::figures::{Speed, middle, share_under, sorted};
use crate::session::SessionError;
use crate::session::around::{self, Surroundings};
use look::Look;
use pass::{Frame, PassError, view_at};
use places::{Allowance, PLACE, Place};

/// The files of a pass in its folder, which lies in its launch's session
/// folder.
const FRAMES: &str = "frames.csv";
const PICTURE_FRAMES: &str = "pictures.csv";
const PICTURES: &str = "pictures";

/// How many of the places and pictures that changed the most are named.
const NAMED: usize = 10;

/// How far the camera of two passes may lie apart where their pictures are
/// compared, in metres and degrees. More moves the whole picture.
const SAME_CAMERA: (f64, f64) = (0.05, 0.3);

/// How far the clocks of two passes may lie apart, as a share.
const SAME_CLOCK: f64 = 0.03;

/// Why two passes could not be compared.
#[derive(Debug, thiserror::Error)]
pub enum ReplayError {
    #[error("could not read {}: {source}", .path.display())]
    Read { path: PathBuf, source: io::Error },
    #[error("could not write {}: {source}", .path.display())]
    WritePicture { path: PathBuf, source: io::Error },
    #[error("{}: {source}", .path.display())]
    Pass { path: PathBuf, source: PassError },
    #[error("{}: {source}", .path.display())]
    Picture { path: PathBuf, source: BmpError },
    #[error("{} holds no frame of a replay", .0.display())]
    Empty(PathBuf),
    #[error(transparent)]
    Session(#[from] SessionError),
    #[error("a thread that compares pictures went down")]
    Thread,
    #[error("could not write the comparison: {0}")]
    Write(#[from] io::Error),
}

/// One pass, read from its folder.
struct Pass {
    frames: Vec<Frame>,
    whole: Speed,
    under_80: f64,
    around: Surroundings,
    pictures: Option<Pictures>,
}

/// The pictures of a pass by the millisecond of the replay they show, and
/// the frames of the run they were taken in.
struct Pictures {
    frames: Vec<Frame>,
    files: BTreeMap<u64, PathBuf>,
}

/// Holds the pass in `new` against the one in `old`, with `again`, a second
/// pass of the old version, for what differs by itself. The pictures that
/// changed the most go into `beside`, old and new side by side.
pub fn run(
    old: &Path,
    again: Option<&Path>,
    new: &Path,
    beside: &Path,
    out: &mut dyn Write,
) -> Result<(), ReplayError> {
    let old = Pass::read(old)?;
    let again = again.map(Pass::read).transpose()?;
    let new = Pass::read(new)?;
    let passes: Vec<&Pass> = [Some(&old), again.as_ref(), Some(&new)]
        .into_iter()
        .flatten()
        .collect();
    write_figures(&passes, out)?;
    if again.is_none() {
        writeln!(
            out,
            "no second pass of the old version, so nothing says how much differs by itself"
        )?;
    }
    write_places(&old, again.as_ref(), &new, out)?;
    write_pictures(&old, again.as_ref(), &new, beside, out)
}

impl Pass {
    fn read(folder: &Path) -> Result<Pass, ReplayError> {
        let frames = read_frames(&folder.join(FRAMES))?;
        let empty = || ReplayError::Empty(folder.to_owned());
        let ms: Vec<f64> = frames.iter().filter_map(|frame| frame.ms).collect();
        let whole = Speed::of(ms.iter().copied()).ok_or_else(empty)?;
        let (first, last) = frames.first().zip(frames.last()).ok_or_else(empty)?;
        let session = folder.parent().unwrap_or(folder);
        let ahead = first.ms.unwrap_or_default() / 1000.0;
        let around = around::between(session, first.counter, ahead, last.counter)?;
        Ok(Pass {
            whole,
            under_80: share_under(80.0, &ms),
            around,
            pictures: Pictures::read(folder)?,
            frames,
        })
    }
}

impl Pictures {
    /// Reads which pictures a pass has, none where it was stopped before
    /// them.
    fn read(folder: &Path) -> Result<Option<Pictures>, ReplayError> {
        let frames = match read_frames(&folder.join(PICTURE_FRAMES)) {
            Ok(frames) => frames,
            Err(ReplayError::Read { source, .. }) if source.kind() == io::ErrorKind::NotFound => {
                return Ok(None);
            }
            Err(error) => return Err(error),
        };
        let folder = folder.join(PICTURES);
        let unreadable = |source| ReplayError::Read {
            path: folder.clone(),
            source,
        };
        let mut files = BTreeMap::new();
        for entry in fs::read_dir(&folder).map_err(unreadable)? {
            let path = entry.map_err(unreadable)?.path();
            let number = path
                .file_stem()
                .and_then(|stem| stem.to_str()?.parse().ok());
            if let Some(number) = number {
                files.insert(number, path);
            }
        }
        Ok(Some(Pictures { frames, files }))
    }

    /// Whether the cameras of both passes saw the picture of this
    /// millisecond from the same place.
    fn same_camera(&self, other: &Pictures, number: u64) -> bool {
        let (metres, degrees) = SAME_CAMERA;
        let at = second(number);
        view_at(&self.frames, at)
            .zip(view_at(&other.frames, at))
            .is_some_and(|(one, other)| one.is_near(&other, metres, degrees))
    }
}

/// The second of the replay a picture of this number shows.
#[expect(
    clippy::cast_precision_loss,
    reason = "a replay is 1,000 s long at most"
)]
fn second(number: u64) -> f64 {
    number as f64 / 1000.0
}

fn read_frames(path: &Path) -> Result<Vec<Frame>, ReplayError> {
    let text = fs::read_to_string(path).map_err(|source| ReplayError::Read {
        path: path.to_owned(),
        source,
    })?;
    pass::read(&text).map_err(|source| ReplayError::Pass {
        path: path.to_owned(),
        source,
    })
}

/// The passes' figures beside each other, and whether they ran alike.
fn write_figures(passes: &[&Pass], out: &mut dyn Write) -> Result<(), ReplayError> {
    let names: &[&str] = match passes.len() {
        3 => &["old", "old again", "new"],
        _ => &["old", "new"],
    };
    write_line("", names.iter().map(|&name| name.to_owned()), out)?;
    let whole = |figure: fn(&Pass) -> String| passes.iter().map(move |pass| figure(pass));
    write_line(
        "frame rate in the middle",
        whole(|pass| format!("{:.1}", pass.whole.middle)),
        out,
    )?;
    write_line(
        "frames a second",
        whole(|pass| format!("{:.1}", pass.whole.average)),
        out,
    )?;
    write_line(
        "1 percent low",
        whole(|pass| format!("{:.1}", pass.whole.low)),
        out,
    )?;
    write_line(
        "frames under 80 a second, %",
        whole(|pass| format!("{:.0}", pass.under_80 * 100.0)),
        out,
    )?;
    write_line(
        "longest frame, ms",
        whole(|pass| format!("{:.0}", pass.whole.longest_ms)),
        out,
    )?;
    let around = |figure: fn(&Surroundings) -> Option<u64>| {
        passes.iter().map(move |pass| {
            figure(&pass.around).map_or_else(|| "-".to_owned(), |figure| figure.to_string())
        })
    };
    write_line(
        "texture memory in use, MB",
        around(|around| around.used_mb),
        out,
    )?;
    write_line(
        "texture memory there is, MB",
        around(|around| around.total_mb),
        out,
    )?;
    write_line(
        "waits for texture memory",
        around(|around| around.waits),
        out,
    )?;
    let clock = |around: &Surroundings| Some(around.card?.clock);
    write_line("card clock, MHz", around(clock), out)?;
    let heat = |pass: &&Pass| Some(pass.around.card?.heat);
    write_line(
        "card heat, C",
        passes
            .iter()
            .map(|pass| heat(pass).map_or_else(|| "-".to_owned(), |heat| format!("{heat:.0}"))),
        out,
    )?;
    if let Some(pools) = unlike(passes, 0.0, |around| around.total_mb) {
        writeln!(
            out,
            "the passes are not held fairly, the game gave them {pools} MB of texture memory"
        )?;
    }
    if let Some(clocks) = unlike(passes, SAME_CLOCK, clock) {
        writeln!(
            out,
            "the passes are not held fairly, the card ran at {clocks} MHz"
        )?;
    }
    Ok(())
}

fn write_line(
    name: &str,
    figures: impl Iterator<Item = String>,
    out: &mut dyn Write,
) -> io::Result<()> {
    write!(out, "{name:<28}")?;
    for figure in figures {
        write!(out, "{figure:>11}")?;
    }
    writeln!(out)
}

/// A figure of every pass, where two lie further apart than `share` of the
/// highest.
fn unlike(
    passes: &[&Pass],
    share: f64,
    figure: fn(&Surroundings) -> Option<u64>,
) -> Option<String> {
    let figures: Vec<u32> = passes
        .iter()
        .filter_map(|pass| u32::try_from(figure(&pass.around)?).ok())
        .collect();
    let (low, high) = figures.iter().min().zip(figures.iter().max())?;
    let apart = f64::from(high.abs_diff(*low));
    let all: Vec<String> = figures.iter().map(ToString::to_string).collect();
    (apart > share * f64::from(*high)).then(|| all.join(" and "))
}

/// The places that got slower and faster by more than they do by themselves.
fn write_places(
    old: &Pass,
    again: Option<&Pass>,
    new: &Pass,
    out: &mut dyn Write,
) -> Result<(), ReplayError> {
    let again = again.map(|again| again.frames.as_slice());
    let speed = places::compare(&old.frames, again, &new.frames);
    writeln!(
        out,
        "{} places of {PLACE:.0} s compared, {} left out, by itself one differs by up to {:.1} ms",
        speed.compared, speed.left_out, speed.by_itself
    )?;
    for (what, places) in [("slower", &speed.slower), ("faster", &speed.faster)] {
        writeln!(out, "{what} at {}", counted(places.len(), "place"))?;
        for place in places.iter().take(NAMED) {
            let Place {
                start,
                old_ms,
                new_ms,
            } = place;
            writeln!(
                out,
                "  {}, {old_ms:.1} ms, now {new_ms:.1} ms",
                minutes(*start)
            )?;
        }
    }
    Ok(())
}

/// The pictures that differ by more than they do by themselves, the ones
/// that changed the most put side by side.
fn write_pictures(
    old: &Pass,
    again: Option<&Pass>,
    new: &Pass,
    beside: &Path,
    out: &mut dyn Write,
) -> Result<(), ReplayError> {
    let looks = |other: &Pass| match old.pictures.as_ref().zip(other.pictures.as_ref()) {
        Some((old, other)) => compare_pictures(old, other),
        None => Ok((BTreeMap::new(), 0)),
    };
    let shares = |looks: BTreeMap<u64, Seen>| {
        let shares = looks.into_iter().map(|(number, seen)| (number, seen.share));
        shares.collect::<BTreeMap<u64, f64>>()
    };
    let allowance = match again {
        Some(again) => Allowance::new(shares(looks(again)?.0)),
        None => Allowance::default(),
    };
    let (looks, left_out) = looks(new)?;
    writeln!(
        out,
        "{} compared, {left_out} left out, by itself up to {:.1} % of one differs",
        counted(looks.len(), "picture"),
        allowance.usual * 100.0
    )?;
    let apart = sorted(looks.values().map(|seen| seen.apart));
    if let Some(furthest) = apart.last() {
        writeln!(
            out,
            "the brightness of a place lies {:.2} of 255 apart in the picture in the middle, {furthest:.2} in the furthest",
            middle(&apart)
        )?;
    }
    let mut changed: Vec<(u64, f64)> = shares(looks)
        .into_iter()
        .filter(|&(number, share)| share > allowance.of(number))
        .collect();
    changed.sort_by(|(_, one), (_, other)| other.total_cmp(one));
    writeln!(out, "changed in {}", counted(changed.len(), "picture"))?;
    let (Some(old), Some(new)) = (&old.pictures, &new.pictures) else {
        return Ok(());
    };
    for (number, share) in changed.into_iter().take(NAMED) {
        if let Some((old, new)) = old.files.get(&number).zip(new.files.get(&number)) {
            let file = beside.join(format!("{number:07}.bmp"));
            put_beside(old, new, &file)?;
            writeln!(
                out,
                "  {}, {:.1} %, {}",
                minutes(second(number)),
                share * 100.0,
                file.display()
            )?;
        }
    }
    Ok(())
}

/// What two pictures of one moment have come to, the share that differs and how
/// far the brightness lies apart.
#[derive(Clone, Copy, Debug)]
struct Seen {
    share: f64,
    apart: f64,
}

/// What each picture comes to against the other pass's, and how many only one
/// pass has or were seen from another place.
fn compare_pictures(
    old: &Pictures,
    new: &Pictures,
) -> Result<(BTreeMap<u64, Seen>, usize), ReplayError> {
    let numbers: BTreeSet<&u64> = old.files.keys().chain(new.files.keys()).collect();
    let mut pairs: Vec<(u64, &Path, &Path)> = Vec::new();
    for &&number in &numbers {
        if let Some((old_file, new_file)) = old.files.get(&number).zip(new.files.get(&number))
            && old.same_camera(new, number)
        {
            pairs.push((number, old_file, new_file));
        }
    }
    // a pass has over a thousand pictures of six megabytes, so all cores but two look
    let cores = thread::available_parallelism().map_or(1, NonZero::get);
    let share = pairs.len().div_ceil(cores.saturating_sub(2).max(1)).max(1);
    let parts = thread::scope(|scope| {
        let threads: Vec<_> = pairs
            .chunks(share)
            .map(|pairs| scope.spawn(|| compare_some(pairs)))
            .collect();
        let joined = threads
            .into_iter()
            .map(|thread| thread.join().unwrap_or(Err(ReplayError::Thread)));
        joined.collect::<Result<Vec<_>, _>>()
    })?;
    let looks: BTreeMap<u64, Seen> = parts.into_iter().flatten().collect();
    let left_out = numbers.len().saturating_sub(looks.len());
    Ok((looks, left_out))
}

fn compare_some(pairs: &[(u64, &Path, &Path)]) -> Result<Vec<(u64, Seen)>, ReplayError> {
    let mut looks = Vec::new();
    for (number, old, new) in pairs {
        if let Some(look) = look_at(old, new)?.2 {
            let seen = Seen {
                share: look.share(),
                apart: look.apart,
            };
            looks.push((*number, seen));
        }
    }
    Ok(looks)
}

fn look_at(old: &Path, new: &Path) -> Result<(Picture, Picture, Option<Look>), ReplayError> {
    let (old, new) = (read_picture(old)?, read_picture(new)?);
    let look = look::compare(&old, &new);
    Ok((old, new, look))
}

fn read_picture(path: &Path) -> Result<Picture, ReplayError> {
    let file = fs::read(path).map_err(|source| ReplayError::Read {
        path: path.to_owned(),
        source,
    })?;
    bmp::read(&file).map_err(|source| ReplayError::Picture {
        path: path.to_owned(),
        source,
    })
}

fn put_beside(old: &Path, new: &Path, file: &Path) -> Result<(), ReplayError> {
    let (old, new, Some(look)) = look_at(old, new)? else {
        return Ok(());
    };
    let picture = look::beside(&old, &new, &look);
    let bytes = bmp::write(&picture).map_err(|source| ReplayError::Picture {
        path: file.to_owned(),
        source,
    })?;
    let written = match file.parent() {
        Some(folder) => fs::create_dir_all(folder).and_then(|()| fs::write(file, bytes)),
        None => fs::write(file, bytes),
    };
    written.map_err(|source| ReplayError::WritePicture {
        path: file.to_owned(),
        source,
    })
}

/// `1 place` or `2 places`.
fn counted(count: usize, thing: &str) -> String {
    let more = if count == 1 { "" } else { "s" };
    format!("{count} {thing}{more}")
}

/// A second of the replay as its bar shows it, `1:05`.
fn minutes(second: f64) -> String {
    let minute = (second / 60.0).floor();
    format!("{minute:.0}:{:02.0}", second - minute * 60.0)
}

#[cfg(test)]
mod tests;
