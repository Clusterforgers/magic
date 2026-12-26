//! ef1: a shield for the turn (CR 615) that a spell or an ability sets up, said as the card says it (checker only):
//! damage made greater ("If a source you control would deal damage to an opponent this turn, it deals double that damage
//! to that player instead.", the replacement's own sentence with "this turn"), damage dealt to another object instead
//! ("All damage that would be dealt to you this turn by target attacking creature is dealt to this creature instead.",
//! "The next 3 damage that would be dealt to target creature you control this turn is dealt to another target creature
//! instead.", CR 614.9), the next damage prevented ("Prevent the next 1 combat damage that would be dealt to you this
//! turn."), prevented damage that gains life ("You gain life equal to the damage prevented this way.") and a creature
//! that would enter without being cast exiled instead ("Until end of turn, if a nontoken creature would enter and it
//! wasn't cast, exile it instead.").

use crate::compile::read::distinct::Distinct as _;
use crate::seek::Seek as _;
use serde_json::{Value, json};

use super::super::super::selectors::{Form, phrase_text};
use super::w4d_parts::{capitalized, heads, joined, parts, with_effects, wordings};
use crate::ability::Ability;
use crate::refs::{Selector, TargetSpec, Targetable};

/// The most wordings of the steps around the shield taken.
const TAKE: usize = 8;

/// Adds the wordings of an ability with a shield for the turn among its steps.
pub(super) fn add(ability: &Ability, texts: &mut Vec<String>) {
    let Some((value, effects)) = parts(ability) else {
        return;
    };
    // One shield: two of them said as one sentence ("to an opponent or a permanent an opponent controls") are left
    // to the other writers.
    let shields: Vec<usize> = (0..effects.len())
        .filter(|at| effects[*at].get("Shield").is_some())
        .collect();
    let [at] = shields.as_slice() else {
        return;
    };
    let at = *at;
    let shield = &effects[at];
    let Some(fields) = shield.get("Shield") else {
        return;
    };
    if fields.get("duration") != Some(&json!("UntilEndOfTurn")) {
        return;
    }
    let targets: Vec<TargetSpec> = target_specs(&value);
    let mut sentences = Vec::new();
    sentences.extend(modified(fields));
    sentences.extend(redirected(fields, &targets));
    sentences.extend(next_prevented(fields));
    sentences.extend(prevented_all(fields, &targets));
    sentences.extend(redirected_next(fields, &targets));
    sentences.extend(gained(fields, &targets));
    sentences.extend(exiled_instead(fields));
    if sentences.is_empty() {
        return;
    }
    let mut found = closing(&value, &effects[..at], &sentences, &effects[at + 1..]);
    found = texts.absent(found);
    found.sort();
    found.dedup();
    texts.extend(found);
}

/// The targets of the ability.
fn target_specs(value: &Value) -> Vec<TargetSpec> {
    let mut value = value.clone();
    super::twin_json::inner_mut(&mut value)
        .and_then(|inner| inner.get("targets").cloned())
        .and_then(|targets| serde_json::from_value(targets).ok())
        .unwrap_or_default()
}

/// The whole wordings: the head or the steps before the shield, the shield's sentence and the steps after it, each a
/// sentence of its own; steps after it that name a target are left to the other writers.
fn closing(value: &Value, before: &[Value], sentences: &[String], after: &[Value]) -> Vec<String> {
    let tails: Vec<String> = if after.is_empty() {
        vec![String::new()]
    } else {
        if serde_json::to_string(after)
            .unwrap_or_default()
            .contains("\"Target\"")
        {
            return Vec::new();
        }
        wordings(&json!({ "Spell": { "effects": after } }))
            .into_iter()
            .take(TAKE)
            .map(|text| format!(" {text}"))
            .collect()
    };
    let mut found = Vec::new();
    let leads: Vec<(String, bool)> = if before.is_empty() {
        heads(value).into_iter().map(|head| (head, true)).collect()
    } else {
        with_effects(value, before)
            .into_iter()
            .take(TAKE)
            .map(|lead| (format!("{lead} "), false))
            .collect()
    };
    for (lead, head) in &leads {
        for sentence in sentences {
            let said = if *head {
                joined(lead, sentence)
            } else {
                format!("{lead}{}", capitalized(sentence))
            };
            for tail in &tails {
                found.push(format!("{said}{tail}"));
            }
        }
    }
    found
}

