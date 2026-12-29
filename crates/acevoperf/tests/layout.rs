//! What each crate of the workspace may use. The bindings to Windows stay in
//! the lowest one, the tools of test builds stay out of all that a player
//! gets, and no group of fixes uses another, so each can be read, changed and
//! taken out by itself. A crate that is not on this list fails too.

#![expect(
    clippy::unwrap_used,
    reason = "a file of tests, whose helpers fail as the tests do"
)]

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

/// The bindings to Windows and to the memory allocator, which only the crates
/// that name them here may use.
const BINDINGS: [&str; 2] = ["windows-sys", "libmimalloc-sys"];

/// What every group of fixes may use of ours.
const FOR_FIXES: &[&str] = &["acevo-core", "acevo-hook"];

/// What a crate may use of ours and of the bindings, where it is on the list.
/// `groups` are the crates in `crates/features`.
fn may_use(name: &str, groups: &[String]) -> Option<Vec<String>> {
    let named = |names: &[&str]| Some(names.iter().map(ToString::to_string).collect());
    match name {
        "xtask" | "acevo-core" | "base" => named(&[]),
        "loader" => named(&["windows-sys"]),
        "engine" => named(&["base", "windows-sys"]),
        "game" => named(&["base", "engine"]),
        "acevo-sys" => named(&["engine"]),
        "acevo-hook" => named(&[
            "acevo-core",
            "acevo-sys",
            "engine",
            "game",
            "libmimalloc-sys",
        ]),
        "acevo-diag" | "acevo-testbench" | "acevo-tools" => named(FOR_FIXES),
        "acevoperf" => {
            let mut all = groups.to_vec();
            let own = ["acevo-core", "acevo-hook", "acevo-diag", "acevo-testbench"];
            all.extend(own.map(str::to_owned));
            Some(all)
        }
        group if groups.iter().any(|own| own == group) => named(FOR_FIXES),
        _ => None,
    }
}

/// Every crate by its name, with what its manifest names under dependencies.
type Crates = BTreeMap<String, Vec<String>>;

/// The crates in a folder. Each has the name of its own folder.
fn crates_in(folder: &str) -> Crates {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut crates = Crates::new();
    for entry in fs::read_dir(root.join(folder)).unwrap() {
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
fn a_use_against_the_list_is_found() {
    let groups = ["ground".to_owned(), "loading".to_owned()];
    let crates: Crates = [
        ("acevo-core", vec!["thiserror"]),
        ("acevo-diag", vec!["acevo-core"]),
        ("acevoperf", vec!["ground", "loading", "acevo-diag"]),
        ("ground", vec!["acevo-core", "loading", "windows-sys"]),
        ("loader", vec!["windows-sys", "acevo-core"]),
        ("loading", vec!["acevo-diag", "thiserror"]),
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
            "loader uses acevo-core",
            "loading uses acevo-diag",
            "new-one is not on the list",
        ]
    );
}

#[test]
fn the_manifest_reader_finds_names_in_every_dependency_form() {
    let manifest = "[package]\nname = \"acevo-x\"\n\n[dependencies]\nacevo-core.workspace = true\n\
                    thiserror = \"2\"\nwindows-sys = { version = \"1\" }\n\n[dev-dependencies]\nacevo-diag = \"0\"\n";
    let (name, dependencies) = read_manifest(manifest);
    assert_eq!(name, "acevo-x");
    assert_eq!(dependencies, ["acevo-core", "thiserror", "windows-sys"]);
}
