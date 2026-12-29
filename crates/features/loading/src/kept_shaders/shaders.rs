//! The finished shaders of one run, from what the file had to what goes into
//! the next one.

use std::time::{Duration, Instant};

use acevo_hook::pipelines::{Answer, Asked, Library, LibraryError, Pipeline};

use super::file::Kept;
use super::names::Names;
use super::tally::Tally;

/// Where the library is on its way.
#[derive(Default)]
enum State {
    /// The file is still being read.
    #[default]
    Reading,
    /// The first pipeline the game asks for brings the device to open it on.
    Read(Vec<u8>),
    Open(Library),
    /// The driver has no libraries.
    Off,
}

#[derive(Default)]
pub struct Shaders {
    state: State,
    names: Names,
    tally: Tally,
}

impl Shaders {
    pub const fn new() -> Shaders {
        Shaders {
            state: State::Reading,
            names: Names::new(),
            tally: Tally::new(),
        }
    }

    pub fn tally(&self) -> &Tally {
        &self.tally
    }

    /// What the file had, or nothing at all where it is to start over.
    pub fn read(&mut self, kept: Kept) {
        self.names = kept.names;
        self.state = State::Read(kept.library);
    }

    /// Opens the library with the first pipeline asked for after the file was
    /// read, and answers what to say of it.
    pub fn open(&mut self, asked: &Asked) -> Option<String> {
        let State::Read(stored) = &mut self.state else {
            return None;
        };
        let stored = std::mem::take(stored);
        let size = stored.len();
        let refused = if stored.is_empty() {
            "none are kept yet".to_owned()
        } else {
            match Library::open(asked, stored) {
                Ok(library) => {
                    self.state = State::Open(library);
                    let count = self.names.count();
                    return Some(format!(
                        "the file has {count} finished shaders, {}",
                        megabytes(size)
                    ));
                }
                Err(error) => format!("those in the file are not used, since {error}"),
            }
        };
        self.names = Names::new();
        self.state = State::Off;
        match Library::open(asked, Vec::new()) {
            Ok(library) => {
                self.state = State::Open(library);
                Some(format!(
                    "{refused}, so this start has them all made and keeps them for the next"
                ))
            }
            Err(error @ LibraryError::NotSupported) => Some(format!("{error}, so none are kept")),
            Err(error) => Some(format!(
                "no library could be made, {error}, so none are kept"
            )),
        }
    }

    /// The finished one, where the library has just what is asked for.
    pub fn find(&mut self, asked: &Asked) -> Answer {
        let (State::Open(library), Some(name)) = (&self.state, asked.name()) else {
            return Answer::Make { keep: false };
        };
        let start = Instant::now();
        let found = self
            .names
            .of(name)
            .find_map(|called| library.load(&called, asked));
        match found {
            Some(pipeline) => {
                self.tally.found(start.elapsed());
                Answer::Finished(pipeline)
            }
            None => Answer::Make { keep: true },
        }
    }

    /// The game had one made, which goes into the library where `keep` says
    /// so. Answers whether it did.
    pub fn made(&mut self, asked: &Asked, pipeline: &Pipeline, took: Duration, keep: bool) -> bool {
        self.tally.made(took);
        if asked.name().is_none() {
            self.tally.unnamed();
        }
        let (State::Open(library), Some(name), true) = (&self.state, asked.name(), keep) else {
            return false;
        };
        let stored = self
            .names
            .next(name)
            .is_some_and(|called| library.store(&called, asked, pipeline));
        if stored {
            self.names.add(name);
            self.tally.kept();
        }
        stored
    }

    /// All there is, for the file.
    pub fn all(&self) -> Option<Kept> {
        let State::Open(library) = &self.state else {
            return None;
        };
        Some(Kept {
            names: self.names.clone(),
            library: library.serialize()?,
        })
    }
}

/// So many bytes for the log.
pub fn megabytes(bytes: usize) -> String {
    let tenths = bytes.saturating_mul(10) >> 20;
    format!("{}.{} MB", tenths / 10, tenths % 10)
}

#[cfg(test)]
mod tests {
    use acevo_hook::pipelines::sample::{Card, Sample};

    use super::*;

