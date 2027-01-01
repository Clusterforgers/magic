//! Writes the read sheets of rules files as lines, to see what a reader of a sheet can see (`docs/cards-dsl.md`, Sheet).
//!
//! `sheets OUT.jsonl` writes the sheet of every corpus card and every draft, one JSON object a line; `sheets OUT.jsonl
//! LIST` those of the rules files LIST names, a line `SLUG<TAB>FILE` each, such as two versions of one card.
#![allow(clippy::print_stderr, clippy::unwrap_used)]

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use mtg_cards::card::Card;
use mtg_cards::read::sheet;
use mtg_cli::draft_suspects::printed_of;
use mtg_cli::drafts::par_map;

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let homes = [
        (
            root.join("../mtg-cards/cards"),
            root.join("../mtg-cards/tests/fixtures/corpus"),
        ),
        (root.join("drafts"), root.join("drafts/fixtures")),
    ];
    let mut args = std::env::args().skip(1);
    let out = args
        .next()
        .unwrap_or_else(|| panic!("sheets OUT.jsonl [LIST]"));
    let mut files: Vec<(String, PathBuf)> = Vec::new();
    if let Some(list) = args.next() {
        for line in std::fs::read_to_string(list).unwrap().lines() {
            let (slug, file) = line.split_once('\t').unwrap();
            files.push((slug.to_owned(), PathBuf::from(file)));
        }
    } else {
        for (rules, _) in &homes {
            for entry in std::fs::read_dir(rules).unwrap() {
                let file = entry.unwrap().path();
                if file.extension().is_some_and(|kind| kind == "json") {
                    let slug = file.file_stem().unwrap().to_string_lossy().into_owned();
                    files.push((slug, file));
                }
            }
        }
        files.sort();
    }
    let lines = par_map(&files, |(slug, file)| {
        let kept = homes
            .iter()
            .map(|(_, fixtures)| fixtures.join(format!("{slug}.json")))
            .find(|fixture| fixture.exists())?;
        let printed = printed_of(&kept).ok()?;
        let card: Card = serde_json::from_str(&std::fs::read_to_string(file).ok()?).ok()?;
        let shown = serde_json::to_value(sheet(&card, &printed)).ok()?;
        let file = file.display().to_string();
        Some(serde_json::json!({ "slug": slug, "file": file, "sheet": shown }).to_string())
    });
    let mut text = String::new();
    let unread = lines.iter().filter(|line| line.is_none()).count();
    for line in lines.into_iter().flatten() {
        let _ = writeln!(text, "{line}");
    }
    std::fs::write(out, text).unwrap();
    eprintln!(
        "{} sheets, {unread} files without one",
        files.len() - unread
    );
}
