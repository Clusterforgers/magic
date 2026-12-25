//! Naming what has no writer: which part of an ability the renderers cannot write.

use serde_json::{Value, json};

use crate::ability::Ability;
use crate::compile::written_within;
use crate::proposal::pairing::MOST_WORK;

#[cfg(test)]
mod tests;

/// An event that the renderers write, to test the parts of an ability that come after it.
fn known_when() -> Value {
    json!({ "ZoneChange": { "what": ["This"], "to": "Battlefield" } })
}

/// The variant name of an externally tagged value.
fn variant(value: &Value) -> String {
    match value {
        Value::String(name) => name.clone(),
        Value::Object(map) => map.keys().next().cloned().unwrap_or_default(),
        _ => "?".to_owned(),
    }
}

/// The ability's variant name.
pub(super) fn name(ability: &Ability) -> String {
    serde_json::to_value(ability).map_or_else(|_| "ability".to_owned(), |value| variant(&value))
}

/// Whether the renderers write the ability described by a JSON value.
fn writes(value: &Value) -> bool {
    serde_json::from_value::<Ability>(value.clone())
        .is_ok_and(|ability| !written_within(&ability, MOST_WORK).0.is_empty())
}

/// The ability and the part of it that has no writer, found by writing each part with a known-good frame. A
/// part is named by its variant; when every part writes alone the combination is what has no writer.
pub(super) fn construct(ability: &Ability) -> String {
    let Ok(value) = serde_json::to_value(ability) else {
        return name(ability);
    };
    let head = variant(&value);
    let Some(body) = value.get(&head).and_then(Value::as_object) else {
        return head;
    };
    let parts = match head.as_str() {
        "Spell" | "Triggered" | "Activated" | "Loyalty" => action_parts(&head, body),
        "Static" => static_parts(body),
        "Rule" => frame_parts(&head, body, &RULE),
        "Replacement" => frame_parts(&head, body, &REPLACEMENT),
        "CostModifier" => frame_parts(&head, body, &COST_MODIFIER),
        _ => Vec::new(),
    };
    if parts.is_empty() {
        format!("{head} (the combination or its shape)")
    } else {
        format!("{head} ({})", parts.join("; "))
    }
}

/// The parts of a spell, a triggered or an activated ability that have no writer.
fn action_parts(head: &str, body: &serde_json::Map<String, Value>) -> Vec<String> {
    let draw = json!([{ "Draw": {} }]);
    let get = |key: &str| body.get(key).cloned();
    let mut parts = Vec::new();
    let frame = |when: Option<Value>, effects: Value| {
        let mut frame = serde_json::Map::new();
        if head == "Triggered" {
            frame.insert("when".to_owned(), when.unwrap_or_else(known_when));
        } else if head == "Activated" {
            frame.insert("cost".to_owned(), json!(["Tap"]));
        } else if head == "Loyalty" {
            frame.insert("cost".to_owned(), json!("Zero"));
        }
        frame.insert("effects".to_owned(), effects);
        json!({ head: frame })
    };
    if head == "Triggered" {
        let name = get("when").map_or_default(|when| variant(&when));
        let probe = frame(get("when"), draw.clone());
        if writes(&probe) {
            // The trigger writes: each of its condition, limit and zone is probed with it.
            for key in ["if", "limit", "from"] {
                let Some(part) = get(key) else { continue };
                let mut probe = probe.clone();
                probe[head][key] = part;
                if !writes(&probe) {
                    let named = narrowed(&probe, &format!("/{head}/{key}"));
                    let key = if key == "if" { "condition" } else { key };
                    parts.push(format!("trigger {name} with {key} {named}"));
                }
            }
        } else {
            parts.push(format!("trigger {name}"));
        }
    }
    if head == "Activated" {
        let mut probe = frame(None, draw);
        for key in ["cost", "timing", "condition", "limit", "from", "by"] {
            if let Some(part) = get(key) {
                probe[head][key] = part;
            }
        }
        if !writes(&probe) {
            parts.push("cost, timing, condition or limit".to_owned());
        }
    }
    let effects = get("effects")
        .and_then(|list| list.as_array().cloned())
        .unwrap_or_default();
    for effect in &effects {
        let mut probe = frame(None, json!([effect]));
        if let Some(targets) = get("targets") {
            probe[head]["targets"] = targets;
        }
        if !writes(&probe) {
            parts
                .push(modal_parts(effect).unwrap_or_else(|| format!("effect {}", variant(effect))));
        }
    }
    let in_frame = |list: &[Value]| {
        let mut probe = frame(None, json!(list));
        if let Some(targets) = get("targets") {
            probe[head]["targets"] = targets;
        }
        writes(&probe)
    };
    // Each effect writes alone: the first that stops writing after the ones before it names the pair.
    if parts.is_empty()
        && effects.len() > 1
        && let Some(end) = (2..=effects.len()).find(|&end| !in_frame(&effects[..end]))
    {
        let pair = (variant(&effects[end - 2]), variant(&effects[end - 1]));
        parts.push(format!("effects {} then {}", pair.0, pair.1));
    }
    // The effects write together in a known frame: what does not is the trigger or the cost with them.
    if parts.is_empty() && !effects.is_empty() {
        match head {
            "Triggered" => {
                let when = get("when").map_or_default(|when| variant(&when));
                parts.push(format!("trigger {when} with its effects"));
            }
            "Activated" | "Loyalty" => parts.push("cost with its effects".to_owned()),
            _ => {}
        }
    }
    parts
}

