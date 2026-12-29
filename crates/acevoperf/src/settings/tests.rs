use super::*;

/// The names of the fixes that are off by this text.
fn off_by(text: &str) -> Vec<&'static str> {
    let settings = Settings::read(text);
    all_fixes()
        .map(|fix| fix.name)
        .filter(|name| !settings.is_on(name))
        .collect()
}

/// What the log says of this text.
fn said_of(text: &str) -> Vec<String> {
    Settings::read(text).lines()
}

#[test]
fn everything_is_on_where_the_file_says_nothing_else() {
    for text in ["", "\n \r\n", "# culling = false\n", "[drawing]\n", &text()] {
        assert_eq!(off_by(text), [""; 0], "by {text:?}");
        assert_eq!(said_of(text), [""; 0], "by {text:?}");
    }
}

#[test]
fn a_fix_and_no_other_goes_off_by_its_own_line() {
    for fix in all_fixes() {
        let whole = text();
        let line = format!("\n{} = true", fix.name);
        assert_eq!(whole.matches(&line).count(), 1, "{}", fix.name);
        let changed = whole.replace(&line, &format!("\n{} = false", fix.name));
        let expected: Vec<_> = all_fixes()
            .filter(|other| other.name == fix.name || other.needs == Some(fix.name))
            .map(|other| other.name)
            .collect();
        assert_eq!(off_by(&changed), expected);
    }
}

#[test]
fn a_group_goes_off_whole_whatever_its_lines_say() {
    for group in &GROUPS {
        let text = format!(
            "[{}]\nall = false\n{} = true\n",
            group.name, group.fixes[0].name
        );
        let expected: Vec<_> = group.fixes.iter().map(|fix| fix.name).collect();
        assert_eq!(off_by(&text), expected);
    }
}

#[test]
fn a_fix_whose_need_is_off_is_off_too_and_the_log_says_so() {
    let text = "[video-memory]\nmodel-pieces = false\n";
    assert_eq!(off_by(text), ["model-pieces", "skeletons"]);
    assert_eq!(
        said_of(text),
        [
            "switched off in acevoperf.toml: model-pieces",
            "skeletons needs model-pieces and is off with it"
        ]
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
        "\u{feff}culling = false\r",
        "[drawing] # speed\nculling = false",
        // a name stands for its fix in the wrong section too
        "[driving]\nculling = false",
    ] {
        assert_eq!(off_by(line), ["culling"], "by {line:?}");
    }
    assert_eq!(
        off_by("culling = false\nground-room = false"),
        ["ground-room", "culling"]
    );
}

#[test]
fn a_line_nobody_understands_changes_nothing_and_is_quoted() {
    let text = "[drawing]\nculling = no\nculing = false\n[clouds]\nall = false\nculling\n= false\n";
    assert_eq!(off_by(text), [""; 0]);
    let quoted = |number: usize, line: &str| {
        format!("line {number} of acevoperf.toml is not understood and changes nothing: {line}")
    };
    assert_eq!(
        said_of(text),
        [
            quoted(2, "culling = no"),
            quoted(3, "culing = false"),
            quoted(4, "[clouds]"),
            quoted(5, "all = false"),
            quoted(6, "culling"),
            quoted(7, "= false"),
        ]
    );
}

#[test]
fn the_file_players_get_is_the_one_written_from_the_list() {
    // git may have written it with Windows line ends
    let shipped = include_str!("../../acevoperf.toml").replace("\r\n", "\n");
    assert!(
        shipped == text(),
        "crates/acevoperf/acevoperf.toml has to read\n{}",
        text()
    );
}

#[test]
fn every_fix_and_group_has_a_name_of_its_own_and_every_need_is_there() {
    let mut names: Vec<_> = all_fixes().map(|fix| fix.name).collect();
    names.extend(GROUPS.iter().map(|group| group.name));
    names.push(ALL);
    let count = names.len();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), count);
    let mut before = Vec::new();
    for fix in all_fixes() {
        // what a fix needs starts before it
        assert!(fix.needs.is_none_or(|need| before.contains(&need)));
        before.push(fix.name);
    }
}
