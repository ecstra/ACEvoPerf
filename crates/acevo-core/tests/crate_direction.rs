//! The direction the workspace's crates depend in. Raw bindings stay inside
//! the FFI crates, diagnostics stay out of every working crate, and no
//! feature depends on another, so any one of them can be removed alone.

use std::fs;
use std::io;
use std::path::Path;

/// The entry crate, the one crate that wires features and diagnostics in.
const ENTRY: &str = "acevo-dstorage";

/// Whether crate `from` may name crate `to` under its dependencies.
fn allowed(from: &str, to: &str) -> bool {
    match to {
        "windows-sys" => from == "acevo-sys",
        "acevo-sys" | "libmimalloc-sys" => from == "acevo-hook",
        "acevo-core" | "acevo-hook" => true,
        own if own.starts_with("acevo-") => from == ENTRY,
        _ => true,
    }
}

/// Each workspace crate's name and the crates its `[dependencies]` and
/// `[build-dependencies]` name, read from its manifest.
fn workspace_crates() -> io::Result<Vec<(String, Vec<String>)>> {
    let crates_folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut crates = Vec::new();
    for entry in fs::read_dir(crates_folder)? {
        let manifest = entry?.path().join("Cargo.toml");
        if manifest.is_file() {
            crates.push(read_manifest(&fs::read_to_string(manifest)?));
        }
    }
    Ok(crates)
}

/// The package name and the dependency names of one manifest.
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
        let key = line
            .split(['=', '.', ' '])
            .next()
            .unwrap_or_default()
            .to_owned();
        if section == "[package]" && key == "name" {
            line.split('"')
                .nth(1)
                .unwrap_or_default()
                .clone_into(&mut name);
        } else if section.ends_with("dependencies]") && !section.ends_with("dev-dependencies]") {
            dependencies.push(key);
        }
    }
    (name, dependencies)
}

#[test]
fn every_crate_depends_only_in_the_allowed_direction() {
    let crates = workspace_crates().unwrap();
    assert!(crates.iter().any(|(name, _)| name == ENTRY));
    let against: Vec<String> = crates
        .iter()
        .flat_map(|(from, dependencies)| {
            dependencies
                .iter()
                .filter(|to| !allowed(from, to))
                .map(move |to| format!("{from} on {to}"))
        })
        .collect();
    assert!(
        against.is_empty(),
        "dependencies against the direction: {against:?}"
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

#[test]
fn only_the_entry_crate_may_depend_on_diagnostics() {
    assert!(allowed(ENTRY, "acevo-diag"));
    assert!(!allowed("acevo-core", "acevo-diag"));
    assert!(!allowed("acevo-hook", "acevo-diag"));
    assert!(!allowed("acevo-streaming", "acevo-diag"));
}

#[test]
fn no_feature_depends_on_another() {
    assert!(allowed(ENTRY, "acevo-streaming"));
    assert!(!allowed("acevo-dlss", "acevo-streaming"));
    assert!(allowed("acevo-streaming", "acevo-core"));
    assert!(allowed("acevo-streaming", "acevo-hook"));
}

#[test]
fn raw_bindings_stay_inside_the_ffi_crates() {
    assert!(allowed("acevo-sys", "windows-sys"));
    assert!(!allowed("acevo-hook", "windows-sys"));
    assert!(allowed("acevo-hook", "acevo-sys"));
    assert!(!allowed("acevo-core", "acevo-sys"));
    assert!(!allowed(ENTRY, "acevo-sys"));
}
