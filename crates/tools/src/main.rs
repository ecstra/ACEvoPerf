//! `acevo-tools`, the command line over the crate's readers, with the file
//! and process work around them that only a run against the real game
//! shows working.

use std::env;
use std::error::Error;
use std::fs;
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::process::{Command as Process, ExitCode};

use engine::clock;
use tools::bench::work;
use tools::cli::{
    self, BenchAction, Command, ExeAction, HangTarget, Invocation, PkgAction, SettingsAction,
    SortBy,
};
use tools::compare::Side;
use tools::schema::Schema;
use tools::session::Stretch;
use tools::{
    cars, compare, drive, game, hang, hitches, loads, pe, pkg, replay, settings, texture, turns,
};

type Failure = Box<dyn Error>;

const USAGE: &str = "\
usage: acevo-tools [--game DIR] <command> ...

A session, the folder a test build leaves of a launch

  drive SESSION [--every SECONDS] [NAME=HH:MM:SS-HH:MM:SS...]
      one drive in short, the frame rate, the slow and the long frames, whether
      the game's thread or the graphics card sets the pace, what the card spends
      a frame on, the memory and the heat
  compare OLD NEW
      two drives at the places both went through the same way, and the steps
      that changed the most. SESSION@HH:MM:SS-HH:MM:SS takes a part of one
  turns SESSION
      what the fix under test does, from the turns with it and without it
  hitches SESSION [--over MS]
      each long frame of a drive and what took longer in it than usual
  loads SESSION...
      how long the start, each load and each way out of a pause took
  cars SESSION
      whether the physics keeps up with the clock and the player's car jumps
  replay OLD NEW [--again OLD] [--out DIR]
      two passes of the same replay, SESSION/replay-1, by speed and by picture

A captured frame

  bench [--folder DIR] add CAPTURE NAME [--pix FILE] | run --swap SHADER=FILE [NAME...]
      plays frames captured with PIX, with one of the game's shaders swapped

The game's files, in --game or ACEVO_GAME_DIR

  pkg [--package FILE] info | list [--filter GLOB] [--sort path|size|offset]
      | extract GLOB... [--out DIR] [-v] | cat PATH | verify | stats
      the game's package
  texture [--package FILE] NAME
      what one of its textures is like
  settings [--exe FILE] [--file FILE] [--message NAME] show | set PATH=VALUE... | restore [BACKUP]
      the settings the game keeps in a file
  exe [--exe FILE] stamp | strings TEXT | refs RVA | callers RVA | rtti RVA
      | flags [FILTER] | flag NAME | bytes RVA COUNT
      the game's exe, for finding a place in it again

The running game

  hang [--pid PID | --dump FILE] [--out DIR] [--cdb FILE]
      where its threads stand when it no longer answers";

/// Where the Windows SDK puts the console debugger.
const CDB: &str = r"C:\Program Files (x86)\Windows Kits\10\Debuggers\x64\cdb.exe";

/// How many snapshots of a live game the hang reader takes before it gives
/// up on catching a worker in the slot loop.
const HANG_TRIES: u32 = 20;

fn main() -> ExitCode {
    let invocation = match cli::parse(env::args().skip(1)) {
        Ok(invocation) => invocation,
        Err(error) => return fail(&format!("{error}\n\n{USAGE}")),
    };
    let stdout = io::stdout();
    let mut out = BufWriter::new(stdout.lock());
    let ran = run(invocation, &mut out).and_then(|()| Ok(out.flush()?));
    match ran {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => fail(&error.to_string()),
    }
}

/// Says why the command failed on the error stream. A failure to say it
/// leaves only the exit code, which says it failed all the same.
fn fail(message: &str) -> ExitCode {
    match writeln!(io::stderr().lock(), "acevo-tools: {message}") {
        Ok(()) | Err(_) => ExitCode::FAILURE,
    }
}

