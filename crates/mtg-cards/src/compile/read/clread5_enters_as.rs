//! A card put onto the battlefield that is something else from the moment it enters ("Return it to the battlefield. It's
//! a Zombie in addition to its other types.", CR 611.2e). The prints say it in a sentence after the move, so
//! `Destination::R6502BattlefieldAs` is worded as the move and a change after it; the same two steps in the data, where
//! the card enters first and changes after, are not what such a sentence says.

use serde_json::{Map, Value, json};

use crate::ability::Ability;

/// The name the permanent has in the two steps the move is worded as.
const ENTERED: &str = "clread5 entered as";

/// Openings of a sentence that says what a permanent is, not what it becomes.
const IS: [&str; 12] = [
    ". It's a ",
    ". It's an ",
    ". They're ",
    ". That creature is ",
    ". Each of them is ",
    ". Each of those creatures is ",
    ". That permanent is ",
    ". Those creatures are ",
    ", and it's a ",
    " and it's a ",
    " and they're ",
    ", and they're ",
];

/// Adds the wordings of an ability that puts cards onto the battlefield as something: those of the move with the change
/// said after it.
pub(super) fn clread5_wordings(
    ability: &Ability,
    wordings: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    if !ability
        .effects()
        .iter()
        .any(|effect| mentions(effect, "R6502BattlefieldAs"))
    {
        return;
    }
    let Ok(mut value) = serde_json::to_value(ability) else {
        return;
    };
    if split(&mut value) != 1 {
        return;
    }
    let Ok(said) = serde_json::from_value::<Ability>(value) else {
        return;
    };
    for text in wordings(&said) {
        if !texts.contains(&text) {
            texts.push(text);
        }
    }
}

/// Drops the wordings that say what a permanent is when the data changes it only after it entered.
pub(super) fn clread5_keep(ability: &Ability, texts: &mut Vec<String>) {
    if !texts
        .iter()
        .any(|text| IS.iter().any(|is| text.contains(is)))
    {
        return;
    }
    if serde_json::to_value(ability).is_ok_and(|value| changes_late(&value)) {
        texts.retain(|text| !IS.iter().any(|is| text.contains(is)));
    }
}

/// Whether the JSON of the effect has the word.
fn mentions(effect: &crate::effect::Effect, word: &str) -> bool {
    serde_json::to_string(effect).is_ok_and(|text| text.contains(word))
}

/// The steps after `at` that put counters on the permanent named: said before what it is.
fn counters_after(steps: &[Value], at: usize, name: &str) -> usize {
    let bound = json!({"Bound": name});
    steps[at + 1..]
        .iter()
        .take_while(|step| step.pointer("/PutCounters/on") == Some(&bound))
        .count()
}

/// Words every move onto the battlefield as something as the move and the change after it, and counts them.
fn split(value: &mut Value) -> usize {
    match value {
        Value::Array(steps) => {
            let mut found = steps.iter_mut().map(split).sum();
            let mut at = 0;
            while at < steps.len() {
                if let Some((change, name)) = split_move(&mut steps[at]) {
                    if let Some(name) = name {
                        for step in &mut steps[at + 1..] {
                            rename(step, &name);
                        }
                    }
                    let after = at + 1 + counters_after(steps, at, ENTERED);
                    steps.insert(after, change);
                    found += 1;
                }
                at += 1;
            }
            found
        }
        Value::Object(map) => map.values_mut().map(split).sum(),
        _ => 0,
    }
}

/// The step as a plain move, with the change to say after it and the name the permanent had.
fn split_move(step: &mut Value) -> Option<(Value, Option<String>)> {
    let moved = step.get_mut("Move")?.as_object_mut()?;
    let entry = moved.get("to")?.get("R6502BattlefieldAs")?.as_object()?;
    let becomes = entry
        .get("becomes")?
        .as_array()
        .filter(|all| !all.is_empty())?;
    if entry.contains_key("r122_typed_counters") {
        return None;
    }
    let mut plain = Map::new();
    if let Some(under) = entry.get("under") {
        plain.insert("under".to_owned(), under.clone());
    }
    let down = entry.contains_key("face_down");
    if let Some(tapped) = entry.get("tapped") {
        plain.insert("tapped".to_owned(), tapped.clone());
    }
    if let Some(counters) = entry.get("r110_counters") {
        plain.insert("counters".to_owned(), counters.clone());
    }
    if down && plain.keys().any(|key| key != "under") {
        return None;
    }
    let change = json!({"Continuous": {
        "affected": {"Bound": ENTERED}, "mods": becomes, "duration": "Forever",
    }});
    let to = if down {
        "BattlefieldFaceDown"
    } else {
        "Battlefield"
    };
    let name = moved.get("as").and_then(Value::as_str).map(str::to_owned);
    moved.insert("to".to_owned(), json!({to: plain}));
    moved.insert("as".to_owned(), json!(ENTERED));
    Some((change, name))
}

/// The move and the change said after it, for a step that puts something onto the battlefield as something, with the name
/// the step gives the permanent.
pub(super) fn entered_as(step: &Value) -> Option<[Value; 2]> {
    let mut moved = step.clone();
    let (mut change, name) = split_move(&mut moved)?;
    if let Some(name) = name {
        rename_to(&mut change, &name);
        moved["Move"]["as"] = json!(name);
    }
    Some([moved, change])
}

/// Names the permanent of the two steps as the card does.
fn rename_to(change: &mut Value, name: &str) {
    change["Continuous"]["affected"] = json!({ "Bound": name });
}

/// Names the permanent as the two steps do wherever the data names it `name`.
fn rename(value: &mut Value, name: &str) {
    match value {
        Value::Array(all) => all.iter_mut().for_each(|each| rename(each, name)),
        Value::Object(map) => {
            if map.len() == 1 && map.get("Bound").and_then(Value::as_str) == Some(name) {
                map.insert("Bound".to_owned(), json!(ENTERED));
            }
            map.values_mut().for_each(|each| rename(each, name));
        }
        _ => {}
    }
}

/// Whether a card is put onto the battlefield in one step and changed for good in the next.
fn changes_late(value: &Value) -> bool {
    match value {
        Value::Array(steps) => {
            steps.iter().any(changes_late)
                || steps.iter().enumerate().any(|(at, step)| {
                    let to = step.pointer("/Move/to").and_then(Value::as_object);
                    let enters = to.is_some_and(|to| {
                        to.contains_key("Battlefield") || to.contains_key("BattlefieldFaceDown")
                    });
                    let what = step.pointer("/Move/what");
                    let name = step.pointer("/Move/as").and_then(Value::as_str);
                    let arrived = steps.get(at + 1).and_then(|next| next.get("Continuous"));
                    if enters
                        && arrived.is_some_and(|change| {
                            change.pointer("/affected/Arrived/of") == what
                                && change.get("duration") == Some(&json!("Forever"))
                        })
                    {
                        return true;
                    }
                    let Some(name) = name.filter(|name| enters && *name != ENTERED) else {
                        return false;
                    };
                    let next = steps.get(at + 1 + counters_after(steps, at, name));
                    let change = next.and_then(|next| next.get("Continuous"));
                    change.is_some_and(|change| {
                        change.get("affected") == Some(&json!({"Bound": name}))
                            && change.get("duration") == Some(&json!("Forever"))
                    })
                })
        }
        Value::Object(map) => map.values().any(changes_late),
        _ => false,
    }
}
