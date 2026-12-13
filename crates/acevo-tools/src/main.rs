//! `acevo-tools`, the command line over the crate's readers.

use std::process::ExitCode;

fn main() -> ExitCode {
    match acevo_tools::cli::parse(std::env::args().skip(1)) {
        Ok(_) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}
