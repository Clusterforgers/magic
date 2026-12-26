//! What is counted, of one of two kinds: "the number of permanents you control that are Spirits and/or enchantments". The
//! renderers word the count of the whole group ("the number of permanents you control"), and the kinds are said after it.

use serde_json::{Value, json};

use super::super::variants;
use crate::ability::Ability;
use crate::compile::read::ability_json::value_of;
use crate::compile::read::subtypes::plural_subtype;

/// The kind in the plural: "Spirits", "Fungi", "enchantments".
fn kind(pred: &Value) -> Option<String> {
    let pred = pred.as_object().filter(|pred| pred.len() == 1)?;
    if let Some(name) = pred.get("Subtype").and_then(Value::as_str) {
        return Some(plural_subtype(name));
    }
    let name = pred.get("Type").and_then(Value::as_str)?;
    Some(format!("{}s", name.to_lowercase())).filter(|name| name != "sorcerys")
}

/// The group, the counted selector without its kinds and the kinds, for a count of what you control of one of two kinds.
fn parts(counted: &[Value]) -> Option<(&'static str, Vec<Value>, String)> {
    let you = json!({"ControlledBy": "You"});
    let creature = json!({"Type": "Creature"});
    let at = counted
        .iter()
        .position(|pred| pred.get("AnyOf").is_some())?;
    let [first, second] = counted[at].get("AnyOf")?.as_array()?.as_slice() else {
        return None;
    };
    let kinds = format!("{} and/or {}", kind(first)?, kind(second)?);
    let mut rest = counted.to_vec();
    rest.remove(at);
    let group = match rest.as_slice() {
        [only] if *only == you => "permanents you control",
        [one, two] if *one == creature && *two == you => "creatures you control",
        _ => return None,
    };
    Some((group, rest, kinds))
}

/// Whether the JSON counts what you control of one of two kinds.
fn counts_kinds(value: &Value) -> bool {
    match value {
        Value::Array(all) => all.iter().any(counts_kinds),
        Value::Object(map) => {
            map.get("Count")
                .and_then(Value::as_array)
                .is_some_and(|counted| parts(counted).is_some())
                || map.values().any(counts_kinds)
        }
        _ => false,
    }
}

/// Takes the kinds out of every count of the group, and says which they are; `None` when two counts differ.
fn take(value: &mut Value, said: &mut Option<(&'static str, String)>) -> Option<()> {
    match value {
        Value::Array(all) => all.iter_mut().try_for_each(|each| take(each, said)),
        Value::Object(map) => {
            if let Some(counted) = map.get_mut("Count")
                && let Some((group, rest, kinds)) =
                    counted.as_array().and_then(|preds| parts(preds))
            {
                let found = (group, kinds);
                if said.as_ref().is_some_and(|before| *before != found) {
                    return None;
                }
                *said = Some(found);
                *counted = Value::Array(rest);
            }
            map.values_mut().try_for_each(|each| take(each, said))
        }
        _ => Some(()),
    }
}

/// Adds the wordings of an ability that counts what you control of one of two kinds; a bonus counted this way after a list
/// of keywords is said apart (", and it gets +X/+X").
pub(super) fn add(ability: &Ability, texts: &mut Vec<String>) {
    let Some(shared) = value_of(ability).filter(|value| counts_kinds(value)) else {
        return;
    };
    let mut value = Value::clone(&shared);
    let mut said = None;
    if take(&mut value, &mut said).is_none() {
        return;
    }
    let Some((group, kinds)) = said else {
        return;
    };
    let Ok(plain) = serde_json::from_value::<Ability>(value) else {
        return;
    };
    let counted = format!("the number of {group}");
    let found = variants(&plain)
        .iter()
        .filter(|text| text.matches(&counted).count() == 1 && text.matches(group).count() == 1)
        .map(|text| text.replacen(&counted, &format!("{counted} that are {kinds}"), 1))
        .collect::<Vec<_>>();
    let gets = [
        " and gets +X/+X, where X is",
        ", and it gets +X/+X, where X is",
    ];
    let apart: Vec<String> = found
        .iter()
        .filter(|text| text.contains(" has ") && text.matches(gets[0]).count() == 1)
        .map(|text| text.replacen(gets[0], gets[1], 1))
        .collect();
    texts.extend(found);
    texts.extend(apart);
}
