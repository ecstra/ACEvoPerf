use super::*;

/// The same details as in `tests/example.rc`.
fn example() -> Details<'static> {
    Details {
        file: "example.dll",
        description: "Räder",
        version: "1.20.300-dev",
    }
}

#[test]
fn the_details_are_the_ones_microsoft_s_own_compiler_makes() {
    let theirs = include_bytes!("tests/example.res");
    assert_eq!(resource(&example()).unwrap(), theirs);
}

#[test]
fn anything_but_a_plain_version_is_marked_as_no_release() {
    for (version, mark) in [
        ("1.20.300", 0),
        ("1.20.300-dev", 2),
        ("1.20.300 test build", 2),
        ("1.20.300-dev test build", 2),
    ] {
        let details = Details {
            version,
            ..example()
        };
        let resource = resource(&details).unwrap();
        // behind both headers, the first block's own and eight more numbers
        assert_eq!(resource[0x84..0x88], [mark, 0, 0, 0], "{version}");
    }
}

#[test]
fn a_version_windows_cannot_hold_ends_the_build() {
    for version in ["", "0.5", "0.5.0.1", "0.65536.0", "v0.5.0", "0.5.x"] {
        let details = Details {
            version,
            ..example()
        };
        let error = resource(&details).unwrap_err().to_string();
        assert!(error.starts_with(&format!("\"{version}\"")), "{error}");
    }
}

#[test]
fn the_file_lies_where_cargo_is_told() {
    let folder = std::env::temp_dir().join(format!("version-info-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let line = write(&example(), &folder).unwrap();
    let file = line.strip_prefix("cargo::rustc-link-arg-cdylib=").unwrap();
    assert_eq!(std::fs::read(file).unwrap(), resource(&example()).unwrap());
    std::fs::remove_dir_all(&folder).unwrap();
    assert!(write(&example(), &folder).is_err());
}
