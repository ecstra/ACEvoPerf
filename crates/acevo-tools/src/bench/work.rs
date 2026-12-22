//! The bench's work with files and other programs, PIX, `CMake` and the
//! player, which only a run against a real capture shows working.

use std::ffi::OsString;
use std::fs;
use std::io::{self, Write};
use std::path::{self, Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crate::bench::compare::{BadList, Picture, difference, holes, read_list};
use crate::bench::inject::{Injection, PLAYER, Unfit};
use crate::bench::report::{BadTimes, Difference, Lost, Report, Row, Times};
use crate::bench::{is_name, newest_version};

/// Where a frame's program and its build lie, in the frame's own folder.
const PROGRAM: &str = "player";
const BUILD: &str = "build";
/// Where each run's pictures and times go, written anew each time.
const RESULTS: &str = "results";

/// Why the bench stopped.
#[derive(Debug, thiserror::Error)]
pub enum BenchError {
    #[error("{} is there already, so nothing was written", .0.display())]
    Taken(PathBuf),
    #[error("{} is no capture", .0.display())]
    NoCapture(PathBuf),
    #[error("a frame's name is letters, digits and hyphens, and {0:?} is not")]
    Name(String),
    #[error("PIX was not found under {}, pass --pix with its pixtool.exe", .0.display())]
    NoPix(PathBuf),
    #[error("Visual Studio with its C++ tools and CMake was not found, and the player needs both")]
    NoCompiler,
    #[error("{program} could not be started, {error}")]
    NotStarted { program: String, error: io::Error },
    #[error("{program} failed, its last lines were\n{said}")]
    Failed { program: String, said: String },
    #[error("{} is no frame of the bench", .0.display())]
    NoFrame(PathBuf),
    #[error("the player did not finish its {run} run, {said}")]
    Broken { run: &'static str, said: String },
    #[error(
        "the replay has no ground in {holes} of the lower half's {texels} texels where the game had drawn some, so this capture says nothing"
    )]
    Holes { holes: usize, texels: usize },
    #[error("these frames did not pass, {0}")]
    Frames(String),
    #[error(transparent)]
    List(#[from] BadList),
    #[error(transparent)]
    Times(#[from] BadTimes),
    #[error(transparent)]
    Unfit(#[from] Unfit),
    #[error("{}: {error}", .path.display())]
    File { path: PathBuf, error: io::Error },
}

/// Names the file in what went wrong with it.
fn at<T>(path: &Path, result: io::Result<T>) -> Result<T, BenchError> {
    result.map_err(|error| BenchError::File {
        path: path.to_owned(),
        error,
    })
}

/// Makes a frame of the bench out of a capture, in a folder of its own under
/// `folder`. A frame that fails leaves nothing behind.
pub fn add(
    folder: &Path,
    capture: &Path,
    name: &str,
    pixtool: Option<PathBuf>,
    out: &mut dyn Write,
) -> Result<(), BenchError> {
    if !is_name(name) {
        return Err(BenchError::Name(name.to_owned()));
    }
    if !capture.is_file() {
        return Err(BenchError::NoCapture(capture.to_owned()));
    }
    // PIX fails on a path that is not whole.
    let capture = &at(capture, path::absolute(capture))?;
    let frame = at(folder, path::absolute(folder))?.join(name);
    if frame.exists() {
        return Err(BenchError::Taken(frame));
    }
    let pixtool = match pixtool {
        Some(pixtool) => pixtool,
        None => installed_pixtool()?,
    };
    let made = make(&pixtool, capture, &frame, out);
    if made.is_err() && frame.exists() {
        at(&frame, fs::remove_dir_all(&frame))?;
    }
    made
}

/// The newest PIX of this machine.
fn installed_pixtool() -> Result<PathBuf, BenchError> {
    let programs = std::env::var_os("ProgramFiles").unwrap_or_default();
    let all = Path::new(&programs).join("Microsoft PIX");
    let names: Vec<String> = fs::read_dir(&all)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    newest_version(names.iter().map(String::as_str))
        .map(|version| all.join(version).join("pixtool.exe"))
        .ok_or(BenchError::NoPix(all))
}

fn make(
    pixtool: &Path,
    capture: &Path,
    frame: &Path,
    out: &mut dyn Write,
) -> Result<(), BenchError> {
    let program = frame.join(PROGRAM);
    let cmake = installed_cmake()?;
    at(&program, fs::create_dir_all(&program))?;
    tell(out, "PIX writes the capture as a program")?;
    run(Command::new(pixtool)
        .args(["--output=quiet", "open-capture"])
        .arg(capture)
        .arg("export-to-cpp")
        .arg(&program)
        .args(["--force", "--use-replay-time-executeindirect-buffers"]))?;
    put_player_in(&program)?;
    tell(out, "CMake and the compiler build it")?;
    run(Command::new(&cmake)
        .arg("-S")
        .arg(&program)
        .arg("-B")
        .arg(frame.join(BUILD))
        // A million lines take minutes to optimise, and only the graphics
        // card's time is measured.
        .arg("-DCMAKE_CXX_FLAGS_RELEASE=/Od /MD /DNDEBUG"))?;
    build(&cmake, frame)
}

fn build(cmake: &Path, frame: &Path) -> Result<(), BenchError> {
    run(Command::new(cmake)
        .arg("--build")
        .arg(frame.join(BUILD))
        .args(["--config", "Release", "--parallel"]))?;
    Ok(())
}

/// The `CMake` that comes with Visual Studio, whose compiler the program needs
/// too. One on the PATH may be older than PIX asks for.
fn installed_cmake() -> Result<PathBuf, BenchError> {
    let programs = std::env::var_os("ProgramFiles(x86)").unwrap_or_default();
    let vswhere = Path::new(&programs).join(r"Microsoft Visual Studio\Installer\vswhere.exe");
    let found = run(Command::new(vswhere).args([
        "-latest",
        "-products",
        "*",
        "-find",
        r"Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin\cmake.exe",
    ]))?;
    found
        .lines()
        .next()
        .map(PathBuf::from)
        .ok_or(BenchError::NoCompiler)
}

/// The depth picture the culling tests against, by the game's name for it.
const DEPTH: &str = "depthResolveTarget";

/// One texel in this many may be a hole before a replay is thrown out.
const MOST_HOLES: usize = 100;

/// How often both shaders are timed in turn.
const ROUNDS: u32 = 20;

/// The longest a run of the player may take.
const LONGEST: Duration = Duration::from_secs(240);

/// A compute shader of the game's to play another in place of.
#[derive(Clone, Copy, Debug)]
pub struct Swap<'a> {
    /// The game's name for it.
    pub shader: &'a str,
    pub file: &'a Path,
}

/// What one run of the player does.
#[derive(Clone, Copy)]
enum Run<'a> {
    /// The frame's pictures as the game's shaders draw them, three times,
    /// since two runs may lie close together by luck.
    First,
    Second,
    Third,
    /// The same with nothing counted as hidden.
    Unhidden,
    Swapped(Swap<'a>),
    Times(Swap<'a>),
}

/// Plays the frames named, or every one there is, and prints a table for
/// each. Fails where one of them does.
pub fn run_frames(
    folder: &Path,
    swap: Swap<'_>,
    names: Vec<String>,
    out: &mut dyn Write,
) -> Result<(), BenchError> {
    // The player runs in a folder of its own.
    let folder = &at(folder, path::absolute(folder))?;
    let names = if names.is_empty() {
        frames_in(folder)?
    } else {
        names
    };
    let mut failed = Vec::new();
    for name in names {
        tell(out, &format!("\n{name}"))?;
        let passed = match hold(&folder.join(&name), swap) {
            Ok(report) => {
                tell(out, &report.table())?;
                report.failures().is_empty()
            }
            Err(error) => {
                tell(out, &format!("  failed, {error}"))?;
                false
            }
        };
        if !passed {
            failed.push(name);
        }
    }
    if failed.is_empty() {
        Ok(())
    } else {
        Err(BenchError::Frames(failed.join(", ")))
    }
}

/// Every frame of the bench by name.
fn frames_in(folder: &Path) -> Result<Vec<String>, BenchError> {
    let mut names = Vec::new();
    for entry in at(folder, fs::read_dir(folder))? {
        let entry = at(folder, entry)?;
        if player_of(&entry.path()).is_some() {
            names.push(entry.file_name().to_string_lossy().into_owned());
        }
    }
    names.sort();
    if names.is_empty() {
        return Err(BenchError::NoFrame(folder.to_owned()));
    }
    Ok(names)
}

/// Builds a frame again where its player is an older one than this tool's.
fn bring_up_to_date(frame: &Path) -> Result<(), BenchError> {
    let program = frame.join(PROGRAM);
    let older = |(name, text): &(&str, &str)| {
        fs::read_to_string(program.join(name)).is_ok_and(|there| there != *text)
    };
    if !PLAYER.iter().any(older) {
        return Ok(());
    }
    write_player(&program)?;
    build(&installed_cmake()?, frame)
}

/// Plays one frame every way and holds the runs against each other.
fn hold(frame: &Path, swap: Swap<'_>) -> Result<Report, BenchError> {
    bring_up_to_date(frame)?;
    let game = Pictures::of(play(frame, Run::First)?)?;
    game.is_whole()?;
    let second = Pictures::of(play(frame, Run::Second)?)?;
    let third = Pictures::of(play(frame, Run::Third)?)?;
    let unhidden = Pictures::of(play(frame, Run::Unhidden)?)?;
    let swapped = Pictures::of(play(frame, Run::Swapped(swap))?)?;
    let times = play(frame, Run::Times(swap))?.join("times.csv");
    let mut names: Vec<&str> = game.names().collect();
    names.extend(swapped.names().filter(|name| game.find(name).is_none()));
    let mut rows = Vec::new();
    for name in names {
        rows.push(Row {
            name: name.to_owned(),
            texels: game.find(name).map_or(0, Picture::texels),
            noise: Difference::widest(&[
                game.against(&second, name)?,
                game.against(&third, name)?,
                second.against(&third, name)?,
            ]),
            // The game's shaders lose things too. A picture like the one
            // with nothing hidden is right where the game's is not.
            changed: Difference::narrowest(&[
                game.against(&swapped, name)?,
                second.against(&swapped, name)?,
                third.against(&swapped, name)?,
                unhidden.against(&swapped, name)?,
            ]),
        });
    }
    Ok(Report {
        rows,
        lost: Lost {
            by_the_game: unhidden.against(&game, DEPTH)?.map(|lost| lost.any),
            by_the_swapped: unhidden.against(&swapped, DEPTH)?.map(|lost| lost.any),
        },
        times: Times::read(&at(&times, fs::read_to_string(&times))?)?,
        left_out: game.left_out,
    })
}

/// The pictures one run saved.
struct Pictures {
    folder: PathBuf,
    list: Vec<Picture>,
    left_out: usize,
}

impl Pictures {
    fn of(folder: PathBuf) -> Result<Pictures, BenchError> {
        let list = folder.join("pictures.csv");
        let list = read_list(&at(&list, fs::read_to_string(&list))?)?;
        let left_out = folder.join("left_out.txt");
        let left_out = at(&left_out, fs::read_to_string(&left_out))?;
        Ok(Pictures {
            folder,
            list,
            left_out: left_out.trim().parse().unwrap_or_default(),
        })
    }

    fn names(&self) -> impl Iterator<Item = &str> {
        self.list.iter().map(|picture| picture.name.as_str())
    }

    fn find(&self, name: &str) -> Option<&Picture> {
        self.list.iter().find(|picture| picture.name == name)
    }

    /// Whether the replay drew what the game itself had drawn a frame
    /// before. PIX leaves some of the ground out of some captures.
    fn is_whole(&self) -> Result<(), BenchError> {
        let Some(depth) = self.find(DEPTH) else {
            return Ok(());
        };
        // Trees shift against the sky as the camera moves, so only the
        // lower half of the picture, where the ground is, tells.
        let above = depth.texels() / 2;
        let read = |name: &str| -> Result<Vec<u8>, BenchError> {
            let file = self.folder.join(name);
            let mut below = at(&file, fs::read(&file))?;
            Ok(below.split_off(below.len().min(above.saturating_mul(depth.texel))))
        };
        let holes = holes(&read("last")?, &read(&depth.file)?);
        if holes > above / MOST_HOLES {
            return Err(BenchError::Holes {
                holes,
                texels: above,
            });
        }
        Ok(())
    }

    /// How many texels of a picture differ in another run, or nothing where
    /// only one of the two has it.
    fn against(&self, other: &Pictures, name: &str) -> Result<Option<Difference>, BenchError> {
        let (Some(mine), Some(theirs)) = (self.find(name), other.find(name)) else {
            return Ok(None);
        };
        let read = |run: &Pictures, picture: &Picture| {
            let file = run.folder.join(&picture.file);
            at(&file, fs::read(&file))
        };
        Ok(Some(difference(
            mine,
            &read(self, mine)?,
            &read(other, theirs)?,
        )))
    }
}

/// Plays a frame once in a process of its own and answers where its results
/// lie.
fn play(frame: &Path, run: Run<'_>) -> Result<PathBuf, BenchError> {
    let (kind, swap) = match run {
        Run::First => ("first", None),
        Run::Second => ("second", None),
        Run::Third => ("third", None),
        Run::Unhidden => ("unhidden", None),
        Run::Swapped(swap) => ("swapped", Some(swap)),
        Run::Times(swap) => ("times", Some(swap)),
    };
    let results = frame.join(RESULTS).join(kind);
    if results.exists() {
        at(&results, fs::remove_dir_all(&results))?;
    }
    at(&results, fs::create_dir_all(&results))?;
    let player = player_of(frame).ok_or_else(|| BenchError::NoFrame(frame.to_owned()))?;
    let mut command = Command::new(&player);
    command
        .current_dir(frame.join(PROGRAM))
        .env("BENCH_OUT", &results)
        .stdin(Stdio::null());
    if let Some(swap) = swap {
        let file = at(swap.file, path::absolute(swap.file))?;
        let mut asked = OsString::from(format!("{}=", swap.shader));
        asked.push(file);
        command.env("BENCH_SWAP", asked);
    }
    match run {
        Run::Unhidden => {
            command.env("BENCH_UNHIDE", DEPTH);
        }
        Run::Times(_) => {
            command.env("BENCH_ROUNDS", ROUNDS.to_string());
        }
        Run::First => {
            command.env("BENCH_LAST", DEPTH);
        }
        Run::Second | Run::Third | Run::Swapped(_) => {}
    }
    let mut child = command.spawn().map_err(|error| BenchError::NotStarted {
        program: player.display().to_string(),
        error,
    })?;
    let started = Instant::now();
    let ended = loop {
        if let Some(status) = at(&player, child.try_wait())? {
            break status.to_string();
        }
        if started.elapsed() > LONGEST {
            at(&player, child.kill())?;
            at(&player, child.wait())?;
            break format!("it was stopped after {} s", LONGEST.as_secs());
        }
        thread::park_timeout(Duration::from_millis(100));
    };
    if results.join("done.txt").is_file() {
        return Ok(results);
    }
    let said = fs::read_to_string(results.join("error.txt")).unwrap_or(ended);
    Err(BenchError::Broken { run: kind, said })
}

/// The player built for a frame.
fn player_of(frame: &Path) -> Option<PathBuf> {
    fs::read_dir(frame.join(BUILD).join("Release"))
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .find(|path| path.extension().is_some_and(|kind| kind == "exe"))
}

/// Changes the export so that it plays the bench.
fn put_player_in(program: &Path) -> Result<(), BenchError> {
    let mut injection = Injection::default();
    for entry in at(program, fs::read_dir(program))? {
        let path = at(program, entry)?.path();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let source = ["cpp", "h", "txt"]
            .iter()
            .any(|kind| path.extension().is_some_and(|extension| extension == *kind));
        if !source {
            continue;
        }
        let text = at(&path, fs::read_to_string(&path))?;
        if let Some(new) = injection.file(&name, &text) {
            at(&path, fs::write(&path, new))?;
        }
    }
    injection.finish()?;
    write_player(program)
}

fn write_player(program: &Path) -> Result<(), BenchError> {
    for (name, text) in PLAYER {
        let path = program.join(name);
        // A header written anew has the whole program built again.
        if fs::read_to_string(&path).is_ok_and(|there| there == text) {
            continue;
        }
        at(&path, fs::write(&path, text))?;
    }
    Ok(())
}

fn tell(out: &mut dyn Write, line: &str) -> Result<(), BenchError> {
    at(
        Path::new("the output"),
        writeln!(out, "{line}").and_then(|()| out.flush()),
    )
}

/// Runs a program to its end and answers what it wrote, or shows its last
/// lines where it failed.
fn run(command: &mut Command) -> Result<String, BenchError> {
    let program = Path::new(command.get_program())
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let output = command
        .stdin(Stdio::null())
        .output()
        .map_err(|error| BenchError::NotStarted {
            program: program.clone(),
            error,
        })?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
    }
    let said = [output.stdout, output.stderr].concat();
    let said = String::from_utf8_lossy(&said);
    let lines: Vec<&str> = said.lines().collect();
    let last = lines.len().saturating_sub(LAST_LINES);
    Err(BenchError::Failed {
        program,
        said: lines.get(last..).unwrap_or_default().join("\n"),
    })
}

/// How much of a failed program's output is shown.
const LAST_LINES: usize = 20;