fn run(invocation: Invocation, out: &mut dyn Write) -> Result<(), Failure> {
    let game = invocation.game;
    match invocation.command {
        Command::Help => Ok(writeln!(out, "{USAGE}")?),
        Command::Pkg { package, action } => {
            let package = package_path(game.as_deref(), package)?;
            run_pkg(&package, action, out)
        }
        Command::Texture { package, name } => {
            let package = open_package(&package_path(game.as_deref(), package)?)?;
            let path = format!("{name}.texture");
            let entry = package
                .find(&path)
                .ok_or_else(|| format!("not found: {path}"))?;
            let header = package.read_entry_bytes(entry)?;
            writeln!(out, "{path}:")?;
            texture::show(&header, out)?;
            Ok(())
        }
        Command::Settings {
            exe,
            file,
            message,
            action,
        } => {
            let file = match file {
                Some(file) => file,
                None => settings::default_file(Path::new(
                    &env::var_os("USERPROFILE").ok_or("USERPROFILE is not set, pass --file")?,
                )),
            };
            let exe = exe_path(game.as_deref(), exe)?;
            run_settings(&exe, &file, &message, action, out)
        }
        Command::Exe { exe, action } => {
            let exe = pe::Exe::parse(read(&exe_path(game.as_deref(), exe)?)?)?;
            run_exe(&exe, action, out)
        }
        Command::Drive {
            session,
            every,
            stretches,
        } => {
            let stretches = stretches
                .iter()
                .map(|stretch| Stretch::parse(stretch))
                .collect::<Result<Vec<_>, _>>()?;
            Ok(drive::run(&session, &stretches, every.map(f64::from), out)?)
        }
        Command::Compare { old, new } => {
            Ok(compare::run(&Side::parse(&old)?, &Side::parse(&new)?, out)?)
        }
        Command::Turns { session } => Ok(turns::run(&session, out)?),
        Command::Hitches { session, over } => Ok(hitches::run(&session, f64::from(over), out)?),
        Command::Loads { sessions } => Ok(loads::run(&sessions, out)?),
        Command::Cars { session } => Ok(cars::run(&session, out)?),
        Command::Replay {
            old,
            new,
            again,
            out: beside,
        } => {
            replay::run(&old, again.as_deref(), &new, &beside, out)?;
            Ok(())
        }
        Command::Hang {
            target,
            out: folder,
            cdb,
        } => {
            let symbols = game_folder(game.as_deref()).ok();
            let cdb = cdb.unwrap_or_else(|| PathBuf::from(CDB));
            run_hang(&cdb, symbols.as_deref(), &target, &folder, out)
        }
        Command::Bench { folder, action } => match action {
            BenchAction::Add { capture, name, pix } => {
                Ok(work::add(&folder, &capture, &name, pix, out)?)
            }
            BenchAction::Run {
                shader,
                file,
                frames,
            } => {
                let swap = work::Swap {
                    shader: &shader,
                    file: &file,
                };
                Ok(work::run_frames(&folder, swap, frames, out)?)
            }
        },
    }
}

fn game_folder(option: Option<&Path>) -> Result<PathBuf, Failure> {
    Ok(game::folder(option, env::var_os(game::FOLDER_VARIABLE))?)
}

fn package_path(game: Option<&Path>, option: Option<PathBuf>) -> Result<PathBuf, Failure> {
    let path = match option {
        Some(path) => path,
        None => game_folder(game)?.join("content.kspkg"),
    };
    if !path.is_file() {
        return Err(format!("package not found: {} (use --package)", path.display()).into());
    }
    Ok(path)
}

fn exe_path(game: Option<&Path>, option: Option<PathBuf>) -> Result<PathBuf, Failure> {
    Ok(match option {
        Some(path) => path,
        None => game_folder(game)?.join(game::EXE),
    })
}

