use std::fs;
use std::path::PathBuf;

use super::*;

/// The fixes that are off by this text, each with its group.
fn off_by(text: &str) -> Vec<String> {
    off_in(&Settings::read(text).0)
}

fn off_in(settings: &Settings) -> Vec<String> {
    let fixes = fixes_in_groups();
    let off = fixes.filter(|(group, fix)| !settings.is_on(group.name, fix.name));
    off.map(|(group, fix)| format!("{}/{}", group.name, fix.name))
        .collect()
}

/// The numbers of the lines this text has wrong, none where it has none.
fn wrong_in(text: &str) -> Vec<usize> {
    let (_, mistakes) = Settings::read(text);
    mistakes.into_iter().map(|mistake| mistake.number).collect()
}

#[test]
fn everything_is_on_where_the_file_says_nothing_else() {
    for text in [
        "",
        "\n \r\n",
        "# culling = false\n",
        "[rendering]\n",
        &text(),
    ] {
        assert_eq!(off_by(text), [""; 0], "by {text:?}");
        assert_eq!(wrong_in(text), [0; 0], "by {text:?}");
        assert_eq!(Settings::read(text).0.off_line(), None);
    }
}

#[test]
fn a_fix_and_no_other_goes_off_by_its_own_line() {
    for (group, fix) in fixes_in_groups() {
        let text = format!("[{}]\n{} = false\n", group.name, fix.name);
        let name = format!("{}/{}", group.name, fix.name);
        assert_eq!(off_by(&text), [name.as_str()]);
        assert_eq!(
            Settings::read(&text).0.off_line(),
            Some(format!("switched off in acevoperf.toml: {name}"))
        );
    }
}

#[test]
fn a_group_goes_off_whole_whatever_its_lines_say() {
    for group in &GROUPS {
        let text = format!(
            "[{}]\nenabled = false\n{} = true\n",
            group.name, group.fixes[0].name
        );
        let fixes = group.fixes.iter();
        let expected: Vec<_> = fixes
            .map(|fix| format!("{}/{}", group.name, fix.name))
            .collect();
        assert_eq!(off_by(&text), expected);
        let on_again = text.replace("enabled = false", "enabled = false\nenabled = true");
        assert_eq!(off_by(&on_again), [""; 0]);
    }
}

#[test]
fn a_name_counts_in_its_own_section() {
    assert_eq!(
        off_by("[loading]\nmultithreading = false\n[rendering]\nmultithreading = true\n"),
        ["loading/multithreading"]
    );
    assert_eq!(
        off_by("[rendering]\nmultithreading = false\n[terrain]\nculling = false\n"),
        ["terrain/culling", "rendering/multithreading"]
    );
}

#[test]
fn a_line_is_read_as_people_write_it() {
    for line in [
        "culling=false",
        "  culling  =  false  ",
        "culling = False",
        "culling = \"false\"",
        "culling = false# not for me",
        "culling = false\r",
        "culling = true\nculling = false",
    ] {
        let text = format!("\u{feff}[terrain] # the map\n{line}");
        assert_eq!(off_by(&text), ["terrain/culling"], "by {line:?}");
        assert_eq!(wrong_in(&text), [0; 0], "by {line:?}");
    }
}

#[test]
fn a_line_that_is_wrong_is_skipped_and_the_rest_counts() {
    let rest = "[vram]\nbatched-uploads = false\n";
    for (text, wrong) in [
        ("[terrain]\nculing = false\n", &[2][..]),
        ("[terrain]\nculling = no\nculling\n= false\n", &[2, 3, 4]),
        // a name of another section, and one before any
        ("[physics]\n\nculling = false\n", &[3]),
        ("culling = false\n[terrain]\n", &[1]),
        // what stands in a section nobody knows is not told apart
        (
            "[clouds]\nenabled = false\n[terrain]\nculling = 0\n",
            &[1, 4],
        ),
        ("[terrain\nculling = false\n", &[1]),
    ] {
        assert_eq!(wrong_in(text), wrong, "{text:?}");
        assert_eq!(off_by(text), [""; 0], "{text:?}");
        let with_rest = format!("{text}{rest}");
        assert_eq!(wrong_in(&with_rest), wrong, "{with_rest:?}");
        assert_eq!(
            off_by(&with_rest),
            ["vram/batched-uploads"],
            "{with_rest:?}"
        );
    }
}

#[test]
fn the_box_names_the_lines_without_their_notes() {
    let box_of = |text: &str| mistakes_told(&Settings::read(text).1);
    assert_eq!(
        box_of("[terrain]\n  culing = false      # no hills\n"),
        "acevoperf.toml has a mistake:\n\n\
         Line 2: culing = false\n\n\
         ACEvoPerf skips this line and uses the rest.\n\n\
         To fix it, edit the file and restart the game.\n\
         To reset it, delete the file."
    );
    let five = "a\nb\nc\nd\ne\n";
    assert_eq!(
        box_of(five),
        "acevoperf.toml has 5 mistakes:\n\n\
         Line 1: a\nLine 2: b\nLine 3: c\nand 2 more\n\n\
         ACEvoPerf skips these lines and uses the rest.\n\n\
         To fix it, edit the file and restart the game.\n\
         To reset it, delete the file."
    );
    // a line without end does not make a box without end
    let long = box_of(&"ü".repeat(5_000));
    assert!(long.contains(&format!("Line 1: {}...\n", "ü".repeat(60))));
}

