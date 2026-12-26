//! A step that removes every counter of a kind, and what follows it by their number: "Remove all charge counters from ~.
//! Add one mana of any color for each charge counter removed this way.", "Remove all +1/+1 counters from target creature
//! you control. Draw that many cards." The ability is written with one counter removed and a stand-in for the number, and
//! the words of both are changed. An ability that removes counters in another place too has no such wording: the number
//! would be that of either.

use super::super::variants;
use super::twin_json::{inner_mut, twin};
use crate::ability::Ability;
use crate::compile::read::ability_json::Shared;
use crate::compile::read::counters::kind_text;
use crate::effect::Effect;
use crate::refs::Ref;
use crate::seek::Seek as _;
use crate::value::{Amount, CounterKind};
use serde_json::{Value, json};

/// The number as "that many" or "that much": the words of the stand-in X and what they become.
const THAT_MANY: [(&str, &str); 6] = [
    ("raw X cards", "raw that many cards"),
    ("reate X ", "reate that many "),
    ("ill X cards", "ill that many cards"),
    ("eals X damage", "eals that much damage"),
    ("ain X life", "ain that much life"),
    ("ose X life", "ose that much life"),
];

/// What stands for the number of counters removed.
#[derive(Clone, Copy, PartialEq, Eq)]
enum StandIn {
    /// No step names the number.
    None,
    /// X, for "that many".
    X,
    /// The counters on the source, for "for each ... removed this way" and "the number of ... removed this way".
    OnSource,
    /// One mana of any color, for "one mana of any color for each ... removed this way".
    AnyColor,
}

/// Adds the wordings of an ability with one step that removes every counter of a kind.
pub(super) fn add(ability: &Ability, texts: &mut Vec<String>) {
    let effects = ability.effects();
    let Some((at, kind)) = effects
        .iter()
        .enumerate()
        .find_map(|(at, effect)| Some((at, removes_all(effect)?)))
    else {
        return;
    };
    let (Some(name), Ok(number)) = (
        kind_text(kind),
        serde_json::to_value(Amount::R110RemovedThisWay(kind.clone())),
    ) else {
        return;
    };
    let follows = effects.get(at + 1..).unwrap_or_default();
    let named_in = |steps: &[Effect]| {
        steps
            .iter()
            .filter(|step| serde_json::to_value(step).is_ok_and(|value| count(&value, &number) > 0))
            .count()
    };
    let ways: &[StandIn] = match (named_in(effects), named_in(follows)) {
        (0, 0) => &[StandIn::None],
        (1, 1) if named_in(follows.get(..1).unwrap_or_default()) == 1 => {
            &[StandIn::X, StandIn::OnSource, StandIn::AnyColor]
        }
        (1, 1) => &[StandIn::OnSource, StandIn::AnyColor],
        _ => return,
    };
    for way in ways {
        let Some(plain) = twin(ability, |value| stand_in(value, at, kind, &number, *way)) else {
            continue;
        };
        for text in variants(&plain) {
            if let Some(text) = said(&text, name, *way) {
                texts.extend(together(&text, name));
                texts.push(text);
            }
        }
    }
}

/// The kind of which the step removes every counter from one object.
fn removes_all(effect: &Effect) -> Option<&CounterKind> {
    match effect {
        Effect::RemoveCounters {
            from: from @ (Ref::This | Ref::Target(_) | Ref::Attached | Ref::Triggering),
            counter: Some(kind),
            count: Amount::Counters { on, counter },
            up_to: false,
        } if on == from && counter == kind => Some(kind),
        Effect::RemoveAllCounters {
            from: Ref::This | Ref::Target(_) | Ref::Attached | Ref::Triggering,
            counter: Some(kind),
        } => Some(kind),
        _ => None,
    }
}

/// How often `part` is in the value.
fn count(value: &Value, part: &Value) -> usize {
    if value == part {
        return 1;
    }
    match value {
        Value::Array(items) => items.iter().map(|item| count(item, part)).sum(),
        Value::Object(fields) => fields.values().map(|item| count(item, part)).sum(),
        _ => 0,
    }
}

/// How many steps and costs of the value take counters away.
fn removals(value: &Value) -> usize {
    match value {
        Value::Array(items) => items.iter().map(removals).sum(),
        Value::Object(fields) => fields
            .iter()
            .map(|(key, item)| {
                let takes = key.starts_with("Remove") && key.contains("Counter")
                    || key.as_str() == "MoveCounters";
                usize::from(takes) + removals(item)
            })
            .sum(),
        _ => 0,
    }
}

