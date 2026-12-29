//! Writes a pass into a folder of its own in the launch's session folder. A
//! thread of its own does all of it, so the game's thread only hands it what
//! a frame showed. `acevo-tools replay` reads the files.

use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};
use std::thread;
use std::time::{Duration, Instant};

use base::bmp::{self, Picture};
use engine::clock;

use crate::bench::LOG;
use crate::bench::pass::Run;
use crate::hook::pictures::PictureError;
use crate::hook::replays::Camera;

/// The first line of both files of frames.
const HEADER: &str = "counter,frame_ms,replay_s,angle,x,y,z,ahead_x,ahead_y,ahead_z\n";

/// The frames that may wait for the thread, some ten seconds of them, which
/// is far longer than the writing of a picture takes.
const WAITING: usize = 1_024;

/// How long a picture gets to come back from the card, and how often it is
/// looked for.
const PATIENCE: Duration = Duration::from_secs(2);
const LOOK_AGAIN: Duration = Duration::from_millis(5);

/// The most passes one launch writes.
const MOST_PASSES: u32 = 1_000;

/// Hands out a picture that was asked for once it is there.
pub type Collect = fn(u32) -> Option<Result<Picture, PictureError>>;

/// What a frame showed.
#[derive(Clone, Copy, Debug)]
pub struct Shown {
    /// The performance counter as the next frame began.
    pub counter: i64,
    /// The second of the replay.
    pub at: f64,
    pub camera: Option<Camera>,
}

enum Item {
    Shown(Run, Shown),
    Picture(u32),
}

/// The game's end of the writing. Its thread writes what is left and ends
/// once this is dropped.
#[derive(Debug)]
pub struct Recorder {
    sender: SyncSender<Item>,
    /// How many frames and pictures found no room.
    lost: u32,
}

impl Recorder {
    /// Starts the writing of a pass into the session folder.
    pub fn start(session: &Path, collect: Collect) -> io::Result<Recorder> {
        let (sender, receiver) = sync_channel(WAITING);
        let session = session.to_owned();
        thread::Builder::new()
            .name("acevo_replay_pass".to_owned())
            .spawn(move || match write_pass(&session, &receiver, collect) {
                Ok(written) => LOG.info(&written.line()),
                Err(error) => LOG.warning(&format!("the pass could not be written, {error}")),
            })?;
        Ok(Recorder { sender, lost: 0 })
    }

    pub fn shown(&mut self, run: Run, shown: Shown) {
        self.send(Item::Shown(run, shown));
    }

    /// Has the thread collect the picture of this number.
    pub fn picture(&mut self, number: u32) {
        self.send(Item::Picture(number));
    }

    /// How many frames and pictures found no room.
    pub fn lost(&self) -> u32 {
        self.lost
    }

    fn send(&mut self, item: Item) {
        match self.sender.try_send(item) {
            Ok(()) => {}
            Err(TrySendError::Full(_) | TrySendError::Disconnected(_)) => {
                self.lost = self.lost.saturating_add(1);
            }
        }
    }
}

/// What came of a pass.
#[derive(Debug, Default, PartialEq, Eq)]
struct Written {
    folder: PathBuf,
    frames: u32,
    pictures: u32,
    /// How many pictures did not come, and why the last of them did not.
    missing: u32,
    why: String,
}

impl Written {
    fn line(&self) -> String {
        let Written {
            folder,
            frames,
            pictures,
            missing,
            why,
        } = self;
        let gaps = if *missing > 0 {
            format!(", {missing} pictures are missing, {why}")
        } else {
            String::new()
        };
        format!(
            "the pass lies in {}, {frames} frames and {pictures} pictures{gaps}",
            folder.display()
        )
    }
}

/// One file of frames.
struct Frames {
    file: BufWriter<File>,
    last: Option<i64>,
}

impl Frames {
    fn create(path: &Path) -> io::Result<Frames> {
        let mut file = BufWriter::new(File::create(path)?);
        file.write_all(HEADER.as_bytes())?;
        Ok(Frames { file, last: None })
    }

    fn write(&mut self, shown: &Shown, frequency: i64) -> io::Result<()> {
        let row = row(shown, self.last.replace(shown.counter), frequency);
        self.file.write_all(row.as_bytes())
    }
}

