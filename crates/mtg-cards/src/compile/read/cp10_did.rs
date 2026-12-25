//! cp10: a step done only if the step before it did something, as the print says it. After a discard, sacrifice or
//! exile of the controller's, the print says "If you do," ("Discard a card. If you do, draw a card."); a step that only
//! moves what an exile moved says the same or no condition, as it does nothing when nothing moved ("Exile this
//! creature. Return it to the battlefield under its owner's control at the beginning of the next end step."). The
//! writers word the steps without the condition, and "If you do," goes before the sentence of the steps.

use crate::compile::read::ability_json::value_of;
use crate::compile::read::distinct::Distinct as _;
use crate::seek::Seek as _;
use serde_json::{Map, Value, json};

use crate::ability::Ability;

/// The most wordings of one form kept.
const CP10_DID_TEXTS: usize = 128;

/// The steps of the controller's whose step after them says "If you do,".
const DONE: [&str; 3] = ["Discard", "Sacrifice", "Exile"];

/// The steps that move what they name, and so do nothing when an earlier step moved nothing.
const MOVES: [&str; 2] = ["Exile", "Move"];

/// Adds the wordings of an ability with a step done only if the step before it did something.
pub(super) fn cp10_did_wordings(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    // Only an ability asked from outside the writers, as the conditions in context are worded there.
    if !texts.is_empty() || !super::written_memo::outer() {
        return;
    }
    let Some(value) = value_of(ability) else {
        return;
    };
    let mut lists = Vec::new();
    effect_lists(&value, "", &mut lists);
    let mut found = Vec::new();
    for (pointer, list) in lists {
        for at in 1..list.len() {
            let Some((name, then)) = did(&list[at]) else {
                continue;
            };
            let Some((kind, body)) = single(&list[at - 1]) else {
                continue;
            };
            if body.get("as").and_then(Value::as_str) != Some(name.as_str()) {
                continue;
            }
            // The name is in the condition and the steps alone.
            let inside: usize = then.iter().map(|step| uses(step, &name)).sum();
            if uses(&value, &name) != 1 + inside {
                continue;
            }
            let said = if inside == 0 {
                if_you_do(&value, &pointer, at, &list, then, written)
            } else if MOVES.contains(&kind) && then.iter().all(|step| moves(step, &name)) {
                implied(&value, &pointer, at, &list, then, written)
            } else {
                Vec::new()
            };
            found.add_new(said);
        }
    }
    texts.extend(found);
}

/// The JSON pointer and the steps of every list of steps in the value.
fn effect_lists(value: &Value, pointer: &str, out: &mut Vec<(String, Vec<Value>)>) {
    match value {
        Value::Object(map) => {
            for (key, child) in map {
                let below = format!("{pointer}/{}", key.replace('~', "~0").replace('/', "~1"));
                if key == "effects"
                    && let Some(list) = child.as_array()
                {
                    out.push((below.clone(), list.clone()));
                }
                effect_lists(child, &below, out);
            }
        }
        Value::Array(list) => {
            for (at, child) in list.iter().enumerate() {
                effect_lists(child, &format!("{pointer}/{at}"), out);
            }
        }
        _ => {}
    }
}

/// The step's kind and body, when it is an object of one key.
fn single(step: &Value) -> Option<(&str, &Map<String, Value>)> {
    let map = step.as_object()?;
    (map.len() == 1).then_some(())?;
    let (kind, body) = map.iter().next()?;
    Some((kind.as_str(), body.as_object()?))
}

/// The name and the steps of a step done only if what the name holds is one or more objects.
fn did(step: &Value) -> Option<(String, &Vec<Value>)> {
    let (kind, body) = single(step)?;
    (kind == "If").then_some(())?;
    let otherwise = body.get("otherwise").and_then(Value::as_array);
    otherwise.is_none_or(Vec::is_empty).then_some(())?;
    let count = body.get("condition")?.get("CountOf")?;
    let name = count.get("subject")?.get("Bound")?.as_str()?;
    let plain = count.get("selector") == Some(&json!([]))
        && count.get("op") == Some(&json!("Ge"))
        && count.get("right") == Some(&json!(1));
    plain.then(|| Some((name.to_owned(), body.get("then")?.as_array()?)))?
}

/// How many times the value names what the name holds.
fn uses(value: &Value, name: &str) -> usize {
    match value {
        Value::Object(map) => {
            let own = usize::from(
                map.len() == 1 && map.get("Bound").and_then(Value::as_str) == Some(name),
            );
            own + map.values().map(|child| uses(child, name)).sum::<usize>()
        }
        Value::Array(list) => list.iter().map(|child| uses(child, name)).sum(),
        _ => 0,
    }
}

