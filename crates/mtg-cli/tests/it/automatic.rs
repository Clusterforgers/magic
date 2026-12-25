//! Goal: no Commander-legal card stops playing automatically unnoticed: over the cached Oracle Cards file, the cards
//! `coverage --all` judges neither `Verified`, `Read`, `Forge` nor `Unverified` (no verdicts read) are those of the
//! committed list or fewer; a card that joins it fails by name, and `MTG_UPDATE_AUTOMATIC=1` rewrites the list.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::BufReader;
use std::ops::Range;
use std::path::{Path, PathBuf};

use mtg_cards::Caps;
use mtg_cards::builtin;
use mtg_cards::coverage::{PreconCard, analyze_among};
use mtg_cards::draft::{DraftRules, ReadState};
use mtg_cli::drafts;
use mtg_import::scryfall::{CardRecord, Legality, cards_jsonl};
use mtg_testkit::corpus::printed_card;
use rstest::rstest;

use crate::drafts::oracle_cards;
use crate::kept::lend_read_backs;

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

/// Whether the record is a card a Commander deck may hold.
fn is_commander(record: &CardRecord) -> bool {
    record.layout.is_deck_card()
        && matches!(
            record.legalities.get("commander"),
            Some(Legality::Legal | Legality::Restricted)
        )
}

/// How many tests the walk over the cards of the file is cut into, so that the runner spreads it over the cores.
const PARTS: usize = 24;

/// The part a card belongs to: by its oracle id, so the lines of the committed list belong to one each too.
fn part_of(oracle_id: &str) -> usize {
    let sum = |sum: usize, byte: u8| sum.wrapping_mul(31).wrapping_add(byte.into());
    oracle_id.bytes().fold(0, sum) % PARTS
}

/// The Commander-legal cards of `file` in these parts that do not play automatically, as list lines by oracle id: the
/// library is the corpus with the embedded drafts as `compile` stores them, every read still pending, as
/// `coverage --all` judges.
fn not_automatic(file: &Path, parts: Range<usize>) -> BTreeMap<String, String> {
    let reader = BufReader::new(flate2::read::GzDecoder::new(BufReader::new(
        fs::File::open(file).unwrap(),
    )));
    let mut names = BTreeSet::new();
    let records: Vec<_> = cards_jsonl(reader)
        .filter_map(Result::ok)
        .filter(|record| {
            // A compiled card may name any Commander card of the file, whatever its part.
            if is_commander(record) {
                let card = printed_card(record);
                names.insert(card.name.to_lowercase());
                names.extend(card.faces.iter().map(|face| face.name.to_lowercase()));
            }
            parts.contains(&part_of(&record.oracle_id.to_string()))
        })
        .collect();
    let stored: Vec<_> = records.iter().map(printed_card).collect();
    let commander: Vec<PreconCard> = records
        .iter()
        .filter(|record| is_commander(record))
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
    let _lent = lend_read_backs(library.read_backs());
    let report = analyze_among(&commander, &library, &caps, names, 1);
    report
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

/// On the slow list: it judges every Commander-legal card of the cached Oracle Cards file, which it says it lacks. The
/// first part rewrites the whole list when asked to.
#[rstest]
fn no_commander_card_stops_playing_automatically(
    #[values(
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23
    )]
    part: usize,
) {
    assert!(part < PARTS);
    let Some(file) = oracle_cards() else {
        println!("no cached Oracle Cards file: nothing to compare");
        return;
    };
    let path = list_path();
    if std::env::var("MTG_UPDATE_AUTOMATIC").is_ok_and(|value| value == "1") {
        if part == 0 {
            let now = not_automatic(&file, 0..PARTS);
            fs::write(&path, list_text(&file, &now)).unwrap();
        }
        return;
    }
    let now = not_automatic(&file, part..part + 1);
    let mut committed = listed(&fs::read_to_string(&path).unwrap_or_default());
    committed.retain(|id, _| part_of(id) == part);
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