/// The replacement written as a static ability: "If ... would deal damage ..., it deals double that damage instead."
fn replaced(fields: &Value) -> Vec<String> {
    let (Some(when), Some(by)) = (fields.get("when"), fields.get("by")) else {
        return Vec::new();
    };
    wordings(&json!({ "Replacement": { "when": when, "by": by } }))
}

/// Damage made greater for the turn: the replacement's sentence with "this turn" after its event, the event's "to a
/// permanent or player" said or not, and "any source" for "a source".
fn modified(fields: &Value) -> Vec<String> {
    let Some(by) = fields.get("by") else {
        return Vec::new();
    };
    if fields.pointer("/when/Damage").is_none()
        || !(by.get("Multiply").is_some() || by.get("Add").is_some())
    {
        return Vec::new();
    }
    let mut found = Vec::new();
    for text in replaced(fields) {
        let Some((event, result)) = text
            .strip_prefix("If ")
            .and_then(|rest| rest.cut_once(", "))
        else {
            continue;
        };
        let mut events = vec![format!("{event} this turn")];
        for deal in ["would deal damage", "would deal combat damage"] {
            if let Some((head, tail)) = event.split_once(deal)
                && tail.starts_with(" to ")
            {
                events.push(format!("{head}{deal} this turn{tail}"));
                if tail == " to a permanent or player" {
                    events.push(format!("{head}{deal} this turn"));
                }
            }
        }
        let anyone: Vec<String> = events
            .iter()
            .filter_map(|event| event.strip_prefix("a source "))
            .map(|rest| format!("any source {rest}"))
            .collect();
        events.extend(anyone);
        let mut results = vec![result.to_owned()];
        if event.contains(" to a creature") {
            results.push(result.swap_all(" to it instead", " to that creature instead"));
        }
        for event in &events {
            for result in &results {
                found.push(format!("If {event}, {result}"));
            }
        }
    }
    found
}

/// A target as the cards name it in a sentence: "target creature you control", "another target creature", "any
/// target"; `None` for any other kind of target.
fn target_phrase(spec: &TargetSpec) -> Option<String> {
    spec.bounds.is_one().then_some(())?;
    match &spec.what {
        Targetable::AnyTarget => Some("any target".to_owned()),
        Targetable::Object(selector) => {
            Some(format!("target {}", phrase_text(selector, Form::Target)?))
        }
        Targetable::Another { what, .. } => match &**what {
            Targetable::Object(selector) => Some(format!(
                "another target {}",
                phrase_text(selector, Form::Target)?
            )),
            _ => None,
        },
        _ => None,
    }
}

/// An object or player a shield names: you, ~, a target, the enchanted creature.
fn named(value: &Value, targets: &[TargetSpec]) -> Option<String> {
    if *value == json!("You") {
        return Some("you".to_owned());
    }
    if *value == json!("This") {
        return Some("~".to_owned());
    }
    if *value == json!("Opponents") {
        return Some("an opponent".to_owned());
    }
    if let Some(at) = value
        .get("Target")
        .or_else(|| value.pointer("/Each/0/Is/Target"))
        .and_then(Value::as_u64)
    {
        if value.get("Each").is_some()
            && value.get("Each").and_then(Value::as_array).map(Vec::len) != Some(1)
        {
            return None;
        }
        let spec = targets.get(usize::try_from(at).ok()?)?;
        return target_phrase(spec);
    }
    (*value == json!({ "Each": [{ "Type": "Creature" }, { "Is": "Attached" }] }))
        .then(|| "enchanted creature".to_owned())
}

/// The damage of the event, "combat damage" or "damage"; a source that is any creature of combat damage is no
/// restriction, as only creatures deal combat damage (CR 510.1); `None` for other sources.
fn damage_event(
    damage: &Value,
    targets: &[TargetSpec],
) -> Option<(String, Option<String>, Option<String>)> {
    let map = damage.as_object()?;
    map.keys()
        .all(|key| matches!(key.as_str(), "to" | "source" | "combat"))
        .then_some(())?;
    let combat = match map.get("combat") {
        None => false,
        Some(flag) => flag.as_bool()?,
    };
    let kind = if combat { "combat damage" } else { "damage" };
    let to = match map.get("to") {
        None => None,
        Some(to) => Some(named(to, targets)?),
    };
    let source = match map.get("source") {
        None => None,
        Some(source) if combat && *source == json!([{ "Type": "Creature" }]) => None,
        Some(source) => {
            let [one] = source.as_array()?.as_slice() else {
                return None;
            };
            if *one == json!("This") {
                Some("~".to_owned())
            } else {
                Some(named(one.get("Is")?, targets)?)
            }
        }
    };
    Some((kind.to_owned(), to, source))
}

