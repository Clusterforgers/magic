//! clw: a translator's data said in the shape the writers know, the rule unchanged: one object counted with qualities as
//! the object having them ("If it's an artifact creature"), "not (not A or not B)" in a list of qualities as A and B, a
//! step under a condition and one under its opposite as one choice, and two steps of one amount that one condition picks as
//! the steps under it. An object that is not there has no quality, as it counts to none.

use std::collections::HashSet;

use serde_json::{Value, json};

use crate::ability::Ability;

/// The most shapes of one ability written.
const CLW_SHAPES: usize = 4;

/// The most work one shape takes to write (`written_memo::bounded`); one that takes more is left out.
const MOST_WORK: usize = 5_000;
/// The most conditional steps of an ability written in another shape: each more multiplies the wordings.
const MOST_CONDITIONS: usize = 3;

/// Adds the wordings of an ability in the writers' shapes, when its data changes in them.
pub(super) fn clw_normal_wordings(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    if !super::written_memo::outer() || super::written_memo::in_parts() {
        return;
    }
    let Some(plain) = clw_plain(ability) else {
        return;
    };
    let conditions =
        serde_json::to_string(&plain).map_or(0, |json| json.matches("\"If\":").count());
    if conditions > MOST_CONDITIONS {
        return;
    }
    let mut shapes = vec![plain.clone()];
    shapes.extend(super::cp2_forms::cp2_normals(&plain));
    let mut known: HashSet<String> = texts.iter().cloned().collect();
    for shape in shapes.iter().take(CLW_SHAPES) {
        let said = super::written_memo::bounded(MOST_WORK, || {
            let mut said = super::clw_wordings::clw_written(shape, written);
            super::clw_compose::clw_compose_wordings(shape, written, &mut said);
            said
        });
        let new = |text: &String| known.insert(text.clone());
        texts.extend(said.unwrap_or_default().into_iter().filter(new));
    }
}

/// The ability in plain data; `None` when it is already.
pub(super) fn clw_plain(ability: &Ability) -> Option<Ability> {
    let mut value = serde_json::to_value(ability).ok()?;
    let head = value.as_object()?.keys().next()?.clone();
    let targets = value[&head].get("targets").cloned().unwrap_or(json!([]));
    plain(&mut value, &targets)
        .then(|| serde_json::from_value(value).ok())
        .flatten()
}

/// Puts every part of the value in plain data; whether one changed.
fn plain(value: &mut Value, targets: &Value) -> bool {
    let mut changed = false;
    match value {
        Value::Array(items) => {
            for item in items.iter_mut() {
                changed |= plain(item, targets);
            }
            changed |= spliced(items);
        }
        Value::Object(map) => {
            for (key, child) in map.iter_mut() {
                match child {
                    // Of the groups of an "AnyOf" one is enough: each stays a group.
                    Value::Array(groups) if key == "AnyOf" => {
                        for group in groups {
                            changed |= plain(group, targets);
                        }
                    }
                    _ => changed |= plain(child, targets),
                }
            }
        }
        _ => {}
    }
    if let Some(held) = one_counted(value, targets) {
        *value = held;
        changed = true;
    }
    changed
}

/// "Not (not A or not B)" in a list of qualities held together, as A and B; whether the list held one.
fn spliced(items: &mut Vec<Value>) -> bool {
    let inner = |item: &Value| -> Option<Vec<Value>> {
        let parts = item.get("Not")?.get("AnyOf")?.as_array()?;
        parts.iter().map(|part| part.get("Not").cloned()).collect()
    };
    let Some(at) = items.iter().position(|item| inner(item).is_some()) else {
        return false;
    };
    let Some(parts) = inner(&items[at]) else {
        return false;
    };
    items.splice(at..=at, parts);
    true
}

/// A count of one object with qualities against one or none, as the object having them or not.
fn one_counted(value: &Value, targets: &Value) -> Option<Value> {
    let (of, filter, op, right) = if let Some(compare) = value.get("Compare") {
        let count = compare.get("left")?.get("CountOf")?;
        (
            count.get("of")?,
            count.get("filter")?,
            compare.get("op")?,
            compare.get("right")?,
        )
    } else {
        let count = value.get("CountOf")?;
        (
            count.get("subject")?,
            count.get("selector")?,
            count.get("op")?,
            count.get("right")?,
        )
    };
    let filter_list = filter.as_array()?;
    // Whether an object has a quality ignores its zone, a count does not.
    if filter_list.is_empty() || filter.to_string().contains("\"In\"") || !one_object(of, targets) {
        return None;
    }
    let held = match (op.as_str()?, right.as_i64()?) {
        ("Ge" | "Eq", 1) | ("Gt", 0) => true,
        ("Eq" | "Le", 0) | ("Lt", 1) => false,
        _ => return None,
    };
    let matches = json!({ "Matches": { "subject": of, "selector": filter } });
    Some(if held {
        matches
    } else {
        json!({ "Not": matches })
    })
}

/// Whether the reference is one object at most: the source, or a target of one object.
fn one_object(of: &Value, targets: &Value) -> bool {
    if of == &json!("This") {
        return true;
    }
    of.get("Target")
        .and_then(Value::as_u64)
        .and_then(|index| targets.get(usize::try_from(index).ok()?))
        .is_some_and(|spec| {
            spec.get("bounds")
                .is_none_or(|bounds| bounds.get("max") == Some(&json!(1)))
        })
}
