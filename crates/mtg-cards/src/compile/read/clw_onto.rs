//! clw: a card put onto the battlefield where the writers know the same steps with the card put into the hand: "mill four
//! cards. You may put a permanent card from among them onto the battlefield." The ability is written with the hand for
//! the battlefield, and the one place the text says the hand says the battlefield instead, tapped or not.

use serde_json::{Value, json};

use crate::ability::Ability;

/// The words of the hand and what they are for the battlefield.
const HAND: [(&str, &str); 2] = [
    (" into your hand", " onto the battlefield"),
    (" to your hand", " to the battlefield"),
];

/// Adds the wordings of an ability that puts cards onto the battlefield in one step, when no other writer words it.
pub(super) fn clw_onto_wordings(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    if !texts.is_empty() || super::written_memo::in_parts() {
        return;
    }
    let Ok(mut value) = serde_json::to_value(ability) else {
        return;
    };
    // Another way to the hand would be said the same way.
    if value.to_string().contains("\"Hand\"") {
        return;
    }
    let mut found = Vec::new();
    moves(&mut value, &mut found);
    let [tapped] = found.as_slice() else {
        return;
    };
    let after = if *tapped { " tapped" } else { "" };
    let Ok(twin) = serde_json::from_value::<Ability>(value) else {
        return;
    };
    for text in written(&twin) {
        let places: usize = HAND
            .iter()
            .map(|(hand, _)| text.matches(hand).count())
            .sum();
        if places != 1 {
            continue;
        }
        for (hand, battlefield) in HAND {
            if text.contains(hand) {
                let said = text.replace(hand, &format!("{battlefield}{after}"));
                if !texts.contains(&said) {
                    texts.push(said);
                }
            }
        }
    }
}

/// Every move of an object a step named onto the battlefield turned into one to the hand; whether each was tapped. A
/// move with any other rider keeps its place.
fn moves(value: &mut Value, found: &mut Vec<bool>) {
    match value {
        Value::Object(map) => {
            if let Some(body) = map.get_mut("Move")
                && body
                    .get("what")
                    .is_some_and(|what| what.get("Bound").is_some())
            {
                let to = body.get("to").cloned().unwrap_or(Value::Null);
                let tapped = if to == json!({ "Battlefield": {} }) {
                    Some(false)
                } else if to == json!({ "Battlefield": { "tapped": true } }) {
                    Some(true)
                } else {
                    None
                };
                if let Some(tapped) = tapped {
                    body["to"] = json!("Hand");
                    found.push(tapped);
                }
                return;
            }
            map.values_mut().for_each(|child| moves(child, found));
        }
        Value::Array(items) => items.iter_mut().for_each(|item| moves(item, found)),
        _ => {}
    }
}
