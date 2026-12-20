//! gn1ct: a change whose size a condition picks (`Amount::When` in its power and toughness) is worded as the change
//! without the condition and the bigger one "instead": "Target creature gets -1/-1 until end of turn. That creature gets
//! -13/-13 until end of turn instead if a creature died this turn.", "Creatures you control get +1/+1 until end of turn.
//! If you have the city's blessing, those creatures get +2/+2 until end of turn instead."

use serde_json::{Value, json};

use super::conditional::condition_texts;
use super::render::capitalize;
use crate::ability::Ability;
use crate::value::Condition;

/// The most wordings one such ability adds.
const MOST: usize = 2048;

/// The conditions of the `When` amounts inside a value.
fn conditions(value: &Value, out: &mut Vec<Value>) {
    match value {
        Value::Object(map) => {
            if let Some(when) = map.get("When") {
                out.push(when.get("condition").cloned().unwrap_or(Value::Null));
                return;
            }
            map.values().for_each(|inner| conditions(inner, out));
        }
        Value::Array(list) => list.iter().for_each(|inner| conditions(inner, out)),
        _ => {}
    }
}

/// The value with each `When` amount taken as its `then` or `otherwise` side, and each multiple of a number worked
/// out ("-1 times 13" is -13).
fn picked(value: &Value, then: bool) -> Value {
    match value {
        Value::Object(map) => {
            if let Some(when) = map.get("When") {
                let side = if then { "then" } else { "otherwise" };
                return picked(when.get(side).unwrap_or(&Value::Null), then);
            }
            let inner: serde_json::Map<String, Value> = map
                .iter()
                .map(|(key, inner)| (key.clone(), picked(inner, then)))
                .collect();
            if let Some(times) = inner.get("Times")
                && let (Some(by), Some(of)) = (
                    times.get("by").and_then(Value::as_i64),
                    times.get("of").and_then(Value::as_i64),
                )
            {
                return json!(by * of);
            }
            Value::Object(inner)
        }
        Value::Array(list) => Value::Array(list.iter().map(|inner| picked(inner, then)).collect()),
        other => other.clone(),
    }
}

/// The words of a change after its subject, from the sentence a spell writes for it on a stand-in subject: "gets
/// -13/-13 until end of turn".
fn predicates(
    mods: &Value,
    duration: &Value,
    affected: &Value,
    subject: &str,
    written: &impl Fn(&Ability) -> Vec<String>,
) -> Vec<String> {
    let spell = json!({ "Spell": { "effects": [{ "Continuous": {
        "affected": affected, "mods": mods, "duration": duration
    } }] } });
    let Ok(spell) = serde_json::from_value::<Ability>(spell) else {
        return Vec::new();
    };
    written(&spell)
        .iter()
        .filter_map(|text| text.strip_prefix(subject))
        .map(|rest| rest.trim_end_matches('.').to_owned())
        .collect()
}

/// The ways the sentence after the first names what changed, with the words of the change for each: "that creature" or
/// "it" for one object, "those creatures" or "they" for a group.
fn anaphors(
    affected: &Value,
    mods: &Value,
    duration: &Value,
    written: &impl Fn(&Ability) -> Vec<String>,
) -> Vec<(String, String)> {
    let one = || predicates(mods, duration, &json!("This"), "~ ", written);
    let names: &[&str] = match affected {
        Value::String(name) if name == "This" => &["~", "it"],
        Value::String(name) if name == "Triggering" => &["that creature", "it"],
        Value::Object(map) if map.contains_key("Target") => &["that creature", "it"],
        Value::Object(map) if map.contains_key("Each") => {
            let many = predicates(
                mods,
                duration,
                &json!({ "Each": [{ "Type": "Creature" }] }),
                "All creatures ",
                written,
            );
            let mut found: Vec<(String, String)> = ["those creatures", "they"]
                .iter()
                .flat_map(|name| many.iter().map(|pred| ((*name).to_owned(), pred.clone())))
                .collect();
            // The group named again: "creatures you control get +2/+1 until end of turn instead".
            let spell = json!({ "Spell": { "effects": [{ "Continuous": {
                "affected": affected, "mods": mods, "duration": duration
            } }] } });
            if let Ok(spell) = serde_json::from_value::<Ability>(spell) {
                for text in written(&spell) {
                    let text = text.trim_end_matches('.');
                    let mut chars = text.chars();
                    if let Some(first) = chars.next() {
                        let lowered = format!("{}{}", first.to_lowercase(), chars.as_str());
                        found.push((String::new(), lowered));
                    }
                }
            }
            return found;
        }
        _ => return Vec::new(),
    };
    let preds = one();
    names
        .iter()
        .flat_map(|name| preds.iter().map(|pred| ((*name).to_owned(), pred.clone())))
        .collect()
}