/// Writes the ability with one counter removed at the step `at` and the stand-in for the number after it.
fn stand_in(
    ability: &mut Shared,
    at: usize,
    kind: &CounterKind,
    number: &Value,
    way: StandIn,
) -> Option<()> {
    if removals(ability) != 1 {
        return None;
    }
    let steps = inner_mut(ability)?.get_mut("effects")?.as_array_mut()?;
    let step = steps.get_mut(at)?;
    let removal = step
        .get("RemoveCounters")
        .or_else(|| step.get("RemoveAllCounters"))?;
    *step = json!({ "RemoveCounters": { "from": removal.get("from")?, "counter": kind } });
    let follows = steps.get_mut(at + 1..)?;
    let (from, to) = match way {
        StandIn::None => return Some(()),
        StandIn::X => (number.clone(), json!("X")),
        StandIn::OnSource => {
            let stands = serde_json::to_value(Amount::Counters {
                on: Ref::This,
                counter: kind.clone(),
            })
            .ok()?;
            // The words of the stand-in would be mixed up with those of the same count in the ability itself.
            if follows.iter().any(|step| count(step, &stands) > 0) {
                return None;
            }
            (number.clone(), stands)
        }
        StandIn::AnyColor => (
            json!({ "AnyCombination": { "count": number } }),
            json!({ "AnyColor": 1 }),
        ),
    };
    let mut swapped = 0;
    for step in follows {
        swapped += swap(step, &from, &to);
    }
    (swapped == 1).then_some(())
}

/// Puts `to` in the place of every `from`; how many there were.
fn swap(value: &mut Value, from: &Value, to: &Value) -> usize {
    if value == from {
        *value = to.clone();
        return 1;
    }
    match value {
        Value::Array(items) => items.iter_mut().map(|item| swap(item, from, to)).sum(),
        Value::Object(fields) => fields.values_mut().map(|item| swap(item, from, to)).sum(),
        _ => 0,
    }
}

/// The words of the card from those of the ability with one counter removed.
fn said(text: &str, name: &str, way: StandIn) -> Option<String> {
    let one = ["emove a ", "emove an "]
        .into_iter()
        .find_map(|verb| text.cut_once(&format!("{verb}{name} counter from ")));
    let (before, after) = one?;
    let after = match way {
        StandIn::None => after.to_owned(),
        StandIn::X => {
            let (x, many) = THAT_MANY.into_iter().find(|(x, _)| after.contains(x))?;
            after.replacen(x, many, 1)
        }
        StandIn::OnSource => [" on ~", " on it"].into_iter().find_map(|on| {
            [" counters", " counter"].into_iter().find_map(|counter| {
                let stands = format!("{name}{counter}{on}");
                after
                    .contains(&stands)
                    .then(|| after.swap_once(&stands, &format!("{name}{counter} removed this way")))
            })
        })?,
        StandIn::AnyColor => {
            let one = "dd one mana of any color";
            let each = format!("{one} for each {name} counter removed this way");
            after.contains(one).then(|| after.replacen(one, &each, 1))?
        }
    };
    let own_x = |part: &str| {
        part.split(|c: char| !c.is_alphanumeric())
            .any(|word| word == "X")
    };
    (way != StandIn::X || !own_x(before) && !own_x(&after))
        .then(|| format!("{before}emove all {name} counters from {after}"))
}

/// After a condition on the counters the removal says "all of them", and a token step joins it by "and": "if ~ has five
/// or more charge counters on it, remove all of them from it and create that many ... tokens."
fn together(text: &str, name: &str) -> Vec<String> {
    let mut texts = Vec::new();
    let named = format!(" {name} counters on it, remove all {name} counters from it");
    if text.matches(&named).count() == 1 {
        let short = format!(" {name} counters on it, remove all of them from it");
        texts.push(text.swap_once(&named, &short));
    }
    let joined: Vec<String> = texts
        .iter()
        .map(String::as_str)
        .chain([text])
        .filter(|text| text.matches(" from it. Create that many ").count() == 1)
        .map(|text| text.swap_once(" from it. Create ", " from it and create "))
        .collect();
    texts.extend(joined);
    texts
}
