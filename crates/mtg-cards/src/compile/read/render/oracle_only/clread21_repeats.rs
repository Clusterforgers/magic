//! "If you do, draw a card and repeat this process.", "If two cards that share a color were milled this way, repeat this
//! process.", "If you control eight or more lands, repeat this process once." (checker only): an ability whose one step
//! is a repeat done at least once. The steps of a pass are written once, a stand-in where the next pass begins, and the
//! stand-in makes way for the words. A pass begins again when a condition holds after its steps, or when the last thing
//! the pass did sets a flag (`Let` 1, and `Let` 0 otherwise). Steps beside the repeat, another bound and a flag set before
//! other steps have no such wording: "this process" would be more or less than what is repeated.

use crate::seek::Seek as _;
use serde_json::{Map, Value, json};

use super::clread5_idioms::times;
use super::twin_json::{inner, inner_mut};
use super::w4d_parts::wordings;
use crate::ability::Ability;
use crate::effect::MOST_PASSES;
use crate::value::Condition;

/// A number no card prints: the life gained in place of the next pass.
const STAND_IN: u64 = 777;

/// The words of a condition no card of the idiom has beside its own.
const HELD: &str = "you control a Swamp";

/// Adds the wordings of an ability that is one repeated process.
pub(super) fn add(ability: &Ability, texts: &mut Vec<String>) {
    if ability.effects().len() != 1 {
        return;
    }
    let Ok(value) = serde_json::to_value(ability) else {
        return;
    };
    for text in worded(&value).unwrap_or_default() {
        if !texts.contains(&text) {
            texts.push(text);
        }
    }
}

/// Leaves out the wordings of "repeat this process" for an ability that does something beside a repeat done at least once:
/// a writer that joins the sentences of its steps would make the process more or less than what is repeated.
pub(super) fn keep(ability: &Ability, texts: &mut Vec<String>) {
    let process = |text: &String| text.contains("epeat this process");
    if texts.iter().any(process)
        && serde_json::to_value(ability).is_ok_and(|value| beside_others(&value))
    {
        texts.retain(|text| !process(text));
    }
}

/// Whether a list of steps holds a repeat done at least once and another step.
fn beside_others(value: &Value) -> bool {
    match value {
        Value::Array(all) => {
            let repeats = |step: &Value| {
                step.pointer("/RepeatWhile/at_least_once") == Some(&Value::Bool(true))
            };
            all.len() > 1 && all.iter().any(repeats) || all.iter().any(beside_others)
        }
        Value::Object(map) => map.values().any(beside_others),
        _ => false,
    }
}

/// The wordings of the ability, `None` when it is no such repeat.
fn worded(value: &Value) -> Option<Vec<String>> {
    if times(value, "RepeatWhile") != 1 || value.to_string().contains(&STAND_IN.to_string()) {
        return None;
    }
    let [step] = inner(value)?.get("effects")?.as_array()?.as_slice() else {
        return None;
    };
    let repeat = step.get("RepeatWhile")?.as_object()?;
    let again = again(repeat)?;
    let condition = repeat.get("condition")?;
    let pass = repeat.get("effects")?.as_array()?;
    let (steps, held) = match flag(condition) {
        Some(name) => (flagged(pass, name, repeat)?, None),
        None => conditional(pass, condition)?,
    };
    let mut plain = value.clone();
    *inner_mut(&mut plain)?.get_mut("effects")? = Value::Array(steps);
    let said = wordings(&plain)
        .iter()
        .filter_map(|text| said(text, again, held))
        .collect();
    Some(said)
}

/// The words that begin the next pass, by the most passes: as many as it takes, or one more. `None` for a repeat that
/// may do nothing, asks a player or has another bound.
fn again(repeat: &Map<String, Value>) -> Option<&'static str> {
    let known = ["condition", "effects", "most", "at_least_once"];
    if !repeat.keys().all(|key| known.contains(&key.as_str()))
        || repeat.get("at_least_once") != Some(&Value::Bool(true))
    {
        return None;
    }
    match repeat.get("most")?.as_u64()? {
        2 => Some("epeat this process once"),
        most if most == u64::from(MOST_PASSES) => Some("epeat this process"),
        _ => None,
    }
}

