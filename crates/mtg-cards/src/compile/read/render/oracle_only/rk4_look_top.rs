//! rk4: a look at the one top card of another player's library (checker only): "Look at the top card of target player's
//! library.", "You may put that card into their graveyard.", "You may put that card on the bottom of that player's
//! library." The rules move the card, or the part not chosen, back on top, which the print does not say.

use serde_json::{Value, json};

use super::standin::with_effects;
use crate::ability::Ability;

/// Whose library it is, and the words for that player after they are named.
fn whose(who: &Value, targets: &Value) -> Option<(&'static str, &'static [&'static str])> {
    const LATER: &[&str] = &["that player's", "their"];
    if *who == json!("Defending") {
        return Some(("defending player's", LATER));
    }
    if *who != json!({ "Target": 0 }) {
        return None;
    }
    match targets.as_array()?.as_slice() {
        [spec] if *spec == json!({ "what": "Player" }) => Some(("target player's", LATER)),
        [spec] if *spec == json!({ "what": "Opponent" }) => Some(("target opponent's", LATER)),
        _ => None,
    }
}

/// The step that puts what `name` is bound to on this place of its owner's library: the order says nothing of one card.
fn put_back(step: &Value, name: &str, place: &str) -> bool {
    let to = &step["Move"]["to"]["Library"];
    let keys = |value: &Value| value.as_object().map_or(0, serde_json::Map::len);
    step["Move"]["what"] == json!({ "Bound": name })
        && to["place"] == json!(place)
        && keys(&step["Move"]) == 2
        && keys(to) == 1 + usize::from(to.get("order").is_some())
}

/// The sentences of the look and what follows it.
fn sentences(steps: &[Value], targets: &Value) -> Option<Vec<String>> {
    let (look, rest) = steps.split_first()?;
    let look = look.get("LookAtTop")?.as_object()?;
    // One card, looked at by you: only the player and the name are said.
    (look.len() == 2).then_some(())?;
    let name = look.get("as")?.as_str()?;
    let (owner, later) = whose(look.get("who")?, targets)?;
    let first = format!("look at the top card of {owner} library");
    let (choose, kept, left) = match rest {
        [] => return Some(vec![first]),
        [back] if put_back(back, name, "Top") => return Some(vec![first]),
        [choose, kept, left] => (choose.get("Choose")?, kept, left),
        _ => return None,
    };
    let taken = choose.get("as")?.as_str()?;
    let other = choose.get("rest_as")?.as_str()?;
    let may = json!({ "from": { "Bound": name }, "count": { "min": 0, "max": null }, "as": taken, "rest_as": other });
    if *choose != may || !put_back(left, other, "Top") {
        return None;
    }
    let grave = json!({ "Move": { "what": { "Bound": taken }, "to": "Graveyard" } });
    let place = if *kept == grave {
        ("into", "graveyard")
    } else if put_back(kept, taken, "Bottom") {
        ("on the bottom of", "library")
    } else {
        return None;
    };
    Some(
        later
            .iter()
            .map(|whose| {
                format!(
                    "{first}. You may put that card {} {whose} {}",
                    place.0, place.1
                )
            })
            .collect(),
    )
}

/// Adds the wordings of a look at the top card of a library.
pub(super) fn add(ability: &Ability, texts: &mut Vec<String>) {
    let Ok(value) = serde_json::to_value(ability) else {
        return;
    };
    let Some(body) = value.as_object().and_then(|map| map.values().next()) else {
        return;
    };
    let Some(steps) = body.get("effects").and_then(Value::as_array) else {
        return;
    };
    let none = Value::Null;
    let targets = body.get("targets").unwrap_or(&none);
    for sentence in sentences(steps, targets).unwrap_or_default() {
        for text in with_effects(ability, &sentence) {
            if !texts.contains(&text) {
                texts.push(text);
            }
        }
    }
}