/// A choice of modes that has no writer, named by what of it has none: a mode's own unwritten part (each mode is
/// probed as a spell with its targets and effects), else its header fields probed with two written modes, else the
/// modes together. None when the effect is no choice of modes.
fn modal_parts(effect: &Value) -> Option<String> {
    let body = effect.get("Modal")?.as_object()?;
    let modes = body.get("modes")?.as_array()?;
    for mode in modes {
        let mut spell = serde_json::Map::new();
        let effects = mode.get("effects").cloned().unwrap_or_else(|| json!([]));
        spell.insert("effects".to_owned(), effects);
        if let Some(targets) = mode.get("targets") {
            spell.insert("targets".to_owned(), targets.clone());
        }
        if !writes(&json!({ "Spell": spell })) {
            let inner = action_parts("Spell", &spell);
            let named = if inner.is_empty() {
                "(the combination or its shape)".to_owned()
            } else {
                inner.join("; ")
            };
            return Some(format!("effect Modal mode {named}"));
        }
    }
    let mut header = body.clone();
    let two =
        json!([{ "effects": [{ "Draw": {} }] }, { "effects": [{ "GainLife": { "amount": 1 } }] }]);
    header.insert("modes".to_owned(), two);
    for parallel in ["mode_costs", "pawprints"] {
        if let Some(list) = header.get_mut(parallel).and_then(Value::as_array_mut) {
            list.truncate(2);
        }
    }
    let probe = json!({ "Spell": { "effects": [{ "Modal": header }] } });
    if writes(&probe) {
        Some("effect Modal (its modes together)".to_owned())
    } else {
        let named = narrowed(&probe, "/Spell/effects/0");
        Some(format!("effect Modal header {named}"))
    }
}

/// The modifications of a static ability that have no writer.
fn static_parts(body: &serde_json::Map<String, Value>) -> Vec<String> {
    let mods = body.get("mods").and_then(Value::as_array);
    mods.into_iter()
        .flatten()
        .filter(|modification| {
            let mut probe =
                json!({ "Static": { "affected": body.get("affected"), "mods": [modification] } });
            if let Some(held) = body.get("condition") {
                probe["Static"]["condition"] = held.clone();
            }
            !writes(&probe)
        })
        .map(|modification| format!("modification {}", variant(modification)))
        .collect()
}

/// Bodies of an ability kind the renderers write, and the groups of its fields probed in them.
struct Frame {
    /// Bodies that write; a group is written into each in turn until one writes.
    bases: &'static [&'static str],
    /// The groups of fields: each is probed in a base on its own, with its fields together.
    groups: &'static [&'static [&'static str]],
}

