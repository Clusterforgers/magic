//! Whose control a card returns under when the print does not say (CR 110.2a): that of the player the effect belongs to.
//! "When ~ dies, return it to the battlefield." is a move under your control: said of a stolen creature it is the
//! thief who gets it. A move with no `under` goes to the card's owner, which the print says ("under its owner's
//! control", "from your graveyard").

use serde_json::{Value, json};

use crate::ability::Ability;

/// The words of a return that names no controller.
const RETURNS: [&str; 5] = [
    "return it to the battlefield",
    "return ~ to the battlefield",
    "return this card to the battlefield",
    "return that card to the battlefield",
    "return the exiled card to the battlefield",
];
/// The words that name the controller the bare return has.
const YOURS: &str = " under your control";

/// Whether the text has a return whose sentence names neither a controller nor the graveyard of a player.
fn bare(text: &str) -> bool {
    RETURNS.iter().any(|words| {
        text.match_indices(words).any(|(at, _)| {
            let from = text[..at].rfind(". ").map_or(0, |end| end + 2);
            let to = text[at..].find('.').map_or(text.len(), |end| at + end);
            let sentence = &text[from..to];
            !sentence.contains(" under ") && !sentence.contains(" graveyard")
        })
    })
}

/// Whether a move of the card itself onto the battlefield names no controller.
fn unowned(value: &Value) -> bool {
    match value {
        Value::Array(all) => all.iter().any(unowned),
        Value::Object(map) => {
            map.get("Move").is_some_and(|moved| {
                moved.get("what") == Some(&json!("This"))
                    && ["Battlefield", "R6502BattlefieldAs"].iter().any(|to| {
                        moved
                            .pointer(&format!("/to/{to}"))
                            .is_some_and(|entry| entry.get("under").is_none())
                    })
            }) || map.values().any(unowned)
        }
        _ => false,
    }
}

/// Whether a move onto the battlefield is under your control.
fn yours(value: &Value) -> bool {
    match value {
        Value::Array(all) => all.iter().any(yours),
        Value::Object(map) => {
            map.get("Move").is_some_and(|moved| {
                ["Battlefield", "R6502BattlefieldAs"]
                    .iter()
                    .any(|to| moved.pointer(&format!("/to/{to}/under")) == Some(&json!("You")))
            }) || map.values().any(yours)
        }
        _ => false,
    }
}

/// Adds the wordings of a return under your control that leave the control unsaid, and drops those of a permanent that
/// dies and returns under its owner's.
pub(super) fn clread27_returned(ability: &Ability, texts: &mut Vec<String>) {
    if !texts.iter().any(|text| text.contains("to the battlefield")) {
        return;
    }
    let Ok(value) = serde_json::to_value(ability) else {
        return;
    };
    let dies = json!({"ZoneChange": {"what": ["This"], "from": "Battlefield", "to": "Graveyard"}});
    if value.pointer("/Triggered/when") == Some(&dies) && unowned(&value) {
        texts.retain(|text| !bare(text));
    }
    if yours(&value) {
        let unsaid: Vec<String> = texts
            .iter()
            .filter(|text| text.matches(YOURS).count() == 1)
            .map(|text| text.replacen(YOURS, "", 1))
            .filter(|text| bare(text) && !texts.contains(text))
            .collect();
        texts.extend(unsaid);
    }
}