/// A whole file, an error naming it where it cannot be read.
fn read(path: &Path) -> Result<Vec<u8>, Failure> {
    fs::read(path).map_err(|error| format!("could not read {}, {error}", path.display()).into())
}

fn open_package(path: &Path) -> Result<pkg::Package, Failure> {
    let package = pkg::Package::open(path)?;
    pkg::warn_unreadable(&package, &mut io::stderr().lock())?;
    Ok(package)
}

fn run_pkg(path: &Path, action: PkgAction, out: &mut dyn Write) -> Result<(), Failure> {
    let package = open_package(path)?;
    let log = &mut io::stderr().lock();
    match action {
        PkgAction::Info => pkg::info(&package, &path.display().to_string(), out)?,
        PkgAction::List { filter, sort } => {
            let sort = match sort {
                SortBy::Path => pkg::Sort::Path,
                SortBy::Size => pkg::Sort::Size,
                SortBy::Offset => pkg::Sort::Offset,
            };
            pkg::list(&package, filter.as_deref(), sort, out, log)?;
        }
        PkgAction::Extract {
            globs,
            out: folder,
            verbose,
        } => {
            let report = pkg::extract(&package, &globs, &folder, verbose, log)?;
            if report.refused > 0 {
                return Err(pkg::PkgError::Refused(report.refused).into());
            }
        }
        PkgAction::Cat { path } => pkg::cat(&package, &path, out)?,
        PkgAction::Verify => pkg::verify(&package, out)?,
        PkgAction::Stats => pkg::stats(&package, out)?,
    }
    Ok(())
}

fn run_settings(
    exe: &Path,
    file: &Path,
    message: &str,
    action: SettingsAction,
    out: &mut dyn Write,
) -> Result<(), Failure> {
    match action {
        SettingsAction::Show => {
            let schema = Schema::from_exe(&read(exe)?);
            settings::show(&schema, message, &read(file)?, out)?;
        }
        SettingsAction::Set { assignments } => {
            refuse_while_the_game_runs()?;
            let schema = Schema::from_exe(&read(exe)?);
            let mut data = read(file)?;
            for (path, value) in &assignments {
                data = settings::set(&schema, message, &data, path, value)?;
            }
            let copy = settings::write_with_backup(file, &data, &stamp_now())?;
            for (path, value) in &assignments {
                writeln!(out, "set {path} = {value}")?;
            }
            writeln!(
                out,
                "written {} (backup: {})",
                file.display(),
                copy.display()
            )?;
        }
        SettingsAction::Restore { backup } => {
            refuse_while_the_game_runs()?;
            let source = match backup {
                Some(backup) => backup,
                None => settings::latest_backup(file)?.ok_or("no backups found")?,
            };
            let copy = settings::restore(file, &source, &stamp_now())?;
            let replaced = copy.map_or_else(String::new, |copy| {
                format!(" (backup of what it replaced: {})", copy.display())
            });
            writeln!(
                out,
                "restored {} from {}{replaced}",
                file.display(),
                source.display()
            )?;
        }
    }
    Ok(())
}

/// A backup's stamp for now, in local time as the old tool named them.
fn stamp_now() -> String {
    let now = clock::local_date_time();
    settings::stamp(
        now.year,
        now.month,
        now.day,
        now.time.hour,
        now.time.minute,
        now.time.second,
    )
}

/// The game writes its settings back as it quits, over any change made
/// while it ran, so a write waits for it to close.
fn refuse_while_the_game_runs() -> Result<(), Failure> {
    if running_games()?.is_empty() {
        Ok(())
    } else {
        Err("the game is running, close it first, nothing was written".into())
    }
}

fn running_games() -> Result<Vec<u32>, Failure> {
    let filter = format!("IMAGENAME eq {}", game::EXE);
    let listing = Process::new("tasklist")
        .args(["/FO", "CSV", "/NH", "/FI", &filter])
        .output()?;
    Ok(game::pids_in_tasklist(&String::from_utf8_lossy(
        &listing.stdout,
    )))
}

