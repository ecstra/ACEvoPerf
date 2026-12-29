//! What each crate of the workspace may use, where unsafe code may stand, and
//! that no fix uses another. The bindings to Windows stay in the lowest crate,
//! the tools of test builds stay out of all that a player gets, and each fix
//! can be read, changed and taken out by itself. A crate that is not on this
//! list fails too.

#![expect(
    clippy::unwrap_used,
    reason = "a file of tests, whose helpers fail as the tests do"
)]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// The bindings to Windows and to the memory allocator, which only the crates
/// that name them here may use.
const BINDINGS: [&str; 2] = ["windows-sys", "libmimalloc-sys"];

/// What a crate may use of ours and of the bindings, where it is on the list.
/// `groups` are the crates in `crates/features`.
fn may_use(name: &str, groups: &[String]) -> Option<Vec<String>> {
    let named = |names: &[&str]| names.iter().map(ToString::to_string).collect::<Vec<_>>();
    let with_groups = |names: &[&str]| [named(names), groups.to_vec()].concat();
    Some(match name {
        "xtask" | "base" | "version-info" => named(&[]),
        // for its build script, as in the mod's own
        "loader" => named(&["windows-sys", "version-info"]),
        "engine" => named(&["base", "windows-sys"]),
        "game" | "tools" => named(&["base", "engine"]),
        "lab" => with_groups(&["base", "engine", "game"]),
        "acevoperf" => with_groups(&["base", "engine", "lab", "version-info"]),
        // its allocator is all of one fix
        "loading" => named(&["base", "engine", "game", "libmimalloc-sys"]),
        group if groups.iter().any(|own| own == group) => named(&["base", "engine", "game"]),
        _ => return None,
    })
}

/// Whether unsafe code may stand in a file, by its path in `crates`. The first
/// two are the wrappers over Windows and the DLL that has none of them, the
/// rest the hooks into the game.
fn may_be_unsafe(path: &[&str]) -> bool {
    match path {
        ["engine" | "loader" | "game", ..]
        | ["lab", "src", "hook" | "hook.rs", ..]
        | ["features", _, "src", "shared", ..]
        | ["features", _, "src", _, "hook" | "hook.rs", ..]
        // runs a fix's shaders on Windows' software graphics card for its tests
        | ["features", _, "src", _, "shader", "tests", ..]
        // the four functions the game calls
        | ["acevoperf", "src", "lib.rs"] => true,
        _ => false,
    }
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Every crate by its name, with what its manifest names under dependencies.
type Crates = BTreeMap<String, Vec<String>>;

/// The crates in a folder. Each has the name of its own folder.
fn crates_in(folder: &str) -> Crates {
    let mut crates = Crates::new();
    for entry in fs::read_dir(root().join(folder)).unwrap() {
        let entry = entry.unwrap();
        let Ok(text) = fs::read_to_string(entry.path().join("Cargo.toml")) else {
            continue;
        };
        let (name, uses) = read_manifest(&text);
        assert_eq!(name, entry.file_name().to_string_lossy());
        crates.insert(name, uses);
    }
    crates
}

/// The package name and the dependency names of one manifest, leaving out
/// what only its tests use.
fn read_manifest(text: &str) -> (String, Vec<String>) {
    let mut name = String::new();
    let mut dependencies = Vec::new();
    let mut section = String::new();
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            line.clone_into(&mut section);
            continue;
        }
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let key = line.split(['=', '.', ' ']).next().unwrap().to_owned();
        if section == "[package]" && key == "name" {
            line.split('"').nth(1).unwrap().clone_into(&mut name);
        } else if section.ends_with("dependencies]") && !section.ends_with("dev-dependencies]") {
            dependencies.push(key);
        }
    }
    (name, dependencies)
}

/// Every use that is not on the list, by these crates and these groups.
fn against(crates: &Crates, groups: &[String]) -> Vec<String> {
    let is_ours = |name: &String| crates.contains_key(name) || BINDINGS.contains(&name.as_str());
    let mut against = Vec::new();
    for (name, uses) in crates {
        let Some(allowed) = may_use(name, groups) else {
            against.push(format!("{name} is not on the list"));
            continue;
        };
        for used in uses {
            if is_ours(used) && !allowed.contains(used) {
                against.push(format!("{name} uses {used}"));
            }
        }
    }
    against
}

/// Every file of code under a folder, by the parts of its path from there.
fn code_in(folder: &Path) -> Vec<(Vec<String>, String)> {
    let mut files = Vec::new();
    let mut left = vec![(Vec::new(), folder.to_path_buf())];
    while let Some((parts, folder)) = left.pop() {
        for entry in fs::read_dir(folder).unwrap() {
            let entry = entry.unwrap();
            let mut parts = parts.clone();
            parts.push(entry.file_name().to_string_lossy().into_owned());
            if entry.file_type().unwrap().is_dir() {
                left.push((parts, entry.path()));
            } else if entry.path().extension().is_some_and(|end| end == "rs") {
                files.push((parts, fs::read_to_string(entry.path()).unwrap()));
            }
        }
    }
    files
}

