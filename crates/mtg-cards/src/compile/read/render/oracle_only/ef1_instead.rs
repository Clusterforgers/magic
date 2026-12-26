//! ef1: a last step whose number a condition picks (`Amount::When` in its count), said as the step with the smaller
//! number and the bigger one "instead" under the condition (checker only): "Draw two cards. If you control a Jace
//! planeswalker, draw three cards instead.", "Put five +1/+1 counters on target creature. If this spell was cast from a
//! graveyard, put ten +1/+1 counters on that creature instead.", "Put a +1/+1 counter on that creature. If ~ has five or
//! more quest counters on it, instead put two +1/+1 counters on that creature."

use crate::compile::read::distinct::Distinct as _;
use crate::seek::Seek as _;
use serde_json::{Value, json};

use super::super::super::conditional::condition_texts;
use super::super::super::selectors::{Form, phrase_text, spec_text};
use super::twin_json::{inner_mut, lowered};
use super::w4d_parts::{capitalized, heads, parts, with_effects};
use crate::ability::Ability;
use crate::refs::{TargetSpec, Targetable};
use crate::value::Condition;

/// The most wordings of the smaller step taken.
const TAKE: usize = 12;

/// Adds the wordings of an ability whose last step has a count a condition picks.
pub(super) fn add(ability: &Ability, texts: &mut Vec<String>) {
    let Some((value, effects)) = parts(ability) else {
        return;
    };
    let Some((last, before)) = effects.split_last() else {
        return;
    };
    let Some((kind, fields)) = last
        .as_object()
        .filter(|map| map.len() == 1)
        .and_then(|map| map.iter().next())
    else {
        return;
    };
    // Draws and counters; the other steps (tokens, damage, copies) say the bigger number in their own words.
    if !matches!(kind.as_str(), "Draw" | "PutCounters") {
        return;
    }
    let Some(when) = fields.get("count").and_then(|count| count.get("When")) else {
        return;
    };
    let (Some(condition), Some(then), Some(otherwise)) = (
        when.get("condition"),
        when.get("then"),
        when.get("otherwise"),
    ) else {
        return;
    };
    let Ok(condition) = serde_json::from_value::<Condition>(condition.clone()) else {
        return;
    };
    let held = condition_texts(&condition);
    if held.is_empty() {
        return;
    }
    let counted = |count: &Value| {
        let mut fields = fields.clone();
        if let Some(map) = fields.as_object_mut() {
            map.insert("count".to_owned(), count.clone());
        }
        json!({ kind: fields })
    };
    let mut smaller = before.to_vec();
    smaller.push(counted(otherwise));
    let firsts: Vec<String> = with_effects(&value, &smaller)
        .into_iter()
        .take(TAKE)
        .collect();
    let bigger = bigger_steps(&value, &counted(then));
    let mut found = Vec::new();
    for first in &firsts {
        for step in &bigger {
            for condition in &held {
                found.push(format!("{first} If {condition}, {step} instead."));
                found.push(format!("{first} If {condition}, instead {step}."));
                found.push(format!(
                    "{first} {} instead if {condition}.",
                    capitalized(step)
                ));
            }
        }
    }
    found = texts.absent(found);
    found.sort();
    found.dedup();
    texts.extend(found);
}

/// The bigger step alone, in lower case without its period: the ability's head taken off, and a target it names again
/// said as "that creature".
fn bigger_steps(value: &Value, step: &Value) -> Vec<String> {
    let starts = heads(value);
    let mut steps = Vec::new();
    for text in with_effects(value, std::slice::from_ref(step)) {
        let Some(sentence) = starts
            .iter()
            .filter(|head| !head.is_empty())
            .find_map(|head| text.strip_prefix(head.as_str()))
            .or_else(|| starts.iter().any(String::is_empty).then_some(text.as_str()))
            .and_then(|sentence| sentence.strip_suffix('.'))
        else {
            continue;
        };
        if sentence.contains(". ") {
            continue;
        }
        steps.extend(named_again(value, &lowered(sentence)));
    }
    steps.sort();
    steps.dedup();
    steps
}

/// The step with the ability's one target said as "that <noun>" (the target is named in the step before): "target
/// creature you control" is "that creature".
fn named_again(value: &Value, step: &str) -> Vec<String> {
    let mut value = value.clone();
    let specs: Vec<TargetSpec> = inner_mut(&mut value)
        .and_then(|inner| inner.get("targets").cloned())
        .and_then(|targets| serde_json::from_value(targets).ok())
        .unwrap_or_default();
    let [spec] = specs.as_slice() else {
        return vec![step.to_owned()];
    };
    let (Some(said), Targetable::Object(selector)) = (spec_text(spec), &spec.what) else {
        return Vec::new();
    };
    let Some(noun) = phrase_text(selector, Form::Target)
        .and_then(|phrase| phrase.split(' ').next().map(str::to_owned))
    else {
        return Vec::new();
    };
    if !step.contains(&said) {
        return Vec::new();
    }
    vec![step.swap_once(&said, &format!("that {noun}"))]
}
