//! Goal: a step that reads a number of a permanent an earlier step put onto the battlefield reads the permanent ("that permanent's mana value"), which may have entered as a copy of something else (CR 707.2), and not the card it was.

use rstest::rstest;
use serde_json::{Value, json};

/// The name a step that puts something named onto the battlefield took it by.
fn put(step: &Value) -> Option<&str> {
    let moved = step.get("Move")?;
    moved.get("to")?.get("Battlefield")?;
    moved.get("what")?.get("Bound")?.as_str()
}

/// The names under `rules` whose numbers are read after the card they name was put onto the battlefield.
fn stale(rules: &Value, before: &[&str]) -> Vec<String> {
    match rules {
        Value::Array(steps) => {
            let mut before = before.to_vec();
            let mut found = Vec::new();
            for step in steps {
                found.extend(stale(step, &before));
                before.extend(put(step));
            }
            found
        }
        Value::Object(fields) => {
            let read = fields
                .get("Stat")
                .and_then(|stat| stat.get("of")?.get("Bound")?.as_str())
                .filter(|name| before.contains(name));
            read.map(str::to_owned)
                .into_iter()
                .chain(fields.values().flat_map(|field| stale(field, before)))
                .collect()
        }
        _ => Vec::new(),
    }
}

#[rstest]
#[case::the_permanent("entered", "found", 0)]
#[case::the_card_it_was("found", "found", 1)]
#[case::another_card("found", "other", 0)]
fn the_number_of_what_entered_is_the_permanents(
    #[case] read: &str,
    #[case] moved: &str,
    #[case] problems: usize,
) {
    let rules = json!([
        { "Move": { "what": { "Bound": moved }, "to": { "Battlefield": {} }, "as": "entered" } },
        { "LoseLife": { "amount": { "Stat": { "of": { "Bound": read }, "stat": "ManaValue" } } } }
    ]);
    assert_eq!(stale(&rules, &[]).len(), problems);
}

#[test]
fn no_card_reads_what_entered_as_the_card_it_was() {
    let cards = concat!(env!("CARGO_MANIFEST_DIR"), "/cards");
    let mut wrong = Vec::new();
    for entry in std::fs::read_dir(cards).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|end| end != "json") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        if text.contains("\"Move\"") && text.contains("\"Stat\"") {
            let rules = serde_json::from_str(&text).unwrap();
            if !stale(&rules, &[]).is_empty() {
                wrong.push(path.file_stem().unwrap().to_owned());
            }
        }
    }
    assert!(wrong.is_empty(), "cards that read the card: {wrong:?}");
}