/// Damage dealt to another object instead: "All damage that would be dealt to you this turn by target attacking creature
/// is dealt to ~ instead.", "The next 3 damage that would be dealt to target creature you control this turn is dealt to
/// another target creature instead."
fn redirected(fields: &Value, targets: &[TargetSpec]) -> Vec<String> {
    let (Some(damage), Some(by)) = (fields.pointer("/when/Damage"), fields.get("by")) else {
        return Vec::new();
    };
    let Some((kind, Some(to), source)) = damage_event(damage, targets) else {
        return Vec::new();
    };
    let (head, instead) = if let Some(redirect) = by.get("Redirect") {
        let keys_ok = redirect
            .as_object()
            .is_some_and(|map| map.keys().all(|key| key == "to"));
        let Some(dealt) = redirect
            .get("to")
            .and_then(|to| named(to, targets))
            .filter(|_| keys_ok)
        else {
            return Vec::new();
        };
        (format!("All {kind}"), dealt)
    } else if let Some(redirect) = by.get("RedirectUpTo") {
        let (Some(most), Some(dealt)) = (
            redirect.get("most").and_then(Value::as_u64),
            redirect.get("to").and_then(|to| named(to, targets)),
        ) else {
            return Vec::new();
        };
        if redirect.as_object().map(serde_json::Map::len) != Some(2) {
            return Vec::new();
        }
        (format!("The next {most} {kind}"), dealt)
    } else {
        return Vec::new();
    };
    let mut found = vec![];
    match source {
        None => found.push(format!(
            "{head} that would be dealt to {to} this turn is dealt to {instead} instead"
        )),
        Some(source) => {
            found.push(format!(
                "{head} that would be dealt to {to} this turn by {source} is dealt to {instead} instead"
            ));
            found.push(format!(
                "{head} that {source} would deal to {to} this turn is dealt to {instead} instead"
            ));
        }
    }
    found.into_iter().map(|text| format!("{text}.")).collect()
}

/// The next damage event dealt to another object instead: "The next time ~ would deal combat damage to an opponent this
/// turn, it deals that damage to target creature instead.", "The next time target attacking creature would deal combat
/// damage to ~ this turn, that creature deals that damage to itself instead."
fn redirected_next(fields: &Value, targets: &[TargetSpec]) -> Vec<String> {
    let (Some(damage), Some(redirect)) = (
        fields.pointer("/when/Damage"),
        fields.pointer("/by/Redirect"),
    ) else {
        return Vec::new();
    };
    if redirect.get("next") != Some(&json!(true))
        || redirect.as_object().map(serde_json::Map::len) != Some(2)
    {
        return Vec::new();
    }
    let Some((kind, Some(to), source)) = damage_event(damage, targets) else {
        return Vec::new();
    };
    let Some(dealt) = redirect.get("to") else {
        return Vec::new();
    };
    let itself = damage
        .get("source")
        .is_some_and(|source| *source == json!([{ "Is": dealt }]));
    let Some(instead) = (if itself {
        Some("itself".to_owned())
    } else {
        named(dealt, targets)
    }) else {
        return Vec::new();
    };
    match source {
        None => vec![format!(
            "The next time {kind} would be dealt to {to} this turn, that damage is dealt to {instead} instead."
        )],
        Some(source) => {
            let noun = source.rsplit(' ').next().unwrap_or_default();
            let subject = if source == "~" {
                "it".to_owned()
            } else {
                format!("that {noun}")
            };
            [subject.as_str(), "it"]
                .iter()
                .map(|subject| {
                    format!(
                        "The next time {source} would deal {kind} to {to} this turn, {subject} deals that damage to {instead} instead."
                    )
                })
                .collect()
        }
    }
}

