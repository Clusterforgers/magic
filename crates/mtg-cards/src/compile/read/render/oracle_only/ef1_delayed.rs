//! ef1: a delayed trigger on an event that closes a spell or an ability (CR 603.7), its effects said as a trigger on that
//! event says them, so they may name what triggered it (checker only): "When target creature dies this turn, return that
//! card to the battlefield under its owner's control.", "Choose target creature. When that creature dies this turn, you
//! earthbend 4.", "{2}: ~ fights another target creature you control. When ~ dies this turn, return it to the
//! battlefield transformed under your control."; and the extra turn whose end step loses the game ("Take an extra turn
//! after this one. At the beginning of that turn's end step, you lose the game."). A delayed trigger at a step is
//! `w4d_later`'s and `w5c_later`'s.

use crate::compile::read::distinct::Distinct as _;
use crate::seek::Seek as _;
use serde_json::{Value, json};

use super::twin_json::{inner_mut, lowered};
use super::w4d_parts::{capitalized, heads, joined, parts, swapped, with_effects, wordings};
use crate::ability::Ability;

/// The most wordings of the delayed trigger's sentence taken.
const TAKE: usize = 12;

/// Adds the wordings of an ability that ends with a delayed trigger on an event, and of the extra turn that is lost.
pub(super) fn add(ability: &Ability, texts: &mut Vec<String>) {
    let Some((value, effects)) = parts(ability) else {
        return;
    };
    let mut found = Vec::new();
    if let Some(text) = extra_turn_lost(&value, &effects) {
        found.push(text);
    }
    found.extend(event_later(&value, &effects));
    found = texts.absent(found);
    found.sort();
    found.dedup();
    texts.extend(found);
}

/// "Take an extra turn after this one. At the beginning of that turn's end step, you lose the game.": the next upkeep
/// is the extra turn's, and a trigger set up then for its end step loses the game.
fn extra_turn_lost(value: &Value, effects: &[Value]) -> Option<String> {
    value.get("Spell")?;
    let [turn, delayed] = effects else {
        return None;
    };
    (*turn == json!({ "ExtraTurn": {} })).then_some(())?;
    let upkeep = only(delayed.get("DelayedTrigger")?)?;
    step_of_yours(upkeep.get("when")?, "Upkeep").then_some(())?;
    (upkeep.get("this_turn").is_none()).then_some(())?;
    let [inner] = upkeep.get("effects")?.as_array()?.as_slice() else {
        return None;
    };
    let end = only(inner.get("DelayedTrigger")?)?;
    step_of_yours(end.get("when")?, "End").then_some(())?;
    (end.get("this_turn") == Some(&json!(true))).then_some(())?;
    (end.get("effects")? == &json!([{ "LoseGame": {} }])).then_some(())?;
    Some(
        "Take an extra turn after this one. At the beginning of that turn's end step, you lose the game.".to_owned(),
    )
}

/// The fields of a delayed trigger that triggers once, with no targets, end or condition of its own.
fn only(delayed: &Value) -> Option<&Value> {
    let map = delayed.as_object()?;
    let plain = map
        .keys()
        .all(|key| matches!(key.as_str(), "when" | "effects" | "this_turn"));
    plain.then_some(delayed)
}

/// Whether the event is the beginning of the step of any player's turn or of yours (the turn the controller takes).
fn step_of_yours(when: &Value, step: &str) -> bool {
    let Some(begins) = when.get("StepBegins") else {
        return false;
    };
    begins.get("step") == Some(&json!(step))
        && begins
            .get("whose")
            .is_none_or(|whose| *whose == json!("You"))
        && begins.as_object().is_some_and(|map| map.len() <= 2)
}

