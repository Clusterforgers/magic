//! clread10: a spell that the player it touched may copy (checker only): "Return target creature to its owner's hand. Then
//! that creature's controller may pay {U}{U}. If the player does, they may copy this spell and may choose a new target for
//! that copy." The deed before it and the cost are said by the writers that know them.

use crate::seek::Seek as _;
use serde_json::{Value, json};

use super::w4d_parts::wordings;
use crate::ability::Ability;

/// Adds the wordings of a spell in the shape.
pub(super) fn add(ability: &Ability, texts: &mut Vec<String>) {
    if !matches!(ability, Ability::Spell { .. }) {
        return;
    }
    let Ok(value) = serde_json::to_value(ability) else {
        return;
    };
    for text in said(&value).unwrap_or_default() {
        if !texts.contains(&text) {
            texts.push(text);
        }
    }
}

/// The wordings of the spell: its deeds and the offer to copy it.
fn said(value: &Value) -> Option<Vec<String>> {
    let spell = value.get("Spell")?;
    let [target] = spell.get("targets")?.as_array()?.as_slice() else {
        return None;
    };
    if target.as_object()?.keys().any(|key| key != "what") {
        return None;
    }
    let (offer, deeds) = spell.get("effects")?.as_array()?.split_last()?;
    if deeds.is_empty() {
        return None;
    }
    let (who, player) = toucher(target.get("what")?)?;
    let copies = json!({"May": {"who": who, "effects": [
        {"CopySpell": {"what": "This", "who": who, "new_targets": true}}
    ]}});
    let copy = "may copy this spell and may choose a new target for that copy.";
    let offers: Vec<String> = if *offer == copies {
        vec![format!("{player} {copy}")]
    } else {
        let pay = offer.get("Pay")?;
        let cost = pay.get("cost")?;
        if *offer != json!({"Pay": {"who": who, "cost": cost, "paid": [copies]}}) {
            return None;
        }
        costs(cost)
            .iter()
            .map(|cost| format!("{player} may {cost}. If the player does, they {copy}"))
            .collect()
    };
    let mut before = value.clone();
    let spell = before.get_mut("Spell")?.as_object_mut()?;
    spell.insert("effects".to_owned(), json!(deeds));
    let deeds = wordings(&before);
    let mut said = Vec::new();
    for deed in &deeds {
        for offer in &offers {
            said.push(format!("{deed} {}", super::w4d_parts::capitalized(offer)));
            said.push(format!("{deed} Then {offer}"));
        }
    }
    Some(said)
}

/// The player the one target names, and the words for them.
fn toucher(what: &Value) -> Option<(Value, String)> {
    if *what == json!("Player") {
        return Some((json!({"Target": 0}), "that player".to_owned()));
    }
    if *what == json!("AnyTarget") {
        let who = json!({"OrController": {"Target": 0}});
        return Some((who, "that player or that permanent's controller".to_owned()));
    }
    let kinds = what.get("Object")?.as_array()?;
    if kinds.contains(&json!({"In": "Stack"})) {
        return None;
    }
    let noun = if kinds.contains(&json!({"Type": "Creature"})) {
        "creature"
    } else {
        "permanent"
    };
    let who = json!({"ControllerOf": {"Target": 0}});
    Some((who, format!("that {noun}'s controller")))
}

/// The ways to say what a player may pay: "pay {U}{U}", "sacrifice a land of their choice".
fn costs(cost: &Value) -> Vec<String> {
    let probe = json!({"Spell": {"effects": [{"Pay": {"cost": cost, "paid": [{"Draw": {}}]}}]}});
    let mut said: Vec<String> = wordings(&probe)
        .iter()
        .filter_map(|text| text.strip_prefix("You may "))
        .filter_map(|text| text.cut_once(". If you do, "))
        .map(|(cost, _)| cost.to_owned())
        .collect();
    let given = cost
        .as_array()
        .is_some_and(|items| matches!(items.as_slice(), [only] if only.get("Sacrifice").is_some()));
    if given {
        let chosen: Vec<String> = said
            .iter()
            .filter(|text| !text.ends_with(" of their choice"))
            .map(|text| format!("{text} of their choice"))
            .collect();
        said.extend(chosen);
    }
    said
}
