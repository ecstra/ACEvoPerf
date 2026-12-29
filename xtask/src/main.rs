//! The one place the mod is built from, called as `cargo xtask`. A plain
//! `cargo build --release` makes the two DLLs too, but knows nothing of the
//! files that go with them, and leaves the builder's folders in both.

mod build;
mod pack;

use std::error::Error;
use std::io::{self, Write};
use std::process::ExitCode;

use crate::build::Kind;

const HELP: &str = "\
cargo xtask zip         builds the mod and packs the zip a player gets
cargo xtask test-build  builds the mod with the recorders and the test keys

Both lay the files out as they go into the game's folder and say where.
";

fn main() -> ExitCode {
    let asked: Vec<String> = std::env::args().skip(1).collect();
    let asked: Vec<&str> = asked.iter().map(String::as_str).collect();
    let done = match *asked.as_slice() {
        ["zip"] => pack::zip(),
        ["test-build"] => pack::lay_out(Kind::Test),
        _ => return end(&say(io::stderr(), HELP), ExitCode::FAILURE),
    };
    match done {
        Ok(at) => end(
            &say(io::stdout(), &format!("{}\n", at.display())),
            ExitCode::SUCCESS,
        ),
        Err(error) => end(&say(io::stderr(), &format!("{error}\n")), ExitCode::FAILURE),
    }
}

/// Whatever goes wrong here, in words for whoever builds.
type Outcome<T> = Result<T, Box<dyn Error>>;

fn say(mut to: impl Write, text: &str) -> io::Result<()> {
    to.write_all(text.as_bytes())
}

/// Nobody is left to tell where even the words could not be written.
fn end(said: &io::Result<()>, code: ExitCode) -> ExitCode {
    if said.is_ok() {
        code
    } else {
        ExitCode::FAILURE
    }
}
