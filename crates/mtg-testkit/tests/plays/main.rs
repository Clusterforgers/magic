//! Goal: each mechanic of combat and the battlefield plays by the Comprehensive Rules with real cards: every file of `scripts/` is a table of plays, each with the board, the answers given and what must be true (`script.rs` has the words); one binary of the `mtg-testkit` families (`docs/testing.md`).
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod script;

use std::path::PathBuf;

use rstest::rstest;

/// Every play of the file passes; `PLAY_ONLY=<part of a title>` plays those alone and prints what happens.
#[rstest]
fn the_plays_go_by_the_rules(#[files("tests/plays/scripts/*.play")] path: PathBuf) {
    let failed = script::play_file(&path, std::env::var("PLAY_ONLY").ok().as_deref());
    assert!(
        failed.is_empty(),
        "{} plays failed:\n{}",
        failed.len(),
        failed.join("\n")
    );
}

/// Plays the file `PLAY_FILE` names, wherever it is, and prints what happens.
#[test]
fn a_file_named_by_hand() {
    if let Ok(path) = std::env::var("PLAY_FILE") {
        let only = std::env::var("PLAY_ONLY").unwrap_or_default();
        let failed = script::play_file(&PathBuf::from(path), Some(&only));
        println!("{} failed\n{}", failed.len(), failed.join("\n"));
    }
}
