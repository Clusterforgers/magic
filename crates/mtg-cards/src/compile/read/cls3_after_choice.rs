//! A step after "you may" is part of the choice only when the text says so: "you may A. If you do, B" and "you may A and
//! B" do B with A, and in "you may A. B" the player does B either way. The rules say B inside the `May` or beside it; a
//! wording both of them have is the one of the step beside it.

use std::collections::HashSet;

use serde_json::Value;

use super::tokens::written_key;
use crate::ability::Ability;

/// Drops the wordings that say a step of a choice as one done whatever is chosen.
pub(super) fn keep(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    let sentences = |text: &String| {
        text.split_once("ou may ")
            .is_some_and(|(_, rest)| rest.contains(". "))
    };
    if !texts.iter().any(sentences) {
        return;
    }
    // "It" is the card or what the step before acts on: the writers take one for the other, so the forms do not.
    let form = |text: &String| written_key(text).to_lowercase().replace(" it ", " ~ ");
    for apart in with_steps_beside(ability) {
        let beside: HashSet<String> = written(&apart).iter().map(form).collect();
        texts.retain(|text| !sentences(text) || !beside.contains(&form(text)));
    }
}

/// The ability with the last steps of its choice beside it, for each number of them that use nothing of the steps before.
fn with_steps_beside(ability: &Ability) -> Vec<Ability> {
    let Ok(value) = serde_json::to_value(ability) else {
        return Vec::new();
    };
    let steps = |value: &Value| {
        let body = value.as_object()?.values().next()?;
        body.get("effects")?.as_array().cloned()
    };
    let Some(steps) = steps(&value) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for (at, step) in steps.iter().enumerate() {
        let Some(chosen) = step
            .pointer("/May/effects")
            .and_then(Value::as_array)
            .filter(|_| step.pointer("/May/as").is_none())
        else {
            continue;
        };
        for cut in 1..chosen.len() {
            let (first, rest) = chosen.split_at(cut);
            if leans(first, rest) {
                continue;
            }
            let mut choice = step.clone();
            choice["May"]["effects"] = first.into();
            let mut apart = steps.clone();
            apart.splice(at..=at, std::iter::once(choice).chain(rest.iter().cloned()));
            let mut whole = value.clone();
            if let Some(body) = whole
                .as_object_mut()
                .and_then(|kinds| kinds.values_mut().next())
            {
                body["effects"] = apart.into();
            }
            found.extend(serde_json::from_value(whole));
        }
    }
    found
}

/// Whether the steps of `rest` ask how those of `first` went: by a name one of them gives, by "if you do", or by a target
/// both act on ("you may untap target creature. That creature gains haste" goes on about the creature untapped).
fn leans(first: &[Value], rest: &[Value]) -> bool {
    fn names<'v>(value: &'v Value, found: &mut Vec<&'v str>) {
        match value {
            Value::Object(fields) => {
                for (key, inner) in fields {
                    match inner {
                        Value::String(name) if key == "as" || key.ends_with("_as") => {
                            found.push(name);
                        }
                        _ => names(inner, found),
                    }
                }
            }
            Value::Array(items) => items.iter().for_each(|item| names(item, found)),
            _ => {}
        }
    }
    fn uses(value: &Value, named: &[&str]) -> bool {
        match value {
            Value::Object(fields) => fields
                .iter()
                .any(|(key, inner)| key == "Reflexive" || uses(inner, named)),
            Value::Array(items) => items.iter().any(|item| uses(item, named)),
            Value::String(name) => name == "Performed" || named.contains(&name.as_str()),
            _ => false,
        }
    }
    fn targets(value: &Value, found: &mut Vec<u64>) {
        match value {
            Value::Object(fields) => {
                found.extend(fields.get("Target").and_then(Value::as_u64));
                fields.values().for_each(|inner| targets(inner, found));
            }
            Value::Array(items) => items.iter().for_each(|item| targets(item, found)),
            _ => {}
        }
    }
    let [mut before, mut after] = [Vec::new(), Vec::new()];
    for step in first {
        targets(step, &mut before);
    }
    for step in rest {
        targets(step, &mut after);
    }
    if after.iter().any(|target| before.contains(target)) {
        return true;
    }
    let mut named = Vec::new();
    for step in first {
        names(step, &mut named);
    }
    rest.iter().any(|step| uses(step, &named))
}