/// Writes everything the game hands over until it lets go.
fn write_pass(session: &Path, receiver: &Receiver<Item>, collect: Collect) -> io::Result<Written> {
    let frequency = clock::performance_frequency().unwrap_or(10_000_000);
    let folder = new_folder(session)?;
    let mut speed = Frames::create(&folder.join("frames.csv"))?;
    let mut of_pictures: Option<Frames> = None;
    let mut written = Written {
        folder: folder.clone(),
        ..Written::default()
    };
    for item in receiver {
        match item {
            Item::Shown(run, shown) => {
                let frames = match (run, &mut of_pictures) {
                    (Run::Speed, _) => &mut speed,
                    (Run::Pictures | Run::GameShade | Run::NoShade, Some(frames)) => frames,
                    (Run::Pictures | Run::GameShade | Run::NoShade, none) => {
                        none.insert(Frames::create(&folder.join("pictures.csv"))?)
                    }
                };
                frames.write(&shown, frequency)?;
                written.frames = written.frames.saturating_add(1);
            }
            Item::Picture(number) => match wait_for(number, collect) {
                Ok(picture) => {
                    let pictures = folder.join("pictures");
                    let file = bmp::write(&picture).map_err(io::Error::other)?;
                    fs::create_dir_all(&pictures)?;
                    fs::write(pictures.join(format!("{number:07}.bmp")), file)?;
                    written.pictures = written.pictures.saturating_add(1);
                }
                Err(why) => {
                    written.missing = written.missing.saturating_add(1);
                    written.why = why;
                }
            },
        }
    }
    speed.file.flush()?;
    if let Some(frames) = &mut of_pictures {
        frames.file.flush()?;
    }
    Ok(written)
}