/// The wordings of the steps before a delayed trigger on an event and of that trigger, its effects said after the event.
fn event_later(value: &Value, effects: &[Value]) -> Vec<String> {
    let Some((last, before)) = effects.split_last() else {
        return Vec::new();
    };
    let Some(delayed) = last.get("DelayedTrigger") else {
        return Vec::new();
    };
    let Some(map) = delayed.as_object() else {
        return Vec::new();
    };
    let plain = map
        .keys()
        .all(|key| matches!(key.as_str(), "when" | "effects" | "this_turn" | "once"));
    // A move ("dies") or a cast ("When you next cast an artifact spell this turn"): the events whose object the steps
    // name as the writers of triggers do.
    let Some(when) = delayed.get("when").filter(|when| {
        plain && (when.get("ZoneChange").is_some() || when.get("SpellCast").is_some())
    }) else {
        return Vec::new();
    };
    let once = delayed.get("once").is_none_or(|once| *once == json!(true));
    let this_turn = delayed.get("this_turn") == Some(&json!(true));
    let mut when = when.clone();
    let mut later = delayed.get("effects").cloned().unwrap_or_default();
    // The target the trigger waits for is `~` in the trigger written alone, then named back.
    let targets = target_specs(value);
    let reference = (0..targets.len())
        .map(|at| json!({ "Target": at }))
        .find(|reference| when.to_string().contains(&reference.to_string()));
    if let Some(reference) = &reference {
        if delayed.to_string().contains("\"This\"") {
            return Vec::new();
        }
        swapped(&mut when, reference, &json!("This"));
        swapped(&mut later, reference, &json!("This"));
    }
    let sentences = sentences(&when, &later, once, this_turn);
    if sentences.is_empty() {
        return Vec::new();
    }
    let mut found = Vec::new();
    if before.is_empty() {
        let names = match &reference {
            Some(reference) => described(&targets, reference),
            None => vec!["~".to_owned()],
        };
        for head in heads(value) {
            for name in &names {
                for sentence in &sentences {
                    found.push(joined(&head, &named_back(sentence, name)));
                }
            }
        }
        // "Choose target creature. When that creature dies this turn, ...": the target named first.
        if let Some(reference) = &reference {
            let noun = noun(targets.get(index(reference)).unwrap_or(&Value::Null));
            for head in heads(value) {
                for chosen in described(&targets, reference) {
                    for sentence in &sentences {
                        let lead = joined(&head, &format!("Choose {chosen}."));
                        found.push(format!(
                            "{lead} {}",
                            named_back(sentence, &format!("that {noun}"))
                        ));
                    }
                }
            }
        }
    } else {
        let names = match &reference {
            Some(reference) => {
                let noun = noun(targets.get(index(reference)).unwrap_or(&Value::Null));
                vec!["it".to_owned(), format!("that {noun}")]
            }
            None => vec!["~".to_owned()],
        };
        for lead in with_effects(value, before).iter().take(TAKE) {
            for name in &names {
                for sentence in &sentences {
                    found.push(format!("{lead} {}", named_back(sentence, name)));
                }
            }
        }
    }
    found
}

/// The targets of the ability, as JSON.
fn target_specs(value: &Value) -> Vec<Value> {
    let mut value = value.clone();
    inner_mut(&mut value)
        .and_then(|inner| inner.get("targets"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

/// The index of a target reference.
fn index(reference: &Value) -> usize {
    reference
        .get("Target")
        .and_then(Value::as_u64)
        .and_then(|at| usize::try_from(at).ok())
        .unwrap_or_default()
}

/// The sentences of the delayed trigger with the object it waits for as `~`: its event as a trigger says it, "When" for
/// one that triggers once and "Whenever" for one that triggers again, "this turn" for one that waits until the turn
/// ends, and its effects as that trigger says them.
fn sentences(when: &Value, later: &Value, once: bool, this_turn: bool) -> Vec<String> {
    let event_heads = heads(&json!({ "Triggered": { "when": when, "effects": [] } }));
    if event_heads.is_empty() {
        return Vec::new();
    }
    let bodies: Vec<String> = wordings(&json!({ "Triggered": { "when": when, "effects": later } }))
        .iter()
        .filter_map(|text| {
            event_heads
                .iter()
                .find_map(|head| text.strip_prefix(head.as_str()))
        })
        .map(str::to_owned)
        .collect();
    let mut found = Vec::new();
    for head in &event_heads {
        let head = match (once, head.strip_prefix("Whenever ")) {
            (true, Some(rest)) => format!("When {rest}"),
            (false, None) => match head.strip_prefix("When ") {
                Some(rest) => format!("Whenever {rest}"),
                None => continue,
            },
            _ => head.clone(),
        };
        let Some(event) = head.strip_suffix(", ") else {
            continue;
        };
        let head = if this_turn {
            format!("{event} this turn, ")
        } else {
            head.clone()
        };
        for body in bodies.iter().take(TAKE) {
            found.push(format!("{head}{body}"));
        }
    }
    found.sort();
    found.dedup();
    found
}

/// The sentence with `~` named back by `name`, and `~'s` by its possessive; a name opening the sentence keeps its
/// capital.
fn named_back(sentence: &str, name: &str) -> String {
    let possessive = if name == "it" {
        "its".to_owned()
    } else {
        format!("{name}'s")
    };
    let text = sentence.swap_all("~'s", &possessive).replace('~', name);
    if sentence.starts_with('~') {
        capitalized(&text)
    } else {
        text
    }
}

/// The kind a target is named back by: "creature" for any creature ("that creature" of an artifact creature), else its
/// first card type ("spell", "artifact"), else "permanent".
fn noun(target: &Value) -> String {
    let filter = target.pointer("/what/Object").and_then(Value::as_array);
    let filter = filter.map_or_default(Vec::as_slice);
    let types: Vec<&str> = filter
        .iter()
        .filter_map(|part| part.get("Type").and_then(Value::as_str))
        .collect();
    let kind = if types.contains(&"Creature") {
        Some("Creature")
    } else {
        types.first().copied()
    };
    kind.map_or_else(|| "permanent".to_owned(), str::to_lowercase)
}

/// The target as the renderers name it ("target creature you control").
fn described(targets: &[Value], reference: &Value) -> Vec<String> {
    wordings(&json!({ "Spell": { "targets": targets, "effects": [{ "Destroy": { "what": reference } }] } }))
        .iter()
        .filter_map(|text| text.strip_prefix("Destroy ")?.strip_suffix('.'))
        .map(lowered)
        .collect()
}
