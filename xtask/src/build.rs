//! Has cargo build the two DLLs, with nothing in them of the machine they are
//! built on.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::Outcome;

/// What a build is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// To play with.
    Player,
    /// To measure with, with the recorders and the test keys.
    Test,
}

/// The root of the repository.
pub(crate) fn root() -> PathBuf {
    let own = Path::new(env!("CARGO_MANIFEST_DIR"));
    own.parent().unwrap_or(own).to_path_buf()
}

/// Where these builds and their files go, apart from cargo's usual ones, which
/// are built with other flags.
pub(crate) fn target() -> PathBuf {
    root().join("target").join("xtask")
}

/// Builds both DLLs and answers the folder they are in.
pub(crate) fn run(kind: Kind) -> Outcome<PathBuf> {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let mut build = Command::new(cargo);
    build
        .current_dir(root())
        .args(["build", "--release", "--locked"])
        .args(["--package", "acevoperf", "--package", "loader"])
        .arg("--target-dir")
        .arg(target())
        .env("CARGO_ENCODED_RUSTFLAGS", flags()?.join("\u{1f}"));
    if kind == Kind::Test {
        build.args(["--features", "acevoperf/diag"]);
    }
    if !build.status()?.success() {
        return Err("the build failed, see above".into());
    }
    Ok(target().join("release"))
}

/// Has the compiler write short names in place of this machine's folders, and
/// the linker the name of the symbol file without its folder.
fn flags() -> Outcome<Vec<String>> {
    let rustc = Command::new("rustc")
        .current_dir(root())
        .args(["--print", "sysroot"])
        .output()?;
    let sysroot = String::from_utf8(rustc.stdout)?;
    let home = std::env::var("CARGO_HOME")
        .or_else(|_unset| std::env::var("USERPROFILE").map(|user| format!("{user}\\.cargo")))?;
    let mut flags: Vec<String> = [
        (sysroot.trim(), "rust"),
        (home.as_str(), "cargo"),
        (&root().display().to_string(), "acevoperf"),
    ]
    .iter()
    .map(|(from, to)| format!("--remap-path-prefix={from}={to}"))
    .collect();
    flags.push("-Clink-arg=/PDBALTPATH:%_PDB%".to_owned());
    Ok(flags)
}