/// Damage prevented for the turn: "Prevent all combat damage that would be dealt by target blocked creature this turn."
fn prevented_all(fields: &Value, targets: &[TargetSpec]) -> Vec<String> {
    let (Some(damage), Some(by)) = (fields.pointer("/when/Damage"), fields.get("by")) else {
        return Vec::new();
    };
    if *by != json!("Prevent") {
        return Vec::new();
    }
    let Some((kind, to, source)) = damage_event(damage, targets) else {
        return Vec::new();
    };
    match (to, source) {
        (None, None) => vec![format!("Prevent all {kind} that would be dealt this turn.")],
        (Some(to), None) => vec![format!(
            "Prevent all {kind} that would be dealt to {to} this turn."
        )],
        (None, Some(source)) => vec![
            format!("Prevent all {kind} that would be dealt by {source} this turn."),
            format!("Prevent all {kind} {source} would deal this turn."),
        ],
        (Some(to), Some(source)) => vec![
            format!("Prevent all {kind} that would be dealt to {to} by {source} this turn."),
            format!("Prevent all {kind} that would be dealt to {to} this turn by {source}."),
            format!("Prevent all {kind} {source} would deal to {to} this turn."),
        ],
    }
}

/// The next damage prevented: "Prevent the next 1 combat damage that would be dealt to you this turn."
fn next_prevented(fields: &Value) -> Vec<String> {
    let (Some(damage), Some(most)) = (
        fields.pointer("/when/Damage"),
        fields.pointer("/by/PreventUpTo").and_then(Value::as_u64),
    ) else {
        return Vec::new();
    };
    let Some((kind, Some(to), None)) = damage_event(damage, &[]) else {
        return Vec::new();
    };
    vec![format!(
        "Prevent the next {most} {kind} that would be dealt to {to} this turn."
    )]
}

/// Damage a target would deal prevented, and life gained equal to it: "Prevent all damage target spell would deal this
/// turn. You gain life equal to the damage prevented this way.", "The next time target creature would deal damage this
/// turn, prevent that damage. You gain life equal to the damage prevented this way."
fn gained(fields: &Value, targets: &[TargetSpec]) -> Vec<String> {
    let (Some(damage), Some(by)) = (fields.pointer("/when/Damage"), fields.get("by")) else {
        return Vec::new();
    };
    let gain = json!([{ "GainLife": { "amount": "Triggering" } }]);
    let next = if by.get("PreventAnd") == Some(&gain) {
        false
    } else if by.get("PreventNextAnd") == Some(&gain) {
        true
    } else {
        return Vec::new();
    };
    let Some((kind, None, Some(source))) = damage_event(damage, targets) else {
        return Vec::new();
    };
    let life = "You gain life equal to the damage prevented this way.";
    if next {
        vec![format!(
            "The next time {source} would deal {kind} this turn, prevent that damage. {life}"
        )]
    } else {
        vec![
            format!("Prevent all {kind} {source} would deal this turn. {life}"),
            format!("Prevent all {kind} that would be dealt by {source} this turn. {life}"),
        ]
    }
}

/// A creature that would enter without being cast exiled instead for the turn: "Until end of turn, if a nontoken
/// creature would enter and it wasn't cast, exile it instead."
fn exiled_instead(fields: &Value) -> Vec<String> {
    let Some(change) = fields.pointer("/when/ZoneChange") else {
        return Vec::new();
    };
    if fields.get("by") != Some(&json!({ "MoveTo": "Exile" }))
        || change.get("to") != Some(&json!("Battlefield"))
        || change.as_object().map(serde_json::Map::len) != Some(2)
    {
        return Vec::new();
    }
    let Some(mut what) = change.get("what").and_then(Value::as_array).cloned() else {
        return Vec::new();
    };
    let uncast = json!({ "Not": { "WasCast": {} } });
    let Some(at) = what.iter().position(|pred| *pred == uncast) else {
        return Vec::new();
    };
    what.remove(at);
    let Ok(selector) = serde_json::from_value::<Selector>(Value::Array(what)) else {
        return Vec::new();
    };
    let Some(one) = phrase_text(&selector, Form::Subject) else {
        return Vec::new();
    };
    let article = super::super::super::triggers::article(&one);
    vec![format!(
        "Until end of turn, if {article} {one} would enter and it wasn't cast, exile it instead."
    )]
}
