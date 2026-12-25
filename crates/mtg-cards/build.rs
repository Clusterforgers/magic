//! Lists the rules files under `cards/` so that the crate can embed them (`builtin`), and rebuilds
//! the crate when one changes. It also digests the sources of the compiler and of the rules data
//! types into the compiler's version (`generated::COMPILER_VERSION`), and everything that decides what rules read back
//! as into the version read-backs are kept under (`read_backs::READ_BACK_VERSION`).

#[path = "build/version.rs"]
mod version;

use std::env;
use std::error::Error;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use version::{COMPILER, READ_BACK, version};

fn collect(dir: &Path, found: &mut Vec<PathBuf>) -> Result<(), Box<dyn Error>> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            collect(&path, found)?;
        } else if path
            .extension()
            .is_some_and(|extension| extension == "json")
        {
            found.push(path);
        }
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR")?);
    for root in COMPILER.iter().chain(READ_BACK).chain(&["build"]) {
        println!("cargo:rerun-if-changed={root}");
    }
    println!(
        "cargo:rustc-env=MTG_COMPILER_VERSION={}",
        version(&manifest, COMPILER)?
    );
    println!(
        "cargo:rustc-env=MTG_READ_BACK_VERSION={}",
        version(&manifest, READ_BACK)?
    );
    let root = manifest.join("cards");
    println!("cargo:rerun-if-changed=cards");
    let mut files = Vec::new();
    collect(&root, &mut files)?;
    files.sort();
    let mut list = String::from("&[\n");
    for path in &files {
        let relative = path
            .strip_prefix(&root)?
            .to_string_lossy()
            .replace('\\', "/");
        let shown = format!("cards/{relative}");
        let absolute = path.to_string_lossy();
        writeln!(list, "    ({shown:?}, include_str!({absolute:?})),")?;
    }
    list.push_str("]\n");
    fs::write(
        Path::new(&env::var("OUT_DIR")?).join("builtin_files.rs"),
        list,
    )?;
    Ok(())
}
