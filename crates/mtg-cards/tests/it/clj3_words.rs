//! Goal: the rules of every full card of the corpus say no more than its words: a question whether to do something stands
//! in a text that leaves something to a player, and an ability that waits for one step is no ability that waits for a
//! step only to wait for another (it would use the stack twice).
use std::path::Path;

use serde_json::Value;

/// Whether `test` holds for a field of `value`, at any depth.
fn any(value: &Value, test: &dyn Fn(&str, &Value) -> bool) -> bool {
    match value {
        Value::Object(fields) => fields
            .iter()
            .any(|(key, field)| test(key, field) || any(field, test)),
        Value::Array(rows) => rows.iter().any(|row| any(row, test)),
        _ => false,
    }
}

/// The delayed trigger waits for a step and does nothing but wait for another.
fn waits_to_wait(key: &str, trigger: &Value) -> bool {
    let step = |trigger: &Value| trigger.pointer("/when/StepBegins").is_some();
    key == "DelayedTrigger"
        && step(trigger)
        && matches!(trigger.get("effects").and_then(Value::as_array).map(Vec::as_slice),
            Some([only]) if only.get("DelayedTrigger").is_some_and(step))
}

/// All the printed text of a card.
fn text_of(card: &Value) -> String {
    let own = card.get("oracle_text").and_then(Value::as_str);
    let faces = card.get("card_faces").and_then(Value::as_array);
    own.into_iter()
        .chain(
            faces
                .into_iter()
                .flatten()
                .filter_map(|face| face.get("oracle_text")?.as_str()),
        )
        .collect::<Vec<_>>()
        .join("\n")
        .to_lowercase()
}

/// Whether the text leaves something to a player: "may", "up to", a choice, or two piles, of which one is chosen.
fn leaves_a_choice(text: &str) -> bool {
    ["may", "up to", "unless", "choose", "choice", "pile"]
        .iter()
        .any(|word| text.contains(word))
}

#[test]
fn the_rules_ask_and_wait_no_more_than_the_words() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let (mut read, mut found) = (0, Vec::new());
    for entry in std::fs::read_dir(root.join("cards")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|kind| kind != "json") {
            continue;
        }
        let rules = std::fs::read_to_string(&path).unwrap();
        // Only the cards that hold one of the two forms are read.
        if !rules.contains("\"May\"") && !rules.contains("\"DelayedTrigger\"") {
            continue;
        }
        let rules: Value = serde_json::from_str(&rules).unwrap();
        let name = path.file_name().unwrap();
        let Ok(card) = std::fs::read_to_string(root.join("tests/fixtures/corpus").join(name))
        else {
            continue;
        };
        if rules.get("impl_status").and_then(Value::as_str) != Some("Full") {
            continue;
        }
        read += 1;
        let text = text_of(&serde_json::from_str(&card).unwrap());
        if any(&rules, &|key, _| key == "May") && !leaves_a_choice(&text) {
            found.push(format!(
                "{}: a question its text does not leave",
                name.display()
            ));
        }
        if any(&rules, &waits_to_wait) {
            found.push(format!(
                "{}: a wait for a step to wait for a step",
                name.display()
            ));
        }
    }
    assert!(read > 1000, "{read} cards read");
    assert!(found.is_empty(), "{found:#?}");
}
