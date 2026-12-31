//! Goal: the creature types a player may choose hold every one that a Commander-legal creature or kindred card, or a token such a card makes, prints, and none that only another card type prints (CR 205.3).
use std::collections::BTreeSet;
use std::path::Path;

use mtg_core::subtypes::CREATURE_TYPES;
use serde_json::Value;

/// The type lines of a printed card: its own, its faces' and those of the tokens it names.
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

/// The subtypes of a type line whose only card type with subtypes is creature, and of one that is no creature.
fn split(line: &str) -> (Vec<&str>, Vec<&str>) {
    let Some((types, subtypes)) = line.split_once(" \u{2014} ") else {
        return (Vec::new(), Vec::new());
    };
    let words: Vec<&str> = types.split_whitespace().collect();
    let has = |kinds: &[&str]| kinds.iter().any(|kind| words.contains(kind));
    let creature = has(&["Creature", "Kindred"]);
    let other = has(&["Artifact", "Enchantment", "Land", "Planeswalker", "Battle"]);
    let named = subtypes.split_whitespace().collect();
    match (creature, other) {
        (true, false) => (named, Vec::new()),
        (false, true) => (Vec::new(), named),
        _ => (Vec::new(), Vec::new()),
    }
}

#[test]
fn the_types_to_choose_from_are_those_that_creatures_print() {
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/corpus");
    let mut lines = BTreeSet::new();
    for entry in std::fs::read_dir(corpus).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|kind| kind == "json") {
            let card: Value =
                serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
            if card["legalities"]["commander"] == "legal" {
                type_lines(&card, &mut lines);
            }
        }
    }
    assert!(lines.len() > 1000, "{} type lines", lines.len());
    let lines: Vec<String> = lines
        .into_iter()
        .map(|line| line.replace("Time Lord", "Time_Lord"))
        .collect();
    let known = |name: &str| {
        CREATURE_TYPES
            .binary_search(&name.replace('_', " ").as_str())
            .is_ok()
    };
    let mut missing = BTreeSet::new();
    let mut false_types = BTreeSet::new();
    for line in &lines {
        let (creature, other) = split(line);
        missing.extend(creature.into_iter().filter(|name| !known(name)));
        false_types.extend(other.into_iter().filter(|name| known(name)));
    }
    assert!(missing.is_empty(), "not to choose: {missing:?}");
    assert!(false_types.is_empty(), "no creature types: {false_types:?}");
}
