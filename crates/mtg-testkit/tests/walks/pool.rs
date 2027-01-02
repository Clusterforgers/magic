//! Goal: the cards a walk plays (this is not a test module itself): the corpus and the drafts in one order, cut into
//! parts, and the way a walk says what it found.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use mtg_cards::CardDefinition;
use mtg_cards::assemble::assemble;
use mtg_cards::card::Card;
use mtg_import::scryfall::cards;
use mtg_testkit::corpus::{corpus, printed_card};

/// Parts the walks are cut into, a test each.
pub const PARTS: usize = 48;

fn drafts() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../mtg-cli/drafts")
}

/// Every draft as a player's read would run it.
fn draft_cards() -> Vec<Arc<CardDefinition>> {
    let mut files: Vec<PathBuf> = fs::read_dir(drafts())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|kind| kind == "json"))
        .collect();
    files.sort();
    let caps = mtg_engine::caps();
    mtg_cards::cores::par_map(&files, |path| {
        let record = drafts().join("fixtures").join(path.file_name().unwrap());
        let record = fs::read_to_string(record).unwrap();
        let rules: Card = serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
        let record = cards(format!("[{record}]").as_bytes())
            .next()
            .unwrap()
            .unwrap();
        let mut made = assemble(&printed_card(&record), Some(&rules), &caps).definition;
        made.read = true;
        Arc::new(made)
    })
}

/// Every card of the corpus and every draft of a card it does not hold, by name.
pub fn every_card() -> &'static [Arc<CardDefinition>] {
    static POOL: OnceLock<Vec<Arc<CardDefinition>>> = OnceLock::new();
    POOL.get_or_init(|| {
        let corpus = corpus().unwrap();
        let mut pool: Vec<Arc<CardDefinition>> = corpus
            .names()
            .map(|name| corpus.card(name).unwrap())
            .collect();
        pool.extend(
            draft_cards()
                .into_iter()
                .filter(|card| corpus.card(&card.name).is_err()),
        );
        pool.sort_by(|a, b| a.name.cmp(&b.name));
        pool
    })
}

/// The cards of part `part` of [`PARTS`]; `WALK_ONLY=<name>;<name>` walks those alone, in part 0.
pub fn part(part: usize) -> Vec<Arc<CardDefinition>> {
    if let Ok(only) = std::env::var("WALK_ONLY") {
        let wanted: Vec<&str> = only.split(';').map(str::trim).collect();
        return every_card()
            .iter()
            .filter(|card| part == 0 && wanted.contains(&card.name.as_str()))
            .cloned()
            .collect();
    }
    every_card()
        .iter()
        .skip(part)
        .step_by(PARTS)
        .cloned()
        .collect()
}

/// Fails with `found`, a line each; `WALK_REPORT=<file>` writes them to files of that name, a
/// walk and a part each, instead, for sorting by cause.
pub fn report(walk: &str, part: usize, walked: usize, found: &[String]) {
    if let Ok(path) = std::env::var("WALK_REPORT") {
        let mut text = format!("# part {part}: {walked} cards, {} findings\n", found.len());
        for line in found {
            let _ = writeln!(text, "{line}");
        }
        fs::write(format!("{path}.{walk}.{part:02}"), text).unwrap();
        return;
    }
    assert!(
        found.is_empty(),
        "{} findings in {walked} cards:\n{}",
        found.len(),
        found.join("\n")
    );
}

/// The Oracle text of every card and draft in small letters, its faces one after the other.
pub fn text_of(name: &str) -> &'static str {
    static TEXTS: OnceLock<HashMap<String, String>> = OnceLock::new();
    let texts = TEXTS.get_or_init(|| {
        let folders = [
            mtg_testkit::corpus::fixture_dir(),
            drafts().join("fixtures"),
        ];
        let files: Vec<PathBuf> = folders
            .iter()
            .flat_map(|folder| fs::read_dir(folder).unwrap())
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().is_some_and(|kind| kind == "json"))
            .collect();
        mtg_cards::cores::par_map(&files, |path| {
            let record = format!("[{}]", fs::read_to_string(path).unwrap());
            let record = cards(record.as_bytes()).next().unwrap().unwrap();
            let lines: Vec<String> = record
                .faces()
                .map(|face| face.oracle_text.to_lowercase())
                .collect();
            (record.name.clone(), lines.join("\n"))
        })
        .into_iter()
        .flat_map(|(name, text)| {
            // A card is in play under the name of its front face.
            let front = name.split(" // ").next().unwrap_or(&name).to_owned();
            [(front, text.clone()), (name, text)]
        })
        .collect()
    });
    texts.get(name).map_or("", String::as_str)
}
