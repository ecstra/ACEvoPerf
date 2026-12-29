//! Gives the DLL the name and version Windows shows in its properties.

use std::env;
use std::error::Error;
use std::path::Path;

use version_info::Details;

fn main() -> Result<(), Box<dyn Error>> {
    let details = Details {
        file: "dstorage.dll",
        description: "ACEvoPerf loader",
        version: env!("CARGO_PKG_VERSION"),
    };
    println!("cargo::rerun-if-changed=build.rs");
    println!(
        "{}",
        version_info::write(&details, Path::new(&env::var("OUT_DIR")?))?
    );
    Ok(())
}
