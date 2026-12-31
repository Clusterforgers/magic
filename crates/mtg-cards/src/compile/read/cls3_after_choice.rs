//! A step after "you may" is part of the choice only when the text says so: "you may A. If you do, B" and "you may A and
//! B" do B with A, and in "you may A. B" the player does B either way, also when B is about the target of A, unless A moves it to another zone. In the same
//! way "you may pay {R}. If you do, A and B" does B for the payment and "If you do, A. B" does it anyway, unless B goes on
//! about what A made, found or acted on. The rules say B inside the choice or beside it; a wording both of them have is
//! the one of the step beside it.

use std::collections::HashSet;

use serde_json::Value;

use super::tokens::written_key;
use crate::ability::Ability;

/// How the sentence begins that says what a yes does.
const LEADS: [&str; 2] = ["f you do, ", "f you pay, "];

/// Drops the wordings that say a step of a choice as one done whatever is chosen.
pub(super) fn keep(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    // "If you do, A and you B" is one sentence of the choice, "If you do, A. B" ends it.
    let chosen = |text: &String| {
        let (_, rest) = text.split_once("ou may ")?;
        let after = (LEADS.iter())
            .find_map(|lead| rest.split_once(lead))
            .map(|(_, done)| done);
        // The checker takes ", then you" after "if you do" for a sentence of its own.
        let ended = after.map_or_else(
            || rest.contains(". "),
            |done| done.contains(". ") || done.contains(", then "),
        );
        Some((after.is_some(), ended))
    };
    let sentences = |text: &String| chosen(text).is_some_and(|(_, ended)| ended);
    let joined = |text: &String| chosen(text) == Some((true, false));
    if !texts.iter().any(|text| sentences(text) || joined(text)) {
        return;
    }
    // "It" is the card or what the step before acts on: the writers take one for the other, so the forms do not.
    let form = |text: &String| written_key(text).to_lowercase().replace(" it ", " ~ ");
    for apart in with_steps_beside(ability) {
        let beside: HashSet<String> = written(&apart).iter().map(form).collect();
        texts.retain(|text| !sentences(text) || !beside.contains(&form(text)));
    }
    if texts.iter().any(joined) {
        for inside in with_steps_inside(ability) {
            let within: HashSet<String> = written(&inside).iter().map(form).collect();
            texts.retain(|text| !joined(text) || !within.contains(&form(text)));
        }
    }
}

/// The ability with the steps after a payment or an "if you do" done with it, for each number of them.
fn with_steps_inside(ability: &Ability) -> Vec<Ability> {
    let Ok(value) = serde_json::to_value(ability) else {
        return Vec::new();
    };
    let Some((kind, steps)) = value.as_object().and_then(|kinds| {
        let (kind, body) = kinds.iter().next()?;
        Some((kind, body.get("effects")?.as_array()?))
    }) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for (at, step) in steps.iter().enumerate() {
        let Some(at_choice) = choice_of(step).filter(|kept| *kept != MAY) else {
            continue;
        };
        for more in 1..steps.len() - at {
            let mut choice = step.clone();
            let Some(done) = choice.pointer_mut(at_choice).and_then(Value::as_array_mut) else {
                continue;
            };
            done.extend(steps[at + 1..=at + more].iter().cloned());
            let mut joined = steps.clone();
            joined.splice(at..=at + more, std::iter::once(choice));
            let mut whole = value.clone();
            whole[kind]["effects"] = joined.into();
            found.extend(serde_json::from_value::<Ability>(whole));
        }
    }
    found
}

/// Where a "may" keeps what is done on a yes.
const MAY: &str = "/May/effects";

/// Where `step` keeps what is done on a yes: a "may", a payment, or the "if you do" after either; `None` for another step
/// and for one that says what is done on a no.
fn choice_of(step: &Value) -> Option<&'static str> {
    let without = |other: &str| step.pointer(other).is_none();
    if step.get("May").is_some() {
        without("/May/as").then_some(MAY)
    } else if step.get("Pay").is_some() {
        without("/Pay/unpaid").then_some("/Pay/paid")
    } else {
        let done = step.pointer("/If/condition").and_then(Value::as_str) == Some("Performed");
        (done && without("/If/otherwise")).then_some("/If/then")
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
        let Some(at_choice) = choice_of(step) else {
            continue;
        };
        let Some(chosen) = step.pointer(at_choice).and_then(Value::as_array) else {
            continue;
        };
        for cut in 1..chosen.len() {
            let (first, rest) = chosen.split_at(cut);
            // After a "may" only a target it moves binds the steps that follow: in its new zone it is a new object (CR
            // 400.7), which is there on a yes alone.
            let bound: Vec<Value> = (first.iter())
                .filter(|step| at_choice != MAY || step.get("Move").is_some())
                .cloned()
                .collect();
            if leans(first, rest) || share_a_group(&bound, rest) {
                continue;
            }
            let mut choice = step.clone();
            if let Some(kept) = choice.pointer_mut(at_choice) {
                *kept = first.into();
            }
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

/// Whether the steps of `rest` ask how those of `first` went: by a name one of them gives or by "if you do".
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
    let mut named = Vec::new();
    for step in first {
        names(step, &mut named);
    }
    rest.iter().any(|step| uses(step, &named))
}

/// Whether the steps `first` and the steps `rest` are about one target or one group: "If you do, double target creature's
/// power. That creature must be blocked" and "If you do, tap all creatures your opponents control, then put a stun counter
/// on each of those creatures" go on about what was paid for.
fn share_a_group(first: &[Value], rest: &[Value]) -> bool {
    fn groups<'v>(value: &'v Value, found: &mut Vec<(&'v str, &'v Value)>) {
        match value {
            Value::Object(fields) => {
                for (name, inner) in fields {
                    if matches!(name.as_str(), "Target" | "Each") {
                        found.push((name, inner));
                    }
                    groups(inner, found);
                }
            }
            Value::Array(items) => items.iter().for_each(|item| groups(item, found)),
            _ => {}
        }
    }
    let [mut before, mut after] = [Vec::new(), Vec::new()];
    for step in first {
        groups(step, &mut before);
    }
    for step in rest {
        groups(step, &mut after);
    }
    after.iter().any(|group| before.contains(group))
}
