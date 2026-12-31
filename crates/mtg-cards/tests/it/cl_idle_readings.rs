//! Goal: what the readers of a sample found wrong in one card stands wrong in no other: an ability that waits "this combat"
//! ends with the combat, and a card asked for two card types by two sentences is asked for both, as one card can have both.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use rstest::rstest;
use serde_json::{Value, json};

/// Whether `found` holds for a node of the tree.
fn any(value: &Value, found: &dyn Fn(&Value) -> bool) -> bool {
    found(value)
        || match value {
            Value::Object(map) => map.values().any(|inner| any(inner, found)),
            Value::Array(all) => all.iter().any(|inner| any(inner, found)),
            _ => false,
        }
}

/// The subject and the card type a branch asks for.
fn typed(branch: &Value) -> Option<(&Value, &Value)> {
    let asked = branch.get("If")?.get("condition")?.get("Matches")?;
    let [one] = asked.get("selector")?.as_array()?.as_slice() else {
        return None;
    };
    Some((asked.get("subject")?, one.get("Type")?))
}

/// Whether a branch asks for a second card type of its subject only when the first is missing.
fn hides_a_type(node: &Value) -> bool {
    let Some((subject, first)) = typed(node) else {
        return false;
    };
    let branch = &node["If"];
    let asks = |steps: &Value| -> Vec<Value> {
        let steps = steps.as_array().into_iter().flatten();
        steps
            .filter_map(typed)
            .filter(|(of, kind)| *of == subject && *kind != first)
            .map(|(_, kind)| kind.clone())
            .collect()
    };
    let with = asks(&branch["then"]);
    asks(&branch["otherwise"])
        .iter()
        .any(|kind| !with.contains(kind))
}

/// Whether a delayed trigger that triggers again and again names no end.
fn waits_on(node: &Value) -> bool {
    node.get("DelayedTrigger")
        .is_some_and(|waits| waits["once"] == json!(false) && waits.get("until").is_none())
}

/// What the rules say of a card and its text does not.
fn faults(text: &str, rules: &Value) -> Vec<&'static str> {
    let mut out = Vec::new();
    // "Whenever that creature ... this combat, ...": the words of the event itself, before its comma.
    let combat = text.split(['.', '\n']).any(|line| {
        line.split_once("henever that ")
            .and_then(|(_, event)| event.split(',').next())
            .is_some_and(|event| event.ends_with("this combat"))
    });
    if combat && any(rules, &waits_on) {
        out.push("the ability waits longer than this combat");
    }
    // "Otherwise, if" and "If it isn't" say that the second is asked only without the first.
    let twice = text.matches("If it was a").count() + text.matches("If it's a").count() > 1;
    if twice && any(rules, &hides_a_type) {
        out.push("a card of both types is asked for one");
    }
    out
}

fn wait(until: Value) -> Value {
    let mut waits = json!({"DelayedTrigger": {"when": {}, "once": false, "effects": []}});
    if !until.is_null() {
        waits["DelayedTrigger"]["until"] = until;
    }
    waits
}

fn two_types(with: Value) -> Value {
    let asks = |kind: &str, then: Value| json!({"If": {"condition": {"Matches": {"subject": {"Target": 0}, "selector": [{"Type": kind}]}}, "then": then}});
    let mut first = asks("Creature", with);
    first["If"]["otherwise"] = json!([asks("Land", json!([]))]);
    first
}

const COMBAT: &str =
    "Whenever that creature deals combat damage to a player this combat, draw a card.";
const TYPES: &str =
    "If it was a creature card, draw a card. If it was a land card, you gain 1 life.";

#[rstest]
#[case::no_end(COMBAT, wait(Value::Null), 1)]
#[case::ends(COMBAT, wait(json!("UntilEndOfCombat")), 0)]
#[case::this_turn(
    "Whenever that creature deals combat damage to a player this turn, draw a card.",
    wait(Value::Null),
    0
)]
#[case::one_type(TYPES, two_types(json!([])), 1)]
#[case::both_types(
    TYPES,
    two_types(json!([{"If": {"condition": {"Matches": {"subject": {"Target": 0}, "selector": [{"Type": "Land"}]}}, "then": []}}])),
    0
)]
#[case::said_otherwise(
    "If it was a creature card, draw a card. Otherwise, if it was a land card, you gain 1 life.",
    two_types(json!([])),
    0
)]
fn a_reading_is_judged(#[case] text: &str, #[case] rules: Value, #[case] wrong: usize) {
    assert_eq!(faults(text, &rules).len(), wrong);
}

#[test]
fn no_card_of_the_corpus_repeats_a_fault_of_the_sample() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut wrong = Vec::new();
    let mut read = 0;
    for entry in std::fs::read_dir(root.join("cards")).unwrap().flatten() {
        let record = root.join("tests/fixtures/corpus").join(entry.file_name());
        let (true, Ok(record)) = (
            entry.path().extension().is_some_and(|kind| kind == "json"),
            std::fs::read_to_string(record),
        ) else {
            continue;
        };
        let record: Value = serde_json::from_str(&record).unwrap();
        let faces = record["card_faces"].as_array().into_iter().flatten();
        let texts: Vec<&str> = std::iter::once(&record)
            .chain(faces)
            .filter_map(|face| face["oracle_text"].as_str())
            .collect();
        let text = texts.join("\n");
        read += 1;
        // Only the few texts that say either are worth reading the rules for.
        if !text.contains("this combat") && !text.contains("If it") {
            continue;
        }
        let rules: Value =
            serde_json::from_str(&std::fs::read_to_string(entry.path()).unwrap()).unwrap();
        for fault in faults(&text, &rules) {
            wrong.push(format!("{}: {fault}", entry.file_name().to_string_lossy()));
        }
    }
    assert!(read > 15_000, "{read} cards read");
    assert!(wrong.is_empty(), "{wrong:#?}");
}
