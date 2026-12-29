//! Names the version of the mod and the commit it is built from. The log's
//! header shows both, and Windows the version in the DLL's properties. A build
//! from a source zip has no git, so its commit is `unknown` and it still builds.

use std::env;
use std::error::Error;
use std::path::Path;
use std::process::Command;

use version_info::Details;

fn main() -> Result<(), Box<dyn Error>> {
    let mut version = env!("CARGO_PKG_VERSION").to_owned();
    if cfg!(feature = "diag") {
        version.push_str(" test build");
    }
    println!("cargo::rustc-env=ACEVO_VERSION={version}");
    let details = Details {
        file: "acevoperf.dll",
        description: "ACEvoPerf",
        version: &version,
    };
    println!(
        "{}",
        version_info::write(&details, Path::new(&env::var("OUT_DIR")?))?
    );
    let commit = git(&["rev-parse", "--short", "HEAD"]).unwrap_or_else(|| "unknown".to_owned());
    println!("cargo::rustc-env=ACEVO_COMMIT={commit}");
    // A new commit moves the branch's ref, and a switch of branch rewrites HEAD.
    if let Some(git_dir) = git(&["rev-parse", "--absolute-git-dir"]) {
        println!("cargo::rerun-if-changed={git_dir}/HEAD");
        println!("cargo::rerun-if-changed={git_dir}/refs");
        println!("cargo::rerun-if-changed={git_dir}/packed-refs");
    }
    Ok(())
}

/// What git prints for `arguments`, where git is there and answers.
fn git(arguments: &[&str]) -> Option<String> {
    let output = Command::new("git").args(arguments).output().ok()?;
    let text = String::from_utf8(output.stdout).ok()?;
    let text = text.trim();
    (output.status.success() && !text.is_empty()).then(|| text.to_owned())
}
