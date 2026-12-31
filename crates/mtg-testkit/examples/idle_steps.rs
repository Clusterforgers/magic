//! Plays cards in the smoke gate and writes, a line each, how the games went and which spells, abilities and steps of a
//! card came to nothing in all of them (`docs/testing.md`): `idle_steps <out> <seeds> <rules folder>..`. A folder holds rules files; the printed card of `<slug>.json` comes from the corpus fixtures, else
//! from the drafts' fixtures. `IDLE_ONLY=<file>` names the slugs to play, a line each.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::{env, fs};

use mtg_cards::assemble::assemble;
use mtg_cards::card::Card;
use mtg_import::scryfall::cards;
use mtg_testkit::corpus::{fixture_dir, printed_card};
use mtg_testkit::smoke::smoke_card;

fn record(slug: &str) -> Option<String> {
    let drafts = Path::new(env!("CARGO_MANIFEST_DIR")).join("../mtg-cli/drafts/fixtures");
    [fixture_dir(), drafts]
        .iter()
        .find_map(|dir| fs::read_to_string(dir.join(format!("{slug}.json"))).ok())
}

fn play(path: &Path, seeds: &[u64]) -> String {
    let slug = path.file_stem().unwrap().to_string_lossy().into_owned();
    let skip = |why: &str| format!("{slug}\tskip\t{why}\n");
    let Some(record) = record(&slug) else {
        return skip("no printed card");
    };
    let rules: Card = match serde_json::from_str(&fs::read_to_string(path).unwrap()) {
        Ok(rules) => rules,
        Err(error) => return skip(&error.to_string()),
    };
    let record = cards(format!("[{record}]").as_bytes())
        .next()
        .unwrap()
        .unwrap();
    let made = assemble(&printed_card(&record), Some(&rules), &mtg_engine::caps()).definition;
    let report = smoke_card(&made, seeds);
    let judged = match &report.failure {
        Some(failure) => failure.to_string(),
        None => format!("played {} games", report.games),
    };
    let mut out = format!("{slug}\tcard\t{judged}\n");
    for nothing in report.idle.nothing() {
        let word = if nothing.is_seldom_made() {
            "seldom"
        } else {
            "nothing"
        };
        let _ = writeln!(out, "{slug}\t{word}\t{nothing}");
    }
    out
}

fn main() {
    let mut args = env::args().skip(1);
    let out = args.next().expect("an output file");
    let seeds: u64 = args.next().expect("how many seeds").parse().unwrap();
    let seeds: Vec<u64> = (1..=seeds).collect();
    let only: Option<Vec<String>> = env::var("IDLE_ONLY").ok().map(|file| {
        let text = fs::read_to_string(file).unwrap();
        text.lines().map(str::to_owned).collect()
    });
    let mut files: Vec<PathBuf> = args
        .flat_map(|dir| fs::read_dir(dir).unwrap())
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|kind| kind == "json"))
        .filter(|path| {
            let slug = path.file_stem().unwrap().to_string_lossy();
            only.as_ref()
                .is_none_or(|only| only.iter().any(|wanted| *wanted == slug))
        })
        .collect();
    files.sort();
    let lines = mtg_cards::cores::par_map(&files, |path| play(path, &seeds));
    fs::write(out, lines.concat()).unwrap();
}
