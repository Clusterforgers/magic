//! Goal: every record of `fixtures/corpus/*.json` equals the Oracle Cards record with the same oracle id, so no id, printing or text is invented; a card released after the download was taken is passed over, since a later refresh fetched it; `MTG_UPDATE_FIXTURES=1` rewrites each record that differs from the download.
//!
//! The comparison runs on an `mtg-cli` cache (`MTG_CACHE_DIR`) or on `MTG_REAL_DATA_DIR` and is skipped, with a note, without one: `cargo test -p mtg-cards fixture_real::`.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader};
use std::path::Path;

use mtg_import::scryfall::fixture_text;
use rstest::rstest;
use serde_json::{Value, json};

use crate::common::{self, Corpus};

/// The command that rewrites the fixture records that differ from the newest download.
const UPDATE_FIXTURES: &str = "MTG_UPDATE_FIXTURES=1 cargo test -p mtg-cards fixture_real::";

/// Fields of a record that must equal the real record, including the ones the fixture leaves out.
const FIELDS: [&str; 20] = [
    "id",
    "oracle_id",
    "lang",
    "layout",
    "set",
    "collector_number",
    "rarity",
    "released_at",
    "digital",
    "mana_cost",
    "cmc",
    "type_line",
    "oracle_text",
    "power",
    "toughness",
    "loyalty",
    "colors",
    "color_identity",
    "keywords",
    "produced_mana",
];

/// Fields of a face that must equal the real face, including the ones the fixture leaves out.
const FACE_FIELDS: [&str; 9] = [
    "name",
    "mana_cost",
    "type_line",
    "oracle_text",
    "power",
    "toughness",
    "loyalty",
    "defense",
    "colors",
];

/// The fields in which `fixture` differs from `real`, as `field: fixture ..., real ...`; a name is checked too.
fn differences(fixture: &Value, real: &Value) -> Vec<String> {
    let mut found: Vec<String> = ["name"]
        .into_iter()
        .chain(FIELDS)
        .filter_map(|field| unequal(field, &fixture[field], &real[field]))
        .collect();
    let (ours, theirs) = (face_list(fixture), face_list(real));
    if ours.len() != theirs.len() {
        found.push(format!(
            "card_faces: fixture has {} faces, real {}",
            ours.len(),
            theirs.len()
        ));
    }
    for (index, (ours, theirs)) in ours.iter().zip(&theirs).enumerate() {
        found.extend(FACE_FIELDS.into_iter().filter_map(|field| {
            unequal(
                &format!("card_faces[{index}].{field}"),
                &ours[field],
                &theirs[field],
            )
        }));
    }
    found
}

fn unequal(path: &str, ours: &Value, theirs: &Value) -> Option<String> {
    (!same(ours, theirs)).then(|| format!("{path}: fixture {ours}, real {theirs}"))
}

/// Whether two values are equal, numbers by value (`2` is `2.0`) and anything else exactly.
fn same(ours: &Value, theirs: &Value) -> bool {
    match (ours, theirs) {
        (Value::Number(ours), Value::Number(theirs)) => ours.as_f64() == theirs.as_f64(),
        (Value::Array(ours), Value::Array(theirs)) => {
            ours.len() == theirs.len() && ours.iter().zip(theirs).all(|(o, t)| same(o, t))
        }
        _ => ours == theirs,
    }
}

fn face_list(record: &Value) -> Vec<Value> {
    record["card_faces"].as_array().cloned().unwrap_or_default()
}

/// The records of `file` whose oracle id is in `wanted`, by oracle id, each with its line as the file holds it.
fn real_records(file: &Path, wanted: &[&str]) -> BTreeMap<String, (Value, String)> {
    let reader = BufReader::new(flate2::read::GzDecoder::new(BufReader::new(
        std::fs::File::open(file).unwrap(),
    )));
    reader
        .lines()
        .map(|line| line.unwrap())
        .filter(|line| !line.trim().is_empty())
        .map(|line| (serde_json::from_str::<Value>(&line).unwrap(), line))
        .filter(|(record, _)| {
            record["oracle_id"]
                .as_str()
                .is_some_and(|id| wanted.contains(&id))
        })
        .map(|(record, line)| {
            (
                record["oracle_id"].as_str().unwrap().to_owned(),
                (record, line),
            )
        })
        .collect()
}

/// Whether this run rewrites the fixture records that differ (`MTG_UPDATE_FIXTURES=1`).
fn updating() -> bool {
    std::env::var("MTG_UPDATE_FIXTURES").is_ok_and(|value| value == "1")
}