fn run_exe(exe: &pe::Exe, action: ExeAction, out: &mut dyn Write) -> Result<(), Failure> {
    match action {
        ExeAction::Stamp => pe::run_stamp(exe, out)?,
        ExeAction::Strings { needle } => pe::run_strings(exe, &needle, out)?,
        ExeAction::Flag { name } => pe::run_flag(exe, &name, out)?,
        ExeAction::Refs { rva } => pe::run_refs(exe, rva, out)?,
        ExeAction::Callers { rva } => pe::run_callers(exe, rva, out)?,
        ExeAction::Rtti { vtable } => pe::run_rtti(exe, vtable, out)?,
        ExeAction::Flags { filter } => pe::run_flags(exe, filter.as_deref(), out)?,
        ExeAction::Bytes { rva, len } => pe::run_bytes(exe, rva, len, out)?,
    }
    Ok(())
}

/// Reads a hung game or a dump of one with cdb: every named thread's stack,
/// then the resource manager workers until one is caught in the tile pool's
/// slot loop, its pool and the flag it reads dumped. A live game is read
/// without stopping it.
fn run_hang(
    cdb: &Path,
    symbols: Option<&Path>,
    target: &HangTarget,
    folder: &Path,
    out: &mut dyn Write,
) -> Result<(), Failure> {
    let mut source: Vec<String> = match target {
        HangTarget::Running => match running_games()?.as_slice() {
            [pid] => vec!["-pv".into(), "-p".into(), pid.to_string()],
            [] => return Err("the game is not running".into()),
            [_, _, ..] => return Err("more than one game is running, pass --pid".into()),
        },
        HangTarget::Process(pid) => vec!["-pv".into(), "-p".into(), pid.to_string()],
        HangTarget::Dump(dump) => vec!["-z".into(), dump.display().to_string()],
    };
    if let Some(symbols) = symbols {
        source.extend(["-y".into(), symbols.display().to_string()]);
    }
    fs::create_dir_all(folder)?;

    let stacks = cdb_output(cdb, &source, "~*k 8; qd")?;
    fs::write(folder.join("stacks.txt"), &stacks)?;
    let summary = hang::summarise_stacks(&stacks);
    fs::write(folder.join("stacks-summary.txt"), &summary)?;
    writeln!(out, "{summary}")?;

    let workers = hang::workers(&cdb_output(cdb, &source, "~; qd")?);
    let mut read = vec![format!("workers: {}", workers.join(", "))];
    writeln!(out, "{}", read.join("\n"))?;
    let script = folder.join("try.cdb");
    fs::write(&script, hang::worker_script(&workers))?;
    let tries = match target {
        HangTarget::Dump(_) => 1,
        HangTarget::Running | HangTarget::Process(_) => HANG_TRIES,
    };
    for attempt in 1..=tries {
        let text = cdb_output(cdb, &source, &format!("$$<{}", script.display()))?;
        fs::write(folder.join(format!("try-{attempt}.txt")), &text)?;
        let caught = hang::frames_in_slot_loop(&text);
        let line = format!("try {attempt}, frames in the loop: {caught}");
        writeln!(out, "{line}")?;
        read.push(line);
        if caught > 0 {
            break;
        }
    }
    read.push(String::new());
    fs::write(folder.join("read.txt"), read.join("\n"))?;
    writeln!(out, "written to {}", folder.display())?;
    Ok(())
}

/// What cdb prints running `commands` against the source, its errors after
/// its output as the PowerShell reader kept them.
fn cdb_output(cdb: &Path, source: &[String], commands: &str) -> Result<String, Failure> {
    let output = Process::new(cdb)
        .args(source)
        .args(["-c", commands])
        .output()
        .map_err(|error| format!("could not run {}, {error}", cdb.display()))?;
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&output.stderr));
    Ok(text)
}