/// Adds the wordings of an ability whose last effect is a change sized by a condition: the ability with the smaller
/// change, then the bigger one "instead" under the condition.
pub(super) fn gn1ct_instead_wordings(
    ability: &Ability,
    written: impl Fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    let Ok(value) = serde_json::to_value(ability) else {
        return;
    };
    let Some(head) = ["Spell", "Triggered", "Activated", "Loyalty"]
        .into_iter()
        .find(|head| value.get(head).is_some())
    else {
        return;
    };
    let Some(last) = value
        .pointer(&format!("/{head}/effects"))
        .and_then(Value::as_array)
        .and_then(|effects| effects.last())
        .and_then(|effect| effect.get("Continuous"))
        .cloned()
    else {
        return;
    };
    let (Some(affected), Some(mods), Some(duration)) =
        (last.get("affected"), last.get("mods"), last.get("duration"))
    else {
        return;
    };
    let mut found = Vec::new();
    conditions(mods, &mut found);
    let Some(first) = found.first() else {
        return;
    };
    if found.iter().any(|other| other != first) {
        return;
    }
    let Ok(condition) = serde_json::from_value::<Condition>(first.clone()) else {
        return;
    };
    let mut helds = condition_texts(&condition);
    // The conditions of the cast and of one object as the gn1js writers say them, and the mana spent as the cards
    // also word it ("If you cast this spell during your main phase", "five or more mana was spent to cast that spell").
    let more: Vec<String> = super::gn1js_objects::gn1js_more(&condition)
        .into_iter()
        .chain(super::gn1cte_wordings::gn1cte_spent_texts(&helds))
        .collect();
    for text in more {
        if !helds.contains(&text) {
            helds.push(text);
        }
    }
    if helds.is_empty() {
        return;
    }
    let (smaller, bigger) = (picked(mods, false), picked(mods, true));
    // A size change of nothing is no first sentence: "+0/+0 ... instead" is said as the condition alone.
    let nothing = json!({ "ModifyPT": { "power": 0, "toughness": 0 } });
    if smaller
        .as_array()
        .is_some_and(|list| list.contains(&nothing))
    {
        return;
    }
    let mut base = value.clone();
    let count = base
        .pointer(&format!("/{head}/effects"))
        .and_then(Value::as_array)
        .map_or(0, Vec::len);
    let Some(slot) = base.pointer_mut(&format!("/{head}/effects/{}/Continuous/mods", count - 1))
    else {
        return;
    };
    *slot = smaller;
    let Ok(base) = serde_json::from_value::<Ability>(base) else {
        return;
    };
    let named = anaphors(affected, &bigger, duration, &written);
    let mut more = Vec::new();
    'all: for head in written(&base) {
        let head = head.trim_end_matches('.');
        for held in &helds {
            for (name, pred) in &named {
                let said = if name.is_empty() {
                    pred.clone()
                } else {
                    format!("{name} {pred}")
                };
                more.push(format!("{head}. If {held}, {said} instead."));
                more.push(format!("{head}. {} instead if {held}.", capitalize(&said)));
                more.push(format!("{head}. If {held}, instead {said}."));
                if more.len() >= MOST {
                    break 'all;
                }
            }
        }
    }
    for text in more {
        if !texts.contains(&text) {
            texts.push(text);
        }
    }
}