/// Whether the step moves what the name holds and nothing else, now or at a later time.
fn moves(step: &Value, name: &str) -> bool {
    let Some((kind, body)) = single(step) else {
        return false;
    };
    if kind == "DelayedTrigger" {
        return body
            .get("effects")
            .and_then(Value::as_array)
            .is_some_and(|steps| !steps.is_empty() && steps.iter().all(|step| moves(step, name)));
    }
    MOVES.contains(&kind) && body.get("what") == Some(&json!({ "Bound": name }))
}

/// The ability with the conditional step `at` of the list replaced by its steps, the step before it changed by `before`.
fn unfolded(
    value: &Value,
    pointer: &str,
    at: usize,
    list: &[Value],
    then: &[Value],
    before: impl Fn(&mut Value),
) -> Option<Ability> {
    let mut steps = list.to_vec();
    before(steps.get_mut(at - 1)?);
    steps.splice(at..=at, then.iter().cloned());
    let mut twin = value.clone();
    *twin.pointer_mut(pointer)? = Value::Array(steps);
    serde_json::from_value(twin).ok()
}

/// Whether the step is a discard, sacrifice or exile of the controller's, whose step after it says "If you do,".
fn done_by_you(step: &Value) -> bool {
    single(step).is_some_and(|(kind, body)| {
        DONE.contains(&kind) && body.get("who").is_none_or(|who| *who == "You")
    })
}

/// The step without the name it gives what it did.
fn forget(step: &mut Value) {
    if let Some(body) = step
        .as_object_mut()
        .and_then(|map| map.values_mut().next())
        .and_then(Value::as_object_mut)
    {
        body.remove("as");
    }
}

/// The sentence after "If you do,": the text with its first letter in lower case.
fn after_if_you_do(head: &str, rest: &str) -> Option<String> {
    let mut chars = rest.chars();
    let first = chars.next()?;
    Some(format!(
        "{head}. If you do, {}{}",
        first.to_lowercase(),
        chars.as_str()
    ))
}

/// The wordings with the steps after the controller's discard, sacrifice or exile said after "If you do,".
fn if_you_do(
    value: &Value,
    pointer: &str,
    at: usize,
    list: &[Value],
    then: &[Value],
    written: fn(&Ability) -> Vec<String>,
) -> Vec<String> {
    if !done_by_you(&list[at - 1]) {
        return Vec::new();
    }
    // The steps' own words, to find where their sentence starts.
    let Ok(alone) = serde_json::from_value::<Ability>(json!({ "Spell": { "effects": then } }))
    else {
        return Vec::new();
    };
    let steps: Vec<String> = written(&alone)
        .into_iter()
        .map(|text| text.strip_suffix('.').unwrap_or(&text).to_owned())
        .collect();
    let Some(twin) = unfolded(value, pointer, at, list, then, forget) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for text in written(&twin).into_iter().take(CP10_DID_TEXTS) {
        for said in &steps {
            let Some(found) = text.place_of(&format!(". {said}")) else {
                continue;
            };
            out.extend(after_if_you_do(&text[..found], &text[found + 2..]));
        }
    }
    out
}

/// The wordings of the steps that move what an exile or move moved: without the condition, and after "If you do," when
/// the controller's exile is the step before.
fn implied(
    value: &Value,
    pointer: &str,
    at: usize,
    list: &[Value],
    then: &[Value],
    written: fn(&Ability) -> Vec<String>,
) -> Vec<String> {
    let Some(twin) = unfolded(value, pointer, at, list, then, |_| {}) else {
        return Vec::new();
    };
    let plain: Vec<String> = written(&twin).into_iter().take(CP10_DID_TEXTS).collect();
    let mut out = plain.clone();
    if !done_by_you(&list[at - 1]) {
        return out;
    }
    // The steps up to the exile alone, to find where the steps after it start.
    let mut before = list[..at].to_vec();
    if let Some(last) = before.last_mut() {
        forget(last);
    }
    let mut head = value.clone();
    let Some(slot) = head.pointer_mut(pointer) else {
        return out;
    };
    *slot = Value::Array(before);
    let Ok(head) = serde_json::from_value::<Ability>(head) else {
        return out;
    };
    let heads: Vec<String> = written(&head)
        .into_iter()
        .map(|text| text.strip_suffix('.').unwrap_or(&text).to_owned())
        .collect();
    for text in &plain {
        for said in &heads {
            if let Some(rest) = text
                .strip_prefix(said.as_str())
                .and_then(|rest| rest.strip_prefix(". "))
            {
                out.extend(after_if_you_do(said, rest));
            }
        }
    }
    out
}