/// The modules of its own crate a file names, each `crate::` and the word
/// behind it.
fn names_in_crate(text: &str) -> Vec<&str> {
    text.split("crate::")
        .skip(1)
        .map(|rest| {
            let end = rest.find(|letter: char| !letter.is_alphanumeric() && letter != '_');
            rest.split_at(end.unwrap_or(rest.len())).0
        })
        .collect()
}

#[test]
fn every_crate_uses_only_what_it_may() {
    let features = crates_in("crates/features");
    let groups: Vec<String> = features.keys().cloned().collect();
    assert_eq!(
        groups,
        [
            "loading",
            "physics",
            "rendering",
            "terrain",
            "textures",
            "vram"
        ]
    );
    let mut crates = crates_in("crates");
    crates.extend(features);
    crates.extend(crates_in("."));
    assert!(crates.contains_key("xtask") && crates.contains_key("loader"));
    assert_eq!(against(&crates, &groups), [""; 0]);
}

#[test]
fn unsafe_code_stands_in_the_hooks_alone() {
    // the workspace refuses it everywhere, so whoever has it asks for it
    let asks: Vec<_> = code_in(&root().join("crates"))
        .into_iter()
        // in two, so this file is not one of them
        .filter(|(_, text)| text.contains(concat!("unsafe", "_code,")))
        .map(|(parts, _)| parts)
        .collect();
    assert!(asks.len() > 20, "{asks:?}");
    let elsewhere: Vec<String> = asks
        .iter()
        .filter(|parts| !may_be_unsafe(&parts.iter().map(String::as_str).collect::<Vec<_>>()))
        .map(|parts| parts.join("/"))
        .collect();
    assert_eq!(elsewhere, [""; 0]);
}

#[test]
fn no_fix_uses_another() {
    let mut seen = 0;
    for (parts, text) in code_in(&root().join("crates/features")) {
        let [_, _, own, ..] = parts.as_slice() else {
            continue;
        };
        let own = own.trim_end_matches(".rs");
        // the list of the group's fixes
        if own == "lib" {
            continue;
        }
        seen += 1;
        for named in names_in_crate(&text) {
            assert!(
                named == own || named == "shared",
                "{} uses {named}",
                parts.join("/")
            );
        }
    }
    assert!(seen > 100, "{seen}");
}

#[test]
fn a_use_against_the_list_is_found() {
    let groups = ["ground".to_owned(), "loading".to_owned()];
    let crates: Crates = [
        ("base", vec!["thiserror"]),
        ("lab", vec!["base", "ground"]),
        ("acevoperf", vec!["ground", "loading", "lab"]),
        ("ground", vec!["base", "loading", "windows-sys"]),
        ("loader", vec!["windows-sys", "base"]),
        ("loading", vec!["lab", "thiserror", "libmimalloc-sys"]),
        ("new-one", vec![]),
    ]
    .into_iter()
    .map(|(name, uses)| {
        (
            name.to_owned(),
            uses.into_iter().map(str::to_owned).collect(),
        )
    })
    .collect();
    assert_eq!(
        against(&crates, &groups),
        [
            "ground uses loading",
            "ground uses windows-sys",
            "loader uses base",
            "loading uses lab",
            "new-one is not on the list",
        ]
    );
}

#[test]
fn unsafe_code_outside_a_hook_is_found() {
    for allowed in [
        &["features", "terrain", "src", "culling", "hook.rs"][..],
        &["features", "terrain", "src", "culling", "hook", "lists.rs"],
        &["features", "terrain", "src", "shared", "loads.rs"],
        &["lab", "src", "hook", "jobs.rs"],
        &["engine", "src", "patch.rs"],
    ] {
        assert!(may_be_unsafe(allowed), "{allowed:?}");
    }
    for refused in [
        &["features", "terrain", "src", "culling.rs"][..],
        &["features", "terrain", "src", "culling", "ledger.rs"],
        &["features", "terrain", "src", "culling", "places.rs"],
        &["lab", "src", "record", "steps.rs"],
        &["acevoperf", "src", "fixes.rs"],
        &["base", "src", "log.rs"],
        &["tools", "src", "main.rs"],
    ] {
        assert!(!may_be_unsafe(refused), "{refused:?}");
    }
}

#[test]
fn the_modules_a_file_names_are_read_out_of_it() {
    let text = "use crate::shared::tiles;\nuse crate::{Unknown};\nlet x = crate::culling::hook();";
    assert_eq!(names_in_crate(text), ["shared", "", "culling"]);
}

#[test]
fn the_manifest_reader_finds_names_in_every_dependency_form() {
    let manifest = "[package]\nname = \"one\"\n\n[dependencies]\nbase.workspace = true\n\
                    thiserror = \"2\"\nwindows-sys = { version = \"1\" }\n\n[dev-dependencies]\nlab = \"0\"\n";
    let (name, dependencies) = read_manifest(manifest);
    assert_eq!(name, "one");
    assert_eq!(dependencies, ["base", "thiserror", "windows-sys"]);
}
