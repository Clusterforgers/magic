//! The version of the code behind what a card reads as: a digest of source files, taken by the build script and, over
//! trees of its own, by the test that proves what it hangs on (`tests/it/kept_verdicts.rs`).

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

/// The kinds of file that are code or a table of it: what `include_str!` takes in counts as much as the Rust around it.
pub const KINDS: &[&str] = &["rs", "json", "txt"];

/// The sources whose change makes a compiled card out of date: the compiler (its tests aside) and
/// the types of the rules data it writes.
pub const COMPILER: &[&str] = &[
    "src/compile",
    "src/ability.rs",
    "src/card.rs",
    "src/cost.rs",
    "src/effect.rs",
    "src/keyword.rs",
    "src/mana.rs",
    "src/modify.rs",
    "src/refs.rs",
    "src/trigger.rs",
    "src/value.rs",
];

/// What a read-back or a verdict of the checker hangs on besides the rules and the printed card: this crate, the shared
/// value types and the predefined tokens the writers name.
pub const READ_BACK: &[&str] = &["src", "../mtg-core/src", "cards/tokens"];

/// Every file of [`KINDS`] at or below `path`.
fn sources(path: &Path, found: &mut Vec<PathBuf>) -> Result<(), Box<dyn Error>> {
    if path.is_dir() {
        for entry in fs::read_dir(path)? {
            sources(&entry?.path(), found)?;
        }
    } else if path
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| KINDS.contains(&extension))
    {
        found.push(path.to_path_buf());
    }
    Ok(())
}

/// Whether the file only tests the code.
fn is_test(path: &Path) -> bool {
    path.components()
        .any(|part| part.as_os_str() == "tests" || part.as_os_str() == "tests.rs")
}

/// FNV-1a over the relative path and the text of every file of [`KINDS`] under `roots`, tests aside, in path order.
pub fn version(manifest: &Path, roots: &[&str]) -> Result<String, Box<dyn Error>> {
    let mut files = Vec::new();
    for root in roots {
        sources(&manifest.join(root), &mut files)?;
    }
    files.retain(|path| !is_test(path.strip_prefix(manifest).unwrap_or(path)));
    files.sort();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut feed = |bytes: &[u8]| {
        for byte in bytes.iter().chain(&[0]) {
            hash = (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3);
        }
    };
    for path in &files {
        feed(path.strip_prefix(manifest)?.to_string_lossy().as_bytes());
        feed(&fs::read(path)?);
    }
    Ok(format!("{hash:016x}"))
}
