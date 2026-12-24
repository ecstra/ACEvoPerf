//! The command line, read by hand: a group, a command and its arguments,
//! with options anywhere after the group as `--name value` or `--flag`.

use std::path::PathBuf;

/// What the command line asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invocation {
    /// The game folder, where given before the group.
    pub game: Option<PathBuf>,
    pub command: Command,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    Pkg {
        package: Option<PathBuf>,
        action: PkgAction,
    },
    Texture {
        package: Option<PathBuf>,
        name: String,
    },
    Settings {
        exe: Option<PathBuf>,
        file: Option<PathBuf>,
        message: String,
        action: SettingsAction,
    },
    Exe {
        exe: Option<PathBuf>,
        action: ExeAction,
    },
    Frames {
        session: PathBuf,
        pid: Option<u32>,
        stretches: Vec<String>,
    },
    Steps {
        session: PathBuf,
        pid: Option<u32>,
        stretches: Vec<String>,
    },
    /// Holds two passes of one replay against each other.
    Replay {
        old: PathBuf,
        new: PathBuf,
        /// A second pass of the old version.
        again: Option<PathBuf>,
        /// Where the pictures that changed go, side by side.
        out: PathBuf,
    },
    Hang {
        target: HangTarget,
        out: PathBuf,
        cdb: Option<PathBuf>,
    },
    Bench {
        folder: PathBuf,
        action: BenchAction,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BenchAction {
    /// Makes a frame out of a PIX capture.
    Add {
        capture: PathBuf,
        name: String,
        pix: Option<PathBuf>,
    },
    /// Plays the frames named, or all of them, with one shader swapped.
    Run {
        shader: String,
        file: PathBuf,
        frames: Vec<String>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortBy {
    Path,
    Size,
    Offset,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PkgAction {
    Info,
    List {
        filter: Option<String>,
        sort: SortBy,
    },
    Extract {
        globs: Vec<String>,
        out: PathBuf,
        verbose: bool,
    },
    Cat {
        path: String,
    },
    Verify,
    Stats,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SettingsAction {
    Show,
    Set { assignments: Vec<(String, String)> },
    Restore { backup: Option<PathBuf> },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExeAction {
    Stamp,
    Strings { needle: String },
    Flag { name: String },
    Refs { rva: u32 },
    Callers { rva: u32 },
    Rtti { vtable: u32 },
    Flags { filter: Option<String> },
    Bytes { rva: u32, len: usize },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HangTarget {
    /// The one game process running, found by name.
    Running,
    Process(u32),
    Dump(PathBuf),
}

/// Why the command line was refused.
#[derive(Debug, thiserror::Error)]
pub enum CliError {
    #[error("unknown {0:?}")]
    Unknown(String),
    #[error("missing {0}")]
    Missing(&'static str),
    #[error("{0} needs a value")]
    OptionValue(String),
    #[error("{0:?} is not a number")]
    Number(String),
    #[error("{0:?} is not path=value")]
    Assignment(String),
}

/// The words after a group, with its options taken out as they are asked for.
struct Words {
    words: Vec<String>,
}

impl Words {
    /// Takes `--name value` out of the words, where it is there.
    fn option(&mut self, name: &str) -> Result<Option<String>, CliError> {
        let Some(at) = self.words.iter().position(|word| word == name) else {
            return Ok(None);
        };
        let value = self
            .words
            .get(at + 1)
            .filter(|value| !value.starts_with("--"))
            .cloned()
            .ok_or_else(|| CliError::OptionValue(name.to_owned()))?;
        self.words.drain(at..=at + 1);
        Ok(Some(value))
    }

    /// Takes `--name` or `-short` out of the words, answering whether it was there.
    fn flag(&mut self, names: &[&str]) -> bool {
        let before = self.words.len();
        self.words.retain(|word| !names.contains(&word.as_str()));
        self.words.len() != before
    }

    /// The command word, the first of the words. An option there fails as an
    /// unknown command.
    fn command(&mut self, what: &'static str) -> Result<String, CliError> {
        if self.words.is_empty() {
            return Err(CliError::Missing(what));
        }
        Ok(self.words.remove(0))
    }

    /// The next word that is not an option.
    fn next(&mut self, what: &'static str) -> Result<String, CliError> {
        self.refuse_options()?;
        if self.words.is_empty() {
            return Err(CliError::Missing(what));
        }
        Ok(self.words.remove(0))
    }

    /// Every word left, at least one.
    fn rest(&mut self, what: &'static str) -> Result<Vec<String>, CliError> {
        self.refuse_options()?;
        if self.words.is_empty() {
            return Err(CliError::Missing(what));
        }
        Ok(std::mem::take(&mut self.words))
    }

    /// The next word, where there is one.
    fn maybe_next(&mut self) -> Result<Option<String>, CliError> {
        self.refuse_options()?;
        Ok((!self.words.is_empty()).then(|| self.words.remove(0)))
    }

    fn refuse_options(&self) -> Result<(), CliError> {
        match self.words.iter().find(|word| word.starts_with("--")) {
            Some(word) => Err(CliError::Unknown(word.clone())),
            None => Ok(()),
        }
    }

    /// Fails on any word left over.
    fn done(self) -> Result<(), CliError> {
        match self.words.into_iter().next() {
            Some(word) => Err(CliError::Unknown(word)),
            None => Ok(()),
        }
    }
}

/// Reads the words after the program's name.
pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Invocation, CliError> {
    let mut words: Vec<String> = args.into_iter().collect();
    let mut game = None;
    if words.first().map(String::as_str) == Some("--game") {
        let value = words
            .get(1)
            .cloned()
            .ok_or_else(|| CliError::OptionValue("--game".to_owned()))?;
        game = Some(PathBuf::from(value));
        words.drain(..2);
    }
    if words.is_empty() {
        return Err(CliError::Missing("a command group"));
    }
    let group = words.remove(0);
    let mut words = Words { words };
    let command = match group.as_str() {
        "pkg" => pkg(&mut words)?,
        "texture" => Command::Texture {
            package: words.option("--package")?.map(PathBuf::from),
            name: words.next("a texture's package path")?,
        },
        "settings" => settings(&mut words)?,
        "exe" => exe(&mut words)?,
        "frames" => Command::Frames {
            pid: words
                .option("--pid")?
                .map(|pid| number(&pid, 10))
                .transpose()?,
            session: PathBuf::from(words.next("a session folder")?),
            stretches: std::mem::take(&mut words.words),
        },
        "steps" => Command::Steps {
            pid: words
                .option("--pid")?
                .map(|pid| number(&pid, 10))
                .transpose()?,
            session: PathBuf::from(words.next("a session folder")?),
            stretches: std::mem::take(&mut words.words),
        },
        "replay" => replay(&mut words)?,
        "hang" => hang(&mut words)?,
        "bench" => bench(&mut words)?,
        _ => return Err(CliError::Unknown(group)),
    };
    words.done()?;
    Ok(Invocation { game, command })
}

fn pkg(words: &mut Words) -> Result<Command, CliError> {
    let package = words.option("--package")?.map(PathBuf::from);
    let action = match words.command("a package command")?.as_str() {
        "info" => PkgAction::Info,
        "list" => PkgAction::List {
            filter: words.option("--filter")?,
            sort: match words.option("--sort")?.as_deref() {
                None | Some("path") => SortBy::Path,
                Some("size") => SortBy::Size,
                Some("offset") => SortBy::Offset,
                Some(other) => return Err(CliError::Unknown(other.to_owned())),
            },
        },
        "extract" => PkgAction::Extract {
            out: PathBuf::from(
                words
                    .option("--out")?
                    .unwrap_or_else(|| "extracted".to_owned()),
            ),
            verbose: words.flag(&["--verbose", "-v"]),
            globs: words.rest("a pattern to extract")?,
        },
        "cat" => PkgAction::Cat {
            path: words.next("a package path")?,
        },
        "verify" => PkgAction::Verify,
        "stats" => PkgAction::Stats,
        other => return Err(CliError::Unknown(other.to_owned())),
    };
    Ok(Command::Pkg { package, action })
}

fn settings(words: &mut Words) -> Result<Command, CliError> {
    let exe = words.option("--exe")?.map(PathBuf::from);
    let file = words.option("--file")?.map(PathBuf::from);
    let message = words
        .option("--message")?
        .unwrap_or_else(|| "VideoSettings".to_owned());
    let action = match words.command("a settings command")?.as_str() {
        "show" => SettingsAction::Show,
        "set" => SettingsAction::Set {
            assignments: words
                .rest("a path=value to set")?
                .into_iter()
                .map(|word| match word.split_once('=') {
                    Some((path, value)) => Ok((path.to_owned(), value.to_owned())),
                    None => Err(CliError::Assignment(word)),
                })
                .collect::<Result<_, _>>()?,
        },
        "restore" => SettingsAction::Restore {
            backup: words.maybe_next()?.map(PathBuf::from),
        },
        other => return Err(CliError::Unknown(other.to_owned())),
    };
    Ok(Command::Settings {
        exe,
        file,
        message,
        action,
    })
}

fn exe(words: &mut Words) -> Result<Command, CliError> {
    let exe = words.option("--exe")?.map(PathBuf::from);
    let action = match words.command("an exe command")?.as_str() {
        "stamp" => ExeAction::Stamp,
        "strings" => ExeAction::Strings {
            needle: words.next("the text to find")?,
        },
        "flag" => ExeAction::Flag {
            name: words.next("a flag's name")?,
        },
        "refs" => ExeAction::Refs {
            rva: rva(&words.next("an RVA")?)?,
        },
        "callers" => ExeAction::Callers {
            rva: rva(&words.next("a function's RVA")?)?,
        },
        "rtti" => ExeAction::Rtti {
            vtable: rva(&words.next("a vtable's RVA")?)?,
        },
        "flags" => ExeAction::Flags {
            filter: words.maybe_next()?,
        },
        "bytes" => ExeAction::Bytes {
            rva: rva(&words.next("an RVA")?)?,
            len: number(&words.next("a byte count")?, 10)?,
        },
        other => return Err(CliError::Unknown(other.to_owned())),
    };
    Ok(Command::Exe { exe, action })
}

fn replay(words: &mut Words) -> Result<Command, CliError> {
    let again = words.option("--again")?.map(PathBuf::from);
    let out = words.option("--out")?.map(PathBuf::from);
    let old = PathBuf::from(words.next("the old pass's folder")?);
    let new = PathBuf::from(words.next("the new pass's folder")?);
    Ok(Command::Replay {
        out: out.unwrap_or_else(|| new.join("compared")),
        old,
        new,
        again,
    })
}

fn hang(words: &mut Words) -> Result<Command, CliError> {
    let pid = words
        .option("--pid")?
        .map(|pid| number(&pid, 10))
        .transpose()?;
    let dump = words.option("--dump")?.map(PathBuf::from);
    let target = match (pid, dump) {
        (Some(pid), _) => HangTarget::Process(pid),
        (None, Some(dump)) => HangTarget::Dump(dump),
        (None, None) => HangTarget::Running,
    };
    Ok(Command::Hang {
        target,
        out: PathBuf::from(words.option("--out")?.unwrap_or_else(|| "hang".to_owned())),
        cdb: words.option("--cdb")?.map(PathBuf::from),
    })
}

fn bench(words: &mut Words) -> Result<Command, CliError> {
    let folder = words
        .option("--folder")?
        .unwrap_or_else(|| "logs/bench".to_owned());
    let action = match words.command("a bench command")?.as_str() {
        "add" => BenchAction::Add {
            pix: words.option("--pix")?.map(PathBuf::from),
            capture: PathBuf::from(words.next("a capture")?),
            name: words.next("a name for the frame")?,
        },
        "run" => {
            let swap = words
                .option("--swap")?
                .ok_or(CliError::Missing("--swap SHADER=FILE"))?;
            let Some((shader, file)) = swap.split_once('=') else {
                return Err(CliError::Assignment(swap));
            };
            BenchAction::Run {
                shader: shader.to_owned(),
                file: PathBuf::from(file),
                frames: {
                    words.refuse_options()?;
                    std::mem::take(&mut words.words)
                },
            }
        }
        other => return Err(CliError::Unknown(other.to_owned())),
    };
    Ok(Command::Bench {
        folder: PathBuf::from(folder),
        action,
    })
}

/// An RVA in hex, with or without `0x`.
fn rva(text: &str) -> Result<u32, CliError> {
    number(text.trim_start_matches("0x"), 16)
}

fn number<T: TryFrom<u64>>(text: &str, radix: u32) -> Result<T, CliError> {
    u64::from_str_radix(text, radix)
        .ok()
        .and_then(|value| T::try_from(value).ok())
        .ok_or_else(|| CliError::Number(text.to_owned()))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn parse_words(words: &str) -> Result<Invocation, CliError> {
        parse(words.split_whitespace().map(str::to_owned))
    }

    #[test]
    fn a_package_listing_takes_its_filter_and_sort() {
        assert_eq!(
            parse_words("pkg list --filter *eifel* --sort size").unwrap(),
            Invocation {
                game: None,
                command: Command::Pkg {
                    package: None,
                    action: PkgAction::List {
                        filter: Some("*eifel*".to_owned()),
                        sort: SortBy::Size,
                    },
                },
            }
        );
    }

    #[test]
    fn the_game_folder_can_come_before_the_group() {
        let invocation = parse_words("--game D:\\Games\\ACE pkg info").unwrap();
        assert_eq!(invocation.game, Some(PathBuf::from("D:\\Games\\ACE")));
        assert_eq!(
            invocation.command,
            Command::Pkg {
                package: None,
                action: PkgAction::Info,
            }
        );
    }

    #[test]
    fn extract_takes_every_glob_and_its_folder() {
        assert_eq!(
            parse_words("pkg extract *.texture *.scene --out x -v")
                .unwrap()
                .command,
            Command::Pkg {
                package: None,
                action: PkgAction::Extract {
                    globs: vec!["*.texture".to_owned(), "*.scene".to_owned()],
                    out: PathBuf::from("x"),
                    verbose: true,
                },
            }
        );
    }

    #[test]
    fn extract_writes_to_extracted_by_default() {
        assert_eq!(
            parse_words("pkg extract a").unwrap().command,
            Command::Pkg {
                package: None,
                action: PkgAction::Extract {
                    globs: vec!["a".to_owned()],
                    out: PathBuf::from("extracted"),
                    verbose: false,
                },
            }
        );
    }

    #[test]
    fn settings_set_splits_each_assignment_at_its_first_equals() {
        assert_eq!(
            parse_words("settings set graphics.grass=GrassDensity_High a.b=x=y")
                .unwrap()
                .command,
            Command::Settings {
                exe: None,
                file: None,
                message: "VideoSettings".to_owned(),
                action: SettingsAction::Set {
                    assignments: vec![
                        ("graphics.grass".to_owned(), "GrassDensity_High".to_owned()),
                        ("a.b".to_owned(), "x=y".to_owned()),
                    ],
                },
            }
        );
    }

    #[test]
    fn an_assignment_without_equals_is_refused() {
        assert!(matches!(
            parse_words("settings set graphics.grass"),
            Err(CliError::Assignment(_))
        ));
    }

    #[test]
    fn exe_commands_read_rvas_in_hex_with_or_without_0x() {
        assert_eq!(
            parse_words("exe callers 0x1e844b0").unwrap().command,
            Command::Exe {
                exe: None,
                action: ExeAction::Callers { rva: 0x1E8_44B0 },
            }
        );
        assert_eq!(
            parse_words("exe bytes 1e82bc5 13").unwrap().command,
            Command::Exe {
                exe: None,
                action: ExeAction::Bytes {
                    rva: 0x1E8_2BC5,
                    len: 13,
                },
            }
        );
    }

    #[test]
    fn exe_flag_takes_a_flags_name() {
        assert_eq!(
            parse_words("exe flag tile_pool_mb").unwrap().command,
            Command::Exe {
                exe: None,
                action: ExeAction::Flag {
                    name: "tile_pool_mb".to_owned(),
                },
            }
        );
    }

    #[test]
    fn a_bad_rva_is_refused_by_name() {
        assert!(matches!(
            parse_words("exe refs zz"),
            Err(CliError::Number(text)) if text == "zz"
        ));
    }

    #[test]
    fn frames_takes_a_folder_a_pid_and_stretches() {
        assert_eq!(
            parse_words("frames logs\\pools-4 --pid 144964 fr=21:41:46-21:44:14")
                .unwrap()
                .command,
            Command::Frames {
                session: PathBuf::from("logs\\pools-4"),
                pid: Some(144_964),
                stretches: vec!["fr=21:41:46-21:44:14".to_owned()],
            }
        );
    }

    #[test]
    fn steps_takes_a_folder_a_pid_and_stretches() {
        assert_eq!(
            parse_words("steps logs\\timing-1 fr=21:41:46-21:44:14 nur=21:50:00-21:52:00 --pid 7")
                .unwrap()
                .command,
            Command::Steps {
                session: PathBuf::from("logs\\timing-1"),
                pid: Some(7),
                stretches: vec![
                    "fr=21:41:46-21:44:14".to_owned(),
                    "nur=21:50:00-21:52:00".to_owned()
                ],
            }
        );
        assert_eq!(
            parse_words("steps logs\\timing-1").unwrap().command,
            Command::Steps {
                session: PathBuf::from("logs\\timing-1"),
                pid: None,
                stretches: Vec::new(),
            }
        );
    }

    #[test]
    fn a_bench_frame_is_added_from_a_capture_under_a_name() {
        assert_eq!(
            parse_words("bench add a.wpix free-roam").unwrap().command,
            Command::Bench {
                folder: PathBuf::from("logs/bench"),
                action: BenchAction::Add {
                    capture: PathBuf::from("a.wpix"),
                    name: "free-roam".to_owned(),
                    pix: None,
                },
            }
        );
        assert_eq!(
            parse_words("bench --folder x add a.wpix rain --pix p.exe")
                .unwrap()
                .command,
            Command::Bench {
                folder: PathBuf::from("x"),
                action: BenchAction::Add {
                    capture: PathBuf::from("a.wpix"),
                    name: "rain".to_owned(),
                    pix: Some(PathBuf::from("p.exe")),
                },
            }
        );
        for (words, missing) in [
            ("bench", "a bench command"),
            ("bench add", "a capture"),
            ("bench add a.wpix", "a name for the frame"),
        ] {
            assert!(
                matches!(parse_words(words), Err(CliError::Missing(what)) if what == missing),
                "{words}"
            );
        }
    }

    #[test]
    fn a_bench_run_takes_the_shader_to_swap_and_the_frames() {
        let run = |frames: &[&str]| Command::Bench {
            folder: PathBuf::from("logs/bench"),
            action: BenchAction::Run {
                shader: "Cull".to_owned(),
                file: PathBuf::from("a=b.dxil"),
                frames: frames.iter().map(|&name| name.to_owned()).collect(),
            },
        };
        assert_eq!(
            parse_words("bench run --swap Cull=a=b.dxil")
                .unwrap()
                .command,
            run(&[])
        );
        assert_eq!(
            parse_words("bench run rain night --swap Cull=a=b.dxil")
                .unwrap()
                .command,
            run(&["rain", "night"])
        );
        assert!(matches!(
            parse_words("bench run"),
            Err(CliError::Missing("--swap SHADER=FILE"))
        ));
        assert!(matches!(
            parse_words("bench run --swap Cull"),
            Err(CliError::Assignment(word)) if word == "Cull"
        ));
        for unknown in ["bench play", "bench run --swap A=b --fast"] {
            assert!(matches!(parse_words(unknown), Err(CliError::Unknown(_))));
        }
    }

    #[test]
    fn hang_takes_a_pid_or_a_dump_and_an_output_folder() {
        assert_eq!(
            parse_words("hang --pid 113360 --out logs\\hang")
                .unwrap()
                .command,
            Command::Hang {
                target: HangTarget::Process(113_360),
                out: PathBuf::from("logs\\hang"),
                cdb: None,
            }
        );
        assert_eq!(
            parse_words("hang --dump a.dmp").unwrap().command,
            Command::Hang {
                target: HangTarget::Dump(PathBuf::from("a.dmp")),
                out: PathBuf::from("hang"),
                cdb: None,
            }
        );
    }

    #[test]
    fn hang_with_neither_a_pid_nor_a_dump_finds_the_running_game() {
        assert_eq!(
            parse_words("hang").unwrap().command,
            Command::Hang {
                target: HangTarget::Running,
                out: PathBuf::from("hang"),
                cdb: None,
            }
        );
    }

    #[test]
    fn texture_takes_one_package_path() {
        assert_eq!(
            parse_words("texture content\\a\\b").unwrap().command,
            Command::Texture {
                package: None,
                name: "content\\a\\b".to_owned(),
            }
        );
    }

    #[test]
    fn replay_takes_two_passes_and_a_second_of_the_old_version() {
        assert_eq!(
            parse_words("replay a/replay-1 b/replay-1").unwrap().command,
            Command::Replay {
                old: PathBuf::from("a/replay-1"),
                new: PathBuf::from("b/replay-1"),
                again: None,
                out: PathBuf::from("b/replay-1").join("compared"),
            }
        );
        assert_eq!(
            parse_words("replay a b --again c --out d").unwrap().command,
            Command::Replay {
                old: PathBuf::from("a"),
                new: PathBuf::from("b"),
                again: Some(PathBuf::from("c")),
                out: PathBuf::from("d"),
            }
        );
        assert!(matches!(
            parse_words("replay a"),
            Err(CliError::Missing("the new pass's folder"))
        ));
        assert!(matches!(
            parse_words("replay a b c"),
            Err(CliError::Unknown(word)) if word == "c"
        ));
    }

    #[test]
    fn an_unknown_group_or_command_and_a_missing_argument_are_refused() {
        assert!(matches!(parse_words("nope"), Err(CliError::Unknown(word)) if word == "nope"));
        assert!(matches!(parse_words("pkg nope"), Err(CliError::Unknown(word)) if word == "nope"));
        assert!(matches!(
            parse_words("pkg cat"),
            Err(CliError::Missing("a package path"))
        ));
        assert!(matches!(
            parse_words(""),
            Err(CliError::Missing("a command group"))
        ));
    }

    #[test]
    fn an_option_without_its_value_is_refused() {
        assert!(matches!(
            parse_words("pkg list --filter"),
            Err(CliError::OptionValue(name)) if name == "--filter"
        ));
    }

    #[test]
    fn an_unknown_option_and_leftover_words_are_refused() {
        assert!(matches!(
            parse_words("pkg info --nope 1"),
            Err(CliError::Unknown(word)) if word == "--nope"
        ));
        assert!(matches!(
            parse_words("pkg info extra"),
            Err(CliError::Unknown(word)) if word == "extra"
        ));
    }

    #[test]
    fn an_unknown_option_where_a_word_belongs_is_refused_not_taken() {
        assert!(matches!(
            parse_words("pkg cat --nope"),
            Err(CliError::Unknown(word)) if word == "--nope"
        ));
        assert!(matches!(
            parse_words("pkg extract --nope"),
            Err(CliError::Unknown(word)) if word == "--nope"
        ));
        assert!(matches!(
            parse_words("settings restore --nope"),
            Err(CliError::Unknown(word)) if word == "--nope"
        ));
        assert!(matches!(
            parse_words("pkg --nope info"),
            Err(CliError::Unknown(word)) if word == "--nope"
        ));
    }

    #[test]
    fn settings_options_and_restore() {
        assert_eq!(
            parse_words("settings --file s.bin --message AudioSettingsData restore old.bak")
                .unwrap()
                .command,
            Command::Settings {
                exe: None,
                file: Some(PathBuf::from("s.bin")),
                message: "AudioSettingsData".to_owned(),
                action: SettingsAction::Restore {
                    backup: Some(PathBuf::from("old.bak")),
                },
            }
        );
    }
}
