//! cp8: a step on the object an earlier step bound, said as the print says it. The object a move put somewhere is "it"
//! or "that creature" as the object the move named is ("Return target creature card from your graveyard to the
//! battlefield. It gains haste until end of turn."), and the tokens a step created are "those tokens", "they" or "it"
//! ("Create three 1/1 red Warrior creature tokens. They gain menace and haste until end of turn."). The writers word
//! the ability with the moved object in the bound name's place and the tokens under the name the reader gives them.

use crate::compile::read::ability_json::{ability_of, value_of};
use crate::compile::read::distinct::Distinct as _;
use crate::seek::Seek as _;
use serde_json::Value;

use super::token_binds::TOKENS;
use crate::ability::Ability;

/// What bound a name.
enum Binder {
    /// A move of the object, which the steps after it name as the object the move named.
    Move(Value),
    /// A creation of tokens.
    Token,
}

/// The wordings of an ability with a step on an object a move or a creation bound, which no writer words.
pub(super) fn cp8_bound_wordings(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    if !texts.is_empty() {
        return;
    }
    let Some(value) = value_of(ability) else {
        return;
    };
    let mut binders = Vec::new();
    collect(&value, &mut binders);
    let tokens = binders
        .iter()
        .filter(|(_, binder)| matches!(binder, Binder::Token))
        .count();
    let mut changed = value;
    let mut any = false;
    for (name, binder) in &binders {
        if !names(&changed, name) {
            continue;
        }
        match binder {
            Binder::Move(what) if one_object(what) => {
                changed = replaced(&changed, name, what, "Move").into();
                any = true;
            }
            // Tokens of one creation alone are "those tokens"; of two, the name would join them.
            Binder::Token if tokens == 1 && name != TOKENS => {
                let as_tokens = serde_json::json!({ "Bound": TOKENS });
                changed = replaced(&changed, name, &as_tokens, "CreateToken").into();
                any = true;
            }
            _ => {}
        }
    }
    if !any {
        return;
    }
    let Ok(rewritten) = ability_of(&changed) else {
        return;
    };
    for text in written(&rewritten) {
        texts.add_new([they(&text), Some(text)].into_iter().flatten());
    }
}

/// The names that moves and creations of tokens in the value bind, with what bound each.
fn collect(value: &Value, found: &mut Vec<(String, Binder)>) {
    match value {
        Value::Object(map) => {
            for (key, child) in map {
                let name = child.get("as").and_then(Value::as_str);
                match (key.as_str(), name) {
                    ("Move", Some(name)) => {
                        if let Some(what) = child.get("what") {
                            found.push((name.to_owned(), Binder::Move(what.clone())));
                        }
                    }
                    ("CreateToken", Some(name)) => found.push((name.to_owned(), Binder::Token)),
                    _ => {}
                }
                collect(child, found);
            }
        }
        Value::Array(items) => {
            for item in items {
                collect(item, found);
            }
        }
        _ => {}
    }
}

/// Whether a later step names the bound object.
fn names(value: &Value, name: &str) -> bool {
    match value {
        Value::Object(map) => {
            (map.len() == 1 && map.get("Bound").and_then(Value::as_str) == Some(name))
                || map.values().any(|child| names(child, name))
        }
        Value::Array(items) => items.iter().any(|item| names(item, name)),
        _ => false,
    }
}

/// Whether the reference is one object the writers name as "it": the source, the trigger's object, a target.
fn one_object(what: &Value) -> bool {
    match what {
        Value::String(word) => matches!(
            word.as_str(),
            "This" | "Triggering" | "TriggeringFirst" | "Attached"
        ),
        Value::Object(map) => map.len() == 1 && map.contains_key("Target"),
        _ => false,
    }
}

/// The value with the bound name given way to `by`, and the binder of `kind` that bound it binding nothing for a move
/// or the tokens' name for a creation.
fn replaced(value: &Value, name: &str, by: &Value, kind: &str) -> Value {
    match value {
        Value::Object(map) => {
            if map.len() == 1 && map.get("Bound").and_then(Value::as_str) == Some(name) {
                return by.clone();
            }
            let mut changed = serde_json::Map::new();
            for (key, child) in map {
                let mut child = replaced(child, name, by, kind);
                if key == kind
                    && let Some(step) = child.as_object_mut()
                    && step.get("as").and_then(Value::as_str) == Some(name)
                {
                    if kind == "Move" {
                        step.remove("as");
                    } else {
                        step.insert("as".to_owned(), Value::String(TOKENS.to_owned()));
                    }
                }
                changed.insert(key.clone(), child);
            }
            Value::Object(changed)
        }
        Value::Array(items) => items
            .iter()
            .map(|item| replaced(item, name, by, kind))
            .collect(),
        other => other.clone(),
    }
}

/// The text with the tokens a sentence before created said as "they" or "it" at the start of the next sentence.
fn they(text: &str) -> Option<String> {
    let changed = text
        .swap_all(". Those tokens ", ". They ")
        .swap_all(".\" Those tokens ", ".\" They ")
        .swap_all(". That token ", ". It ")
        .swap_all(".\" That token ", ".\" It ");
    (changed != text).then_some(changed)
}
