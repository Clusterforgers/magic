//! Goal: every subtype a card or token of the corpus prints without being a creature goes with its card type (CR 205.3):
//! it is no creature type, or the layers take it away from the permanent. And a player may choose every creature type a
//! card or token the rules know prints, and no word that is none (CR 205.3m).
use std::collections::BTreeSet;
use std::path::Path;

use mtg_core::card::Subtype;
use serde_json::Value;

/// Every type line of a printed card: its own, its faces' and those of the tokens and cards it names.
fn type_lines(value: &Value, out: &mut BTreeSet<String>) {
    match value {
        Value::Object(fields) => {
            for (key, field) in fields {
                match field {
                    Value::String(line) if key == "type_line" => {
                        out.extend(line.split(" // ").map(str::to_owned));
                    }
                    _ => type_lines(field, out),
                }
            }
        }
        Value::Array(rows) => rows.iter().for_each(|row| type_lines(row, out)),
        _ => {}
    }
}

/// The records of the corpus.
fn records() -> Vec<Value> {
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/corpus");
    let files = std::fs::read_dir(corpus).into_iter().flatten().flatten();
    files
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|kind| kind == "json"))
        .filter_map(|path| serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok())
        .collect()
}

/// What is wrong with the subtypes of a type line that has no creature type.
fn faults(line: &str) -> Vec<String> {
    let Some((types, subtypes)) = line.split_once(" \u{2014} ") else {
        return Vec::new();
    };
    let words: Vec<&str> = types.split_whitespace().collect();
    if ["Creature", "Kindred", "Tribal", "Plane", "Summon"]
        .iter()
        .any(|kind| words.contains(kind))
    {
        return Vec::new();
    }
    let only = |kind: &str| {
        let others = ["Artifact", "Enchantment", "Land", "Planeswalker", "Battle"];
        words.contains(&kind)
            && others
                .iter()
                .all(|other| *other == kind || !words.contains(other))
    };
    let mut out = Vec::new();
    for name in subtypes.split_whitespace() {
        let subtype = Subtype(name.to_owned());
        if subtype.is_creature_type()
            || only("Artifact") && !subtype.is_artifact_type()
            || only("Enchantment") && !subtype.is_enchantment_type()
        {
            out.push(format!("{name} of \"{line}\""));
        }
    }
    out
}

#[test]
fn every_printed_subtype_goes_with_its_card_type() {
    let mut lines = BTreeSet::new();
    for record in records() {
        type_lines(&record, &mut lines);
    }
    assert!(lines.len() > 1000, "{} type lines", lines.len());
    let found: Vec<String> = lines.iter().flat_map(|line| faults(line)).collect();
    assert!(found.is_empty(), "{found:#?}");
}

/// Words of old tokens the rules have replaced since (Naga is Snake, Rukh is Bird).
const REPLACED: [&str; 2] = ["Naga", "Rukh"];

#[test]
fn a_player_may_choose_each_creature_type_the_corpus_prints() {
    let types: BTreeSet<&str> = mtg_cards::compile::creature_types()
        .iter()
        .copied()
        .collect();
    let mut lines = BTreeSet::new();
    for record in records() {
        if ["legal", "banned"].contains(&record["legalities"]["commander"].as_str().unwrap_or("")) {
            type_lines(&record, &mut lines);
        }
    }
    let mut missing = BTreeSet::new();
    for line in &lines {
        let Some((kinds, subtypes)) = line.split_once(" \u{2014} ") else {
            continue;
        };
        if !kinds.split_whitespace().any(|kind| kind == "Creature") {
            continue;
        }
        let subtypes = subtypes.replace("Time Lord", "");
        missing.extend(
            subtypes
                .split_whitespace()
                .filter(|name| Subtype((*name).to_owned()).is_creature_type())
                .filter(|name| !types.contains(name) && !REPLACED.contains(name))
                .map(str::to_owned),
        );
    }
    assert!(missing.is_empty(), "{missing:?}");
}

#[test]
fn no_word_that_is_no_creature_type_is_offered_as_one() {
    let types = mtg_cards::compile::creature_types();
    for word in [
        "The",
        "Ulamog's",
        "Elves",
        "Proper",
        "Etiquette",
        "Lord",
        "Forest",
        "Aura",
    ] {
        assert!(!types.contains(&word), "{word}");
    }
    assert!(types.is_sorted(), "{types:?}");
}