/// The text a fixture file takes for the download's `line` of its card: `None` keeps the file, which is when no compared
/// field differs or the card was renamed (its rules file and fixture move to the new name by hand).
fn rewritten(fixture: &Value, real: &Value, line: &str) -> Option<String> {
    (fixture["name"] == real["name"] && !differences(fixture, real).is_empty())
        .then(|| fixture_text(line.as_bytes()).unwrap())
}

/// Runs on the newest `oracle-cards-*.jsonl.gz` of `MTG_REAL_DATA_DIR` or the `mtg-cli` cache and says so when there is
/// none; with `MTG_UPDATE_FIXTURES=1` it first rewrites every record that differs from the download.
#[test]
fn every_fixture_record_equals_the_cached_oracle_card() {
    let Some(file) = common::find_oracle_cards() else {
        eprintln!(
            "skipped: no oracle-cards-*.jsonl.gz; set MTG_REAL_DATA_DIR or run `mtg-cli fetch scryfall`"
        );
        return;
    };
    if updating() {
        update_fixtures(&file);
    }
    let fixture: Vec<Value> = Corpus::repo().fixture_values();
    let wanted: Vec<&str> = fixture
        .iter()
        .map(|record| record["oracle_id"].as_str().unwrap())
        .collect();
    let real = real_records(&file, &wanted);
    let newer = common::newer_than_download(&file);
    let mut problems = Vec::new();
    for record in &fixture {
        let name = record["name"].as_str().unwrap();
        let id = record["oracle_id"].as_str().unwrap();
        match real.get(id) {
            None if newer.contains(id) => {
                eprintln!("{name}: released after {} was taken", file.display());
            }
            None => problems.push(format!(
                "{name}: oracle id {} is not in the cache",
                record["oracle_id"]
            )),
            Some((real, _)) => problems.extend(
                differences(record, real)
                    .into_iter()
                    .map(|line| format!("{name}: {line}")),
            ),
        }
    }
    assert!(
        problems.is_empty(),
        "{} differ from {} (`{UPDATE_FIXTURES}` rewrites the records):\n{}",
        problems.len(),
        file.display(),
        problems.join("\n")
    );
}

/// Rewrites every fixture record that differs from `file` with the download's record and says how many.
fn update_fixtures(file: &Path) {
    let corpus = Corpus::repo();
    let fixture: Vec<Value> = corpus.fixture_values();
    let wanted: Vec<&str> = fixture
        .iter()
        .map(|record| record["oracle_id"].as_str().unwrap())
        .collect();
    let real = real_records(file, &wanted);
    let mut written = 0;
    for (path, record) in corpus.fixture_files().iter().zip(&fixture) {
        let Some((real, line)) = real.get(record["oracle_id"].as_str().unwrap()) else {
            continue;
        };
        if let Some(text) = rewritten(record, real, line) {
            std::fs::write(path, text).unwrap();
            written += 1;
        }
    }
    eprintln!(
        "{written} fixture records rewritten from {}",
        file.display()
    );
}

fn card() -> Value {
    json!({
        "id": "a", "oracle_id": "o", "name": "Fire // Ice", "layout": "split",
        "mana_cost": "{1}{R} // {1}{U}", "cmc": 4.0, "colors": ["R", "U"],
        "card_faces": [
            {"name": "Fire", "mana_cost": "{1}{R}", "oracle_text": "Fire."},
            {"name": "Ice", "mana_cost": "{1}{U}", "oracle_text": "Ice."}
        ]
    })
}

#[rstest]
#[case::the_same_record(json!({}), &[])]
#[case::an_other_oracle_id(json!({"oracle_id": "x"}), &["oracle_id"])]
#[case::a_set_the_real_card_lacks(json!({"set": "tmp"}), &["set"])]
#[case::colors_in_another_order(json!({"colors": ["U", "R"]}), &["colors"])]
#[case::a_cost_the_fixture_leaves_out(json!({"mana_cost": null}), &["mana_cost"])]
#[case::a_whole_number_for_the_same_float(json!({"cmc": 4}), &[])]
#[case::another_number(json!({"cmc": 5}), &["cmc"])]
#[case::a_number_for_text(json!({"cmc": "4.0"}), &["cmc"])]
#[case::a_face_text(
    json!({"card_faces": [
        {"name": "Fire", "mana_cost": "{1}{R}", "oracle_text": "Fire!"},
        {"name": "Ice", "mana_cost": "{1}{U}", "oracle_text": "Ice."}
    ]}),
    &["card_faces[0].oracle_text"]
)]
#[case::a_missing_face(
    json!({"card_faces": [{"name": "Fire", "mana_cost": "{1}{R}", "oracle_text": "Fire."}]}),
    &["card_faces: fixture has 1 faces"]
)]
fn a_difference_names_the_field(#[case] change: Value, #[case] named: &[&str]) {
    let real = card();
    let mut fixture = card();
    for (key, value) in change.as_object().unwrap() {
        if value.is_null() {
            fixture.as_object_mut().unwrap().remove(key);
        } else {
            fixture[key] = value.clone();
        }
    }
    let found = differences(&fixture, &real);
    assert_eq!(found.len(), named.len(), "{found:?}");
    for (line, name) in found.iter().zip(named) {
        assert!(line.starts_with(name), "{line} does not start with {name}");
    }
}