/// A folder of this test's own, empty.
fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("acevoperf-{name}-{}", std::process::id()));
    if folder.exists() {
        fs::remove_dir_all(&folder).unwrap();
    }
    fs::create_dir_all(&folder).unwrap();
    folder
}

#[test]
fn a_missing_file_is_written_anew_with_everything_on() {
    let folder = folder("missing");
    let first = load(&folder);
    assert_eq!(off_in(&first.settings), [""; 0]);
    assert_eq!(first.tell, None);
    assert_eq!(
        first.log,
        [(
            Level::Info,
            "there was no acevoperf.toml, so a new one was written with everything on".to_owned()
        )]
    );
    // with the line ends a plain Windows editor wants
    let written = fs::read_to_string(folder.join("acevoperf.toml")).unwrap();
    assert_eq!(written, text().replace('\n', "\r\n"));

    let second = load(&folder);
    assert_eq!(off_in(&second.settings), [""; 0]);
    assert!(second.log.is_empty() && second.tell.is_none());
    fs::remove_dir_all(&folder).unwrap();

    // where no file can be written everything is on too
    let nowhere = load(&folder);
    assert_eq!(off_in(&nowhere.settings), [""; 0]);
    assert_eq!(nowhere.tell, None);
    let [(Level::Warning, line)] = &nowhere.log[..] else {
        panic!("{:?}", nowhere.log);
    };
    assert!(line.starts_with("there is no acevoperf.toml and none could be written, "));
    assert!(line.ends_with(", so everything is on"));
}

#[test]
fn a_file_with_a_mistake_is_told_and_the_rest_of_it_counts() {
    let folder = folder("mistake");
    let file = folder.join("acevoperf.toml");

    let wrong = "[terrain]\nculing = false # hills\npreload = false\n";
    fs::write(&file, wrong).unwrap();
    let loaded = load(&folder);
    assert_eq!(off_in(&loaded.settings), ["terrain/preload"]);
    assert_eq!(
        loaded.log,
        [
            (
                Level::Warning,
                "switched off in acevoperf.toml: terrain/preload".to_owned()
            ),
            (
                Level::Warning,
                "line 2 of acevoperf.toml is not understood and skipped: culing = false".to_owned()
            ),
        ]
    );
    let told = mistakes_told(&Settings::read(wrong).1);
    assert_eq!(loaded.tell, Some(told));
    // it is the player's file, so it stays as it is
    assert_eq!(fs::read_to_string(&file).unwrap(), wrong);

    // one saved as something else than plain text
    fs::write(&file, [0xFF, 0xFE, b'[', 0x00]).unwrap();
    let loaded = load(&folder);
    assert_eq!(off_in(&loaded.settings), [""; 0]);
    assert_eq!(
        loaded.tell.unwrap(),
        "acevoperf.toml could not be read.\n\n\
         ACEvoPerf runs with everything on.\n\n\
         To fix it, save the file as plain text (UTF-8) and restart the game.\n\
         To reset it, delete the file."
    );
    let [(Level::Warning, line)] = &loaded.log[..] else {
        panic!("{:?}", loaded.log);
    };
    assert!(line.starts_with("acevoperf.toml could not be read, "));
    assert!(line.ends_with(", so everything is on"));
    fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_fix_that_is_off_is_told_in_the_log() {
    let folder = folder("off");
    let text = "[terrain]\nculling = false\n[physics]\nsmooth-resume = false\n";
    fs::write(folder.join("acevoperf.toml"), text).unwrap();
    let loaded = load(&folder);
    let off = "switched off in acevoperf.toml: terrain/culling, physics/smooth-resume";
    assert_eq!(loaded.log, [(Level::Warning, off.to_owned())]);
    assert_eq!(loaded.tell, None);
    fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn the_file_players_get_is_the_one_written_from_the_list() {
    // git may have written it with Windows line ends
    let shipped = FRESH.replace("\r\n", "\n");
    assert!(
        shipped == text(),
        "crates/acevoperf/acevoperf.toml has to read\n{}",
        text()
    );
    assert!(shipped.is_ascii());
}

#[test]
fn every_name_stands_once_in_its_section() {
    let mut names: Vec<_> = fixes_in_groups()
        .map(|(group, fix)| (group.name, fix.name))
        .collect();
    names.extend(GROUPS.iter().map(|group| (group.name, ENABLED)));
    let count = names.len();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), count);
    // a player reads the lines in one glance
    for (_, fix) in fixes_in_groups() {
        assert!(fix.does.len() < 80, "{}", fix.does);
    }
}
