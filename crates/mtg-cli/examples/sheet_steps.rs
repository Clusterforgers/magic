//! Writes the steps of the read sheets (`docs/cards-dsl.md`, Sheet), to count what their words lack.
//!
//! `sheet_steps OUT.tsv [N]` writes one line for each step of every (every Nth) corpus card and draft: the card, the ability, the depth and
//! the text. A text that starts with `also: ` is a part of the rules the other words leave out; a line with the depth `raw`
//! counts the steps of the ability that show a part by its name in the card files.
#![allow(clippy::print_stderr, clippy::unwrap_used)]

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use mtg_cards::card::Card;
use mtg_cards::read::{ability_steps, unphrased_steps};
use mtg_cli::drafts::par_map;

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let out = std::env::args()
        .nth(1)
        .unwrap_or_else(|| panic!("sheet_steps OUT.tsv"));
    let mut files: Vec<PathBuf> = Vec::new();
    for home in [root.join("../mtg-cards/cards"), root.join("drafts")] {
        let entries = std::fs::read_dir(home).unwrap();
        files.extend(entries.map(|entry| entry.unwrap().path()));
    }
    files.retain(|file| file.extension().is_some_and(|kind| kind == "json"));
    files.sort();
    if let Some(every) = std::env::args().nth(2) {
        files = files.into_iter().step_by(every.parse().unwrap()).collect();
    }
    let lines = par_map(&files, |file| {
        let slug = file.file_stem()?.to_string_lossy().into_owned();
        let card: Card = serde_json::from_str(&std::fs::read_to_string(file).ok()?).ok()?;
        let mut text = String::new();
        let abilities = card.faces.iter().flat_map(|face| &face.abilities);
        for (at, ability) in abilities.enumerate() {
            let raw = unphrased_steps(ability);
            if raw > 0 {
                let _ = writeln!(text, "{slug}\t{at}\traw\t{raw}");
            }
            for step in ability_steps(ability) {
                let _ = writeln!(text, "{slug}\t{at}\t{}\t{}", step.depth, step.text);
            }
        }
        Some(text)
    });
    let unread = lines.iter().filter(|line| line.is_none()).count();
    std::fs::write(out, lines.into_iter().flatten().collect::<String>()).unwrap();
    eprintln!("{} cards, {unread} not read", files.len());
}