#[rstest]
#[case::an_equal_record(json!({}), false)]
#[case::a_field_the_comparison_skips(json!({"prices": {"usd": "1.00"}}), false)]
#[case::another_printing(json!({"id": "b", "set": "tmp", "collector_number": "7"}), true)]
#[case::a_new_wording(
    json!({"card_faces": [
        {"name": "Fire", "mana_cost": "{1}{R}", "oracle_text": "Fire!"},
        {"name": "Ice", "mana_cost": "{1}{U}", "oracle_text": "Ice."}
    ]}),
    true
)]
#[case::a_renamed_card(json!({"name": "Fire // Frost"}), false)]
fn a_record_that_differs_is_rewritten_as_the_download_holds_it(
    #[case] change: Value,
    #[case] rewrites: bool,
) {
    let fixture = card();
    let mut real = card();
    for (key, value) in change.as_object().unwrap() {
        real[key] = value.clone();
    }
    let line = serde_json::to_string(&real).unwrap();
    let text = rewritten(&fixture, &real, &line);
    assert_eq!(text.is_some(), rewrites, "{text:?}");
    if let Some(text) = text {
        assert_eq!(serde_json::from_str::<Value>(&text).unwrap(), real);
        assert!(
            text.starts_with("{\n  \"") && text.ends_with("\n}\n"),
            "{text}"
        );
        assert_eq!(
            differences(&serde_json::from_str(&text).unwrap(), &real),
            Vec::<String>::new()
        );
    }
}

#[test]
fn the_fixture_records_are_complete_enough_to_compare() {
    let fixture: Vec<Value> = Corpus::repo().fixture_values();
    let mut ids: Vec<&str> = fixture
        .iter()
        .map(|record| record["oracle_id"].as_str().unwrap())
        .collect();
    let before = ids.len();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), before, "oracle ids are unique");
    for record in &fixture {
        for field in ["id", "set", "collector_number", "mana_cost", "cmc"] {
            assert!(
                !record[field].is_null() || record["card_faces"].is_array(),
                "{}: no {field}",
                record["name"]
            );
        }
    }
}

#[rstest]
#[case::a_cache_download("oracle-cards-20261125100201.jsonl.gz", Some("2026-11-25"))]
#[case::under_a_directory("scryfall/oracle-cards-20270102000000.jsonl.gz", Some("2027-01-02"))]
#[case::no_stamp("oracle-cards.jsonl.gz", None)]
#[case::rulings("rulings-20261125100033.jsonl.gz", None)]
fn a_download_is_dated_by_its_name(#[case] name: &str, #[case] day: Option<&str>) {
    assert_eq!(common::download_day(Path::new(name)).as_deref(), day);
}

/// A card the fixture holds is newer than a download only when it was released after the day of the download.
#[test]
fn only_cards_released_after_the_download_are_newer() {
    let fixture: Vec<Value> = Corpus::repo().fixture_values();
    let newest = fixture
        .iter()
        .filter_map(|record| record["released_at"].as_str())
        .max()
        .unwrap()
        .replace('-', "");
    let before_all = common::newer_than_download(Path::new("oracle-cards-19930101000000.jsonl.gz"));
    assert_eq!(before_all.len(), fixture.len());
    let after_all =
        common::newer_than_download(Path::new(&format!("oracle-cards-{newest}000000.jsonl.gz")));
    assert!(after_all.is_empty(), "{after_all:?}");
    let newer = common::newer_than_download(Path::new("oracle-cards.jsonl.gz"));
    assert!(
        newer.is_empty(),
        "an undated download dates nothing: {newer:?}"
    );
}