    /// Asks for one as the game does, and answers whether it was there.
    fn ask(shaders: &mut Shaders, sample: &Sample) -> bool {
        let asked = sample.asked().unwrap();
        match shaders.find(&asked) {
            Answer::Finished(_) => true,
            Answer::Make { keep } => {
                let made = asked.make().unwrap();
                assert_eq!(
                    shaders.made(&asked, &made, Duration::from_millis(20), keep),
                    keep
                );
                false
            }
        }
    }

    fn open(shaders: &mut Shaders, sample: &Sample, kept: Kept) -> String {
        shaders.read(kept);
        shaders.open(&sample.asked().unwrap()).unwrap()
    }

    #[test]
    fn what_one_run_had_made_is_there_in_the_next() {
        let card = Card::new().unwrap();
        // the last one has all but its root signature from the first
        let samples = [card.sample(0), card.sample(1), card.other(0)];
        let mut first = Shaders::new();
        assert_eq!(
            open(&mut first, &samples[0], Kept::default()),
            "none are kept yet, so this start has them all made and keeps them for the next"
        );
        for sample in &samples {
            assert!(!ask(&mut first, sample));
            assert!(ask(&mut first, sample));
        }
        let kept = first.all().unwrap();
        assert_eq!(kept.names.count(), 3);
        assert_eq!(kept.names.all().count(), 2);

        let mut second = Shaders::new();
        let size = megabytes(kept.library.len());
        assert_eq!(
            open(&mut second, &samples[0], kept),
            format!("the file has 3 finished shaders, {size}")
        );
        // it is opened once
        assert_eq!(second.open(&samples[0].asked().unwrap()), None);
        for sample in &samples {
            assert!(ask(&mut second, sample));
        }
        let line = second.tally().line();
        assert!(
            line.starts_with("3 finished shaders came from the file in "),
            "{line}"
        );
        // a new one goes in beside the others
        assert!(!ask(&mut second, &card.sample(2)));
        assert_eq!(second.all().unwrap().names.count(), 4);
    }

    #[test]
    fn nothing_is_kept_before_the_file_is_read() {
        let card = Card::new().unwrap();
        let sample = card.sample(0);
        let asked = sample.asked().unwrap();
        let mut shaders = Shaders::new();
        assert_eq!(shaders.open(&asked), None);
        assert!(matches!(shaders.find(&asked), Answer::Make { keep: false }));
        assert!(!ask(&mut shaders, &sample));
        assert!(shaders.all().is_none());
        // it counts all the same
        assert!(
            shaders
                .tally()
                .line()
                .starts_with("the graphics driver made 1 in 0.02 s")
        );
    }

    #[test]
    fn a_file_direct3d_refuses_starts_over() {
        let card = Card::new().unwrap();
        let sample = card.sample(0);
        let mut names = Names::new();
        names.add(sample.asked().unwrap().name().unwrap());
        let kept = Kept {
            names,
            library: vec![7; 4096],
        };
        let mut shaders = Shaders::new();
        let line = open(&mut shaders, &sample, kept);
        assert!(
            line.starts_with("those in the file are not used, since ")
                && line.ends_with(", so this start has them all made and keeps them for the next"),
            "{line}"
        );
        // no name of the old file is left
        assert!(!ask(&mut shaders, &sample));
        assert!(ask(&mut shaders, &sample));
        assert_eq!(shaders.all().unwrap().names.count(), 1);
    }

    #[test]
    fn one_that_is_not_to_be_kept_is_not() {
        let card = Card::new().unwrap();
        let sample = card.sample(0);
        let asked = sample.asked().unwrap();
        let mut shaders = Shaders::new();
        open(&mut shaders, &sample, Kept::default());
        let made = asked.make().unwrap();
        assert!(!shaders.made(&asked, &made, Duration::ZERO, false));
        assert_eq!(shaders.all().unwrap().names.count(), 0);
        assert!(shaders.made(&asked, &made, Duration::ZERO, true));
        assert_eq!(shaders.all().unwrap().names.count(), 1);
    }

    #[test]
    fn sizes_are_told_in_megabytes() {
        assert_eq!(megabytes(0), "0.0 MB");
        assert_eq!(megabytes(1 << 20), "1.0 MB");
        assert_eq!(megabytes((33 << 20) / 2), "16.5 MB");
    }
}
