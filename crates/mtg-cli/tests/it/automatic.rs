//! Goal: no Commander-legal card stops playing automatically unnoticed: over the cached Oracle Cards file, the cards
//! `coverage --all` judges neither `Verified`, `Read`, `Forge` nor `Unverified` (no verdicts read) are those of the
//! committed list or fewer; a card that joins it fails by name, and `MTG_UPDATE_AUTOMATIC=1` rewrites the list.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeMap;
use std::fs;
use std::io::BufReader;
use std::path::{Path, PathBuf};

use mtg_cards::Caps;
use mtg_cards::builtin;
use mtg_cards::coverage::{PreconCard, analyze_on};
use mtg_cards::draft::{DraftRules, ReadState};
use mtg_cli::drafts;
use mtg_import::scryfall::{Legality, cards_jsonl};
use mtg_testkit::corpus::printed_card;

use crate::drafts::oracle_cards;

/// The committed list: a header line, then one `name<TAB>oracle id<TAB>state` line per card, by name.
fn list_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/not_automatic.tsv")
}

/// The oracle ids of the list's cards with their lines.
fn listed(text: &str) -> BTreeMap<String, String> {
    text.lines()
        .filter(|line| !line.starts_with('#') && !line.trim().is_empty())
        .filter_map(|line| Some((line.split('\t').nth(1)?.to_owned(), line.to_owned())))
        .collect()
}

/// The Commander-legal cards of `file` that do not play automatically, as list lines by oracle id: the library is the
/// corpus with the embedded drafts as `compile` stores them, every read still pending, as `coverage --all` judges.
fn not_automatic(file: &Path) -> BTreeMap<String, String> {
    let reader = BufReader::new(flate2::read::GzDecoder::new(BufReader::new(
        fs::File::open(file).unwrap(),
    )));
    let records: Vec<_> = cards_jsonl(reader).filter_map(Result::ok).collect();
    let stored: Vec<_> = records.iter().map(printed_card).collect();
    let commander: Vec<PreconCard> = records
        .iter()
        .filter(|record| {
            record.layout.is_deck_card()
                && matches!(
                    record.legalities.get("commander"),
                    Some(Legality::Legal | Legality::Restricted)
                )
        })
        .map(|record| PreconCard {
            printed: printed_card(record),
            copies: BTreeMap::new(),
        })
        .collect();
    let base = builtin::library().unwrap();
    let caps: Caps = mtg_engine::caps();
    let (held, _) = drafts::fitting(
        drafts::embedded(),
        drafts::embedded_meta(),
        base,
        &caps,
        &stored,
    );
    let rows: Vec<DraftRules> = held
        .into_iter()
        .map(|draft| DraftRules {
            oracle_id: draft.oracle_id.as_str().to_owned(),
            read_hash: draft.read_hash,
            rules: draft.rules,
            read: ReadState::Pending,
            forge: false,
            proof: None,
            differs: draft.differs,
        })
        .collect();
    let (library, _) = base.with_drafts(&rows);
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    analyze_on(&commander, &library, &caps, threads)
        .cards
        .into_iter()
        .filter(|card| !card.support.runs_whole())
        .map(|card| {
            let line = format!("{}\t{}\t{:?}", card.name, card.oracle_id, card.support);
            (card.oracle_id, line)
        })
        .collect()
}

/// The list file's text for these lines, by name.
fn list_text(file: &Path, lines: &BTreeMap<String, String>) -> String {
    let mut sorted: Vec<&String> = lines.values().collect();
    sorted.sort();
    let name = file
        .file_name()
        .map_or_default(|name| name.to_string_lossy().into_owned());
    let mut text = format!(
        "# Commander-legal cards that do not play automatically, from {name}; MTG_UPDATE_AUTOMATIC=1 rewrites it\n"
    );
    for line in sorted {
        text.push_str(line);
        text.push('\n');
    }
    text
}

/// On the slow list: it judges every Commander-legal card of the cached Oracle Cards file, which it says it lacks.
#[test]
fn no_commander_card_stops_playing_automatically() {
    let Some(file) = oracle_cards() else {
        println!("no cached Oracle Cards file: nothing to compare");
        return;
    };
    let now = not_automatic(&file);
    let path = list_path();
    if std::env::var("MTG_UPDATE_AUTOMATIC").is_ok_and(|value| value == "1") {
        fs::write(&path, list_text(&file, &now)).unwrap();
        return;
    }
    let committed = listed(&fs::read_to_string(&path).unwrap_or_default());
    let joined: Vec<&String> = now
        .iter()
        .filter(|(id, _)| !committed.contains_key(*id))
        .map(|(_, line)| line)
        .collect();
    let left = committed.keys().filter(|id| !now.contains_key(*id)).count();
    if left > 0 {
        println!("{left} cards left the list: MTG_UPDATE_AUTOMATIC=1 rewrites it");
    }
    assert!(
        joined.is_empty(),
        "{} Commander-legal cards no longer play automatically (MTG_UPDATE_AUTOMATIC=1 accepts them):\n{}",
        joined.len(),
        joined
            .iter()
            .map(|line| line.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    );
}

#[test]
fn the_list_reads_its_oracle_ids_and_skips_its_header() {
    let lines = listed("# header\tx\nOpt\tid-1\tManual\n\nShock\tid-2\tPartial\n");
    assert_eq!(
        lines.keys().map(String::as_str).collect::<Vec<_>>(),
        ["id-1", "id-2"]
    );
    let text = list_text(Path::new("/c/oracle-cards-1.jsonl.gz"), &lines);
    assert_eq!(listed(&text), lines);
    assert!(text.starts_with(
        "# Commander-legal cards that do not play automatically, from oracle-cards-1.jsonl.gz"
    ));
}
