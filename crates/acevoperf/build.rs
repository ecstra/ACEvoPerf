//! Names the commit the mod is built from, which the log's header shows. A
//! build from a source zip has no git, so it says `unknown` and still builds.

use std::process::Command;

fn main() {
    let commit = git(&["rev-parse", "--short", "HEAD"]).unwrap_or_else(|| "unknown".to_owned());
    println!("cargo::rustc-env=ACEVO_COMMIT={commit}");
    // A new commit moves the branch's ref, and a switch of branch rewrites HEAD.
    if let Some(git_dir) = git(&["rev-parse", "--absolute-git-dir"]) {
        println!("cargo::rerun-if-changed={git_dir}/HEAD");
        println!("cargo::rerun-if-changed={git_dir}/refs");
        println!("cargo::rerun-if-changed={git_dir}/packed-refs");
    }
}

/// What git prints for `arguments`, where git is there and answers.
fn git(arguments: &[&str]) -> Option<String> {
    let output = Command::new("git").args(arguments).output().ok()?;
    let text = String::from_utf8(output.stdout).ok()?;
    let text = text.trim();
    (output.status.success() && !text.is_empty()).then(|| text.to_owned())
}