/// A rule of the game: the rule with its zone, then its condition.
const RULE: Frame = Frame {
    bases: &[
        r#"{ "rule": { "NoMaxHandSize": "You" } }"#,
        r#"{ "rule": { "MustAttack": "This" } }"#,
    ],
    groups: &[&["rule", "from"], &["condition"]],
};

/// A replacement: the event with what replaces it, then its condition.
const REPLACEMENT: Frame = Frame {
    bases: &[r#"{ "when": { "Enters": { "what": ["This"] } }, "by": "Tapped" }"#],
    groups: &[&["when", "by", "from"], &["condition"]],
};

/// A cost change: the objects and abilities it applies to, the change, how many times, its condition.
const COST_MODIFIER: Frame = Frame {
    bases: &[r#"{ "applies_to": ["This"], "change": "Reduce", "mana": "{1}" }"#],
    groups: &[
        &["applies_to", "activating", "targeting"],
        &["change", "mana", "least", "life"],
        &["per"],
        &["condition"],
    ],
};

/// The groups of fields of an ability that have no writer, each written into a known-good body of its kind.
fn frame_parts(head: &str, body: &serde_json::Map<String, Value>, frame: &Frame) -> Vec<String> {
    let bases: Vec<Value> = frame
        .bases
        .iter()
        .filter_map(|text| serde_json::from_str(text).ok())
        .collect();
    let mut parts = Vec::new();
    for group in frame.groups {
        let present: Vec<(&str, &Value)> = group
            .iter()
            .filter_map(|key| body.get(*key).map(|value| (*key, value)))
            .collect();
        if present.is_empty() {
            continue;
        }
        let written = bases.iter().any(|base| {
            let mut probe = base.clone();
            for (key, value) in &present {
                probe[*key] = (*value).clone();
            }
            writes(&json!({ head: probe }))
        });
        if written {
            continue;
        }
        let named: Vec<String> = match (present.as_slice(), bases.first()) {
            ([(key, value)], Some(base)) => {
                let mut probe = base.clone();
                probe[*key] = (*value).clone();
                let probe = json!({ head: probe });
                vec![format!(
                    "{key} {}",
                    narrowed(&probe, &format!("/{head}/{key}"))
                )]
            }
            _ => present
                .iter()
                .map(|(key, value)| format!("{key} {}", leaf(value)))
                .collect(),
        };
        parts.push(named.join(", "));
    }
    parts
}

/// The variant of the value at `pointer` in `probe`, with the fields of its body that stop the probe from writing:
/// those whose removal lets it write.
fn narrowed(probe: &Value, pointer: &str) -> String {
    let Some(value) = probe.pointer(pointer) else {
        return "?".to_owned();
    };
    let name = variant(value);
    let Some(fields) = value.get(&name).and_then(Value::as_object) else {
        return leaf(value);
    };
    let blamed: Vec<&str> = fields
        .keys()
        .filter(|field| {
            let mut without = probe.clone();
            without
                .pointer_mut(&format!("{pointer}/{name}"))
                .and_then(Value::as_object_mut)
                .map(|body| body.remove(*field));
            writes(&without)
        })
        .map(String::as_str)
        .collect();
    if blamed.is_empty() {
        // No field alone: the shape names it, with the variant of each field that holds one.
        let shape: Vec<String> = fields
            .iter()
            .map(|(field, inner)| match inner {
                Value::Object(map) if map.len() == 1 => format!("{field}:{}", variant(inner)),
                _ => field.clone(),
            })
            .collect();
        format!("{name} {}", shape.join("+"))
    } else {
        format!("{name} {}", blamed.join("+"))
    }
}

/// The variant names of a value: its own, or those of the entries of a list.
fn leaf(value: &Value) -> String {
    match value {
        Value::Array(list) => list.iter().map(variant).collect::<Vec<_>>().join("+"),
        _ => variant(value),
    }
}
