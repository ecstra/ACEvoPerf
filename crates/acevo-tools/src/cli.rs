//! The command line, read by hand: a group, a command and its arguments,
//! with options anywhere after the group as `--name value` or `--flag`.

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
            parse_words("pkg extract *.texture *.scene --out x -v").unwrap().command,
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
    fn hang_takes_a_pid_or_a_dump_and_an_output_folder() {
        assert_eq!(
            parse_words("hang --pid 113360 --out logs\\hang").unwrap().command,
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
    fn an_unknown_group_or_command_and_a_missing_argument_are_refused() {
        assert!(matches!(parse_words("nope"), Err(CliError::Unknown(word)) if word == "nope"));
        assert!(matches!(parse_words("pkg nope"), Err(CliError::Unknown(word)) if word == "nope"));
        assert!(matches!(parse_words("pkg cat"), Err(CliError::Missing("a package path"))));
        assert!(matches!(parse_words(""), Err(CliError::Missing("a command group"))));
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