/// The first of `replay-1`, `replay-2` and so on that is not there yet.
fn new_folder(session: &Path) -> io::Result<PathBuf> {
    for number in 1..=MOST_PASSES {
        let folder = session.join(format!("replay-{number}"));
        match fs::create_dir(&folder) {
            Ok(()) => return Ok(folder),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::other("every folder for a pass is taken"))
}

/// Waits for a picture the game was asked for.
fn wait_for(number: u32, collect: Collect) -> Result<Picture, String> {
    let deadline = Instant::now() + PATIENCE;
    while deadline.checked_duration_since(Instant::now()).is_some() {
        match collect(number) {
            Some(taken) => return taken.map_err(|error| error.to_string()),
            // nothing wakes this thread as the card is done, and one woken early only looks once more
            None => thread::park_timeout(LOOK_AGAIN),
        }
    }
    Err("the card never handed the last one back".to_owned())
}

/// One line of a file of frames.
fn row(shown: &Shown, last: Option<i64>, frequency: i64) -> String {
    let ms = last
        .and_then(|last| u32::try_from(shown.counter.checked_sub(last)?).ok())
        .zip(u32::try_from(frequency).ok())
        .map_or_else(String::new, |(counts, frequency)| {
            format!("{:.4}", f64::from(counts) * 1000.0 / f64::from(frequency))
        });
    let camera = shown.camera.map_or_else(
        || ",,,,,,".to_owned(),
        |camera| {
            let [x, y, z] = camera.place;
            let [ahead_x, ahead_y, ahead_z] = camera.ahead;
            format!("{},{x},{y},{z},{ahead_x},{ahead_y},{ahead_z}", camera.angle)
        },
    );
    format!("{},{ms},{:.6},{camera}\n", shown.counter, shown.at)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CAMERA: Camera = Camera {
        angle: 56.5,
        place: [-1024.25, 512.5, 3.0],
        ahead: [0.6, 0.0, -0.8],
    };

    /// A session folder under the temporary folder, removed with it.
    struct Session(PathBuf);

    impl Session {
        fn new(name: &str) -> Session {
            let path =
                std::env::temp_dir().join(format!("acevo-pass-{name}-{}", std::process::id()));
            if path.exists() {
                fs::remove_dir_all(&path).unwrap();
            }
            fs::create_dir_all(&path).unwrap();
            Session(path)
        }
    }

    impl Drop for Session {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    fn shown(counter: i64, at: f64) -> Shown {
        Shown {
            counter,
            at,
            camera: Some(CAMERA),
        }
    }

    /// Writes what `hand_over` hands over and answers what came of it.
    fn written(
        session: &Session,
        collect: Collect,
        hand_over: impl FnOnce(&mut Recorder),
    ) -> Written {
        let (sender, receiver) = sync_channel(WAITING);
        let mut recorder = Recorder { sender, lost: 0 };
        hand_over(&mut recorder);
        assert_eq!(recorder.lost(), 0);
        drop(recorder);
        write_pass(&session.0, &receiver, collect).unwrap()
    }

    #[test]
    fn a_line_says_how_long_the_frame_took_what_it_showed_and_from_where() {
        assert_eq!(
            row(&shown(1_145_000, 12.5), Some(1_000_000), 10_000_000),
            "1145000,14.5000,12.500000,56.5,-1024.25,512.5,3,0.6,0,-0.8\n"
        );
    }

    #[test]
    fn a_line_leaves_out_what_nobody_knows() {
        let mut blind = shown(500, 0.25);
        blind.camera = None;
        assert_eq!(row(&blind, None, 10_000_000), "500,,0.250000,,,,,,,\n");
    }

    #[test]
    fn a_pass_lands_in_two_files_of_frames_and_a_folder_of_pictures() {
        let session = Session::new("whole");
        let collect: Collect = |number| {
            let texels = vec![u8::try_from(number / 1000).unwrap(); 12];
            Some(Ok(Picture {
                width: 2,
                height: 2,
                texels,
            }))
        };
        let written = written(&session, collect, |recorder| {
            recorder.shown(Run::Speed, shown(100, 0.0));
            recorder.shown(Run::Speed, shown(200, 0.1));
            recorder.shown(Run::Pictures, shown(900, 0.0));
            recorder.picture(2_000);
            recorder.shown(Run::Pictures, shown(950, 2.0));
            recorder.picture(4_000);
        });
        let folder = session.0.join("replay-1");
        assert_eq!(
            written,
            Written {
                folder: folder.clone(),
                frames: 4,
                pictures: 2,
                ..Written::default()
            }
        );
        let lines = |name: &str| -> Vec<String> {
            let text = fs::read_to_string(folder.join(name)).unwrap();
            assert!(text.starts_with(HEADER));
            text.lines()
                .skip(1)
                .map(|line| line.split(',').take(2).collect::<Vec<_>>().join(","))
                .collect()
        };
        let first_of = |lines: &[String]| -> Vec<String> {
            lines
                .iter()
                .map(|line| line.split(',').next().unwrap().to_owned())
                .collect()
        };
        assert_eq!(first_of(&lines("frames.csv")), ["100", "200"]);
        assert_eq!(first_of(&lines("pictures.csv")), ["900", "950"]);
        // the first frame of each run has none before it to take its length from
        assert_eq!(lines("frames.csv")[0], "100,");
        assert_eq!(lines("pictures.csv")[0], "900,");
        let picture = fs::read(folder.join("pictures").join("0002000.bmp")).unwrap();
        assert_eq!(bmp::read(&picture).unwrap().texels, vec![2; 12]);
        assert!(folder.join("pictures").join("0004000.bmp").exists());
    }

    #[test]
    fn a_whole_pass_says_nothing_of_missing_pictures() {
        let whole = Written {
            folder: PathBuf::from("here"),
            frames: 40,
            pictures: 3,
            ..Written::default()
        };
        assert_eq!(
            whole.line(),
            "the pass lies in here, 40 frames and 3 pictures"
        );
    }

    #[test]
    fn a_session_folder_that_is_gone_is_named_as_the_reason() {
        let session = Session::new("gone");
        let error = new_folder(&session.0.join("nowhere")).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::NotFound);
    }

    #[test]
    fn each_pass_gets_a_folder_of_its_own() {
        let session = Session::new("folders");
        let none: Collect = |_| None;
        for number in 1..=3 {
            let written = written(&session, none, |_| {});
            assert_eq!(written.folder, session.0.join(format!("replay-{number}")));
        }
    }

    #[test]
    fn a_pass_stopped_before_its_pictures_has_no_file_of_them() {
        let session = Session::new("stopped");
        let none: Collect = |_| None;
        written(&session, none, |recorder| {
            recorder.shown(Run::Speed, shown(100, 0.0));
        });
        let folder = session.0.join("replay-1");
        assert!(folder.join("frames.csv").exists());
        assert!(!folder.join("pictures.csv").exists());
        assert!(!folder.join("pictures").exists());
    }

    #[test]
    fn pictures_among_the_frames_for_the_speed_are_written_too() {
        let session = Session::new("among");
        let collect: Collect = |_| {
            Some(Ok(Picture {
                width: 1,
                height: 1,
                texels: vec![0; 3],
            }))
        };
        let written = written(&session, collect, |recorder| {
            recorder.shown(Run::Speed, shown(100, 0.0));
            recorder.picture(101);
            recorder.picture(102);
            recorder.shown(Run::Speed, shown(200, 10.0));
        });
        assert_eq!((written.frames, written.pictures), (2, 2));
        let folder = session.0.join("replay-1");
        for name in ["0000101.bmp", "0000102.bmp"] {
            assert!(folder.join("pictures").join(name).exists(), "{name}");
        }
        assert!(!folder.join("pictures.csv").exists());
    }

    #[test]
    fn a_picture_that_does_not_come_is_counted_and_the_rest_still_written() {
        let session = Session::new("missing");
        let collect: Collect = |number| {
            Some(if number == 2_000 {
                Err(PictureError::Format(10))
            } else {
                Ok(Picture {
                    width: 1,
                    height: 1,
                    texels: vec![0; 3],
                })
            })
        };
        let written = written(&session, collect, |recorder| {
            recorder.shown(Run::Pictures, shown(100, 0.0));
            recorder.picture(2_000);
            recorder.picture(4_000);
        });
        assert_eq!((written.pictures, written.missing), (1, 1));
        assert_eq!(written.why, PictureError::Format(10).to_string());
        assert!(written.line().contains("1 pictures are missing"));
    }

    #[test]
    fn a_picture_the_card_never_hands_back_is_given_up() {
        let started = Instant::now();
        assert!(wait_for(2_000, |_| None).is_err());
        assert!(started.elapsed() >= PATIENCE);
    }

    #[test]
    fn a_writer_that_is_behind_loses_frames_and_never_holds_the_game_up() {
        let (sender, receiver) = sync_channel(2);
        let mut recorder = Recorder { sender, lost: 0 };
        for counter in 0..5 {
            recorder.shown(Run::Speed, shown(counter, 0.0));
        }
        assert_eq!(recorder.lost(), 3);
        drop(receiver);
        recorder.picture(1);
        assert_eq!(recorder.lost(), 4);
    }
}
