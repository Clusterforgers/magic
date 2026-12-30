//! Goal: every subtype a card or token of the corpus prints without being a creature goes with its card type (CR 205.3):
//! it is no creature type, or the layers take it away from the permanent.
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
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/corpus");
    let mut lines = BTreeSet::new();
    for entry in std::fs::read_dir(corpus).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|kind| kind == "json") {
            let text = std::fs::read_to_string(path).unwrap();
            type_lines(&serde_json::from_str(&text).unwrap(), &mut lines);
        }
    }
    assert!(lines.len() > 1000, "{} type lines", lines.len());
    let found: Vec<String> = lines.iter().flat_map(|line| faults(line)).collect();
    assert!(found.is_empty(), "{found:#?}");
}