/// The step written in place of the next pass.
fn stand_in() -> Value {
    json!({"GainLife": {"amount": STAND_IN}})
}

/// The name of the flag the condition asks for.
fn flag(condition: &Value) -> Option<&str> {
    let compare = condition.get("Compare")?;
    let name = compare.pointer("/left/Bound")?.as_str()?;
    (compare.get("op")? == "Eq" && compare.get("right")?.as_u64() == Some(1)).then_some(name)
}

/// The steps of a pass whose last step is a condition that sets the flag as its last act and clears it otherwise, with the
/// stand-in where it is set.
fn flagged(pass: &[Value], name: &str, repeat: &Map<String, Value>) -> Option<Vec<Value>> {
    let mentions = Value::Object(repeat.clone())
        .to_string()
        .matches(&format!("\"{name}\""))
        .count();
    let set = |to: u32| json!({"Let": {"as": name, "amount": to}});
    let mut steps = pass.to_vec();
    let branch = steps.last_mut()?.get_mut("If")?.as_object_mut()?;
    if mentions != 3 || branch.remove("otherwise")? != json!([set(0)]) {
        return None;
    }
    let last = branch.get_mut("then")?.as_array_mut()?.last_mut()?;
    if *last != set(1) {
        return None;
    }
    *last = stand_in();
    Some(steps)
}

/// The steps of a pass followed by the stand-in under the condition, with the words of a condition written as `HELD`.
fn conditional(pass: &[Value], condition: &Value) -> Option<(Vec<Value>, Option<&'static str>)> {
    // "If you do" would be about the last step of the pass, which the condition of a repeat does not ask for.
    if condition.to_string().contains("Performed") {
        return None;
    }
    let held = shared_color(pass, condition);
    let asked = if held.is_some() {
        json!({"Compare": {
            "left": {"Count": [{"Subtype": "Swamp"}, {"ControlledBy": "You"}]}, "op": "Ge", "right": 1,
        }})
    } else {
        condition.clone()
    };
    let mut steps = pass.to_vec();
    steps.push(json!({"If": {"condition": asked, "then": [stand_in()]}}));
    Some((steps, held))
}

/// "two cards that share a color were milled this way": what the last step of the pass milled holds two such cards.
fn shared_color(pass: &[Value], condition: &Value) -> Option<&'static str> {
    let milled = pass.last()?.pointer("/Mill/as")?.as_str()?;
    [
        (json!([]), "two cards that share a color were milled this way"),
        (
            json!([{"Not": {"Type": "Land"}}]),
            "two nonland cards that share a color were milled this way",
        ),
    ]
    .into_iter()
    .find_map(|(kind, words)| {
        let with = |pred: Value| {
            let mut all = kind.as_array().cloned().unwrap_or_default();
            all.push(pred);
            Value::Array(all)
        };
        let shares = with(json!({"SharesColor": "Candidate"}));
        let pair = json!({"Test": {
            "left": {"CountOf": {"of": {"Bound": milled}, "filter": shares}}, "op": "Ge", "right": 2,
        }});
        let asked = json!({"CountOf": {
            "subject": {"Bound": milled}, "selector": with(pair), "op": "Ge", "right": 1,
        }});
        let plain: Condition = serde_json::from_value(asked).ok()?;
        (serde_json::to_value(plain).ok()? == *condition).then_some(words)
    })
}

/// The text with the words of the next pass in place of the stand-in, and those of its condition.
fn said(text: &str, again: &str, held: Option<&str>) -> Option<String> {
    let gained = format!("gain {STAND_IN} life");
    let (before, after) = text.cut_once(&gained)?;
    if after.contains(&gained) || before.ends_with("also ") || text.contains("hen you do, ") {
        return None;
    }
    let text = if let Some(before) = before.strip_suffix("You ") {
        format!("{before}R{again}{after}")
    } else {
        let before = before.strip_suffix("you ").unwrap_or(before);
        format!("{before}r{again}{after}")
    };
    match held {
        None => Some(text),
        Some(words) => {
            let (before, after) = text.split_once(HELD)?;
            Some(format!("{before}{words}{after}"))
        }
    }
}
