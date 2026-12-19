//! rr1: a pass over the targets that no other writer words (checker only). A pass whose one step is a delayed trigger
//! about the object of the pass says the trigger about the targets ("Sacrifice it at the beginning of the next end
//! step."), and a pass in which each target deals damage equal to its power to another target says "each deal damage
//! equal to their power to target creature".

use super::super::super::selectors::spec_text;
use super::super::written_variants;
use super::rr1_lasting::with_steps;
use super::standin::with_effects;
use crate::ability::Ability;
use crate::effect::Effect;
use crate::refs::{Ref, TargetSpec};
use crate::value::Amount;
use serde_json::{Value, json};

/// The most wordings taken of the steps before the pass.
const RR1_TAKE: usize = 8;

/// The targets and steps of an ability that does something as it resolves, to change.
fn steps_mut(ability: &mut Ability) -> Option<(&[TargetSpec], &mut Vec<Effect>)> {
    match ability {
        Ability::Spell { targets, effects }
        | Ability::Triggered {
            targets, effects, ..
        }
        | Ability::Activated {
            targets, effects, ..
        } => Some((targets, effects)),
        _ => None,
    }
}

/// The JSON with every `{"Bound": name}` in it naming the targets instead.
fn unbound(value: &Value, name: &str) -> Value {
    match value {
        Value::Object(map) if map.len() == 1 && map.get("Bound") == Some(&json!(name)) => {
            json!({ "Target": 0 })
        }
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(key, inner)| (key.clone(), unbound(inner, name)))
                .collect(),
        ),
        Value::Array(list) => Value::Array(list.iter().map(|inner| unbound(inner, name)).collect()),
        other => other.clone(),
    }
}

/// The delayed trigger of a pass over the one target, about the target: a sacrifice of as many as the target is, of one
/// target, is the sacrifice of it.
fn delayed(over: &Ref, bind: &str, body: &[Effect], one: bool) -> Option<Effect> {
    let ([step @ Effect::DelayedTrigger { .. }], Ref::Target(0)) = (body, over) else {
        return None;
    };
    let mut value = unbound(&serde_json::to_value(step).ok()?, bind);
    let count = json!({ "Count": [{ "Is": { "Target": 0 } }] });
    if one
        && let Some(steps) = value.pointer_mut("/DelayedTrigger/effects")
        && let Some(list) = steps.as_array_mut()
    {
        for inner in list {
            if let Some(sacrifice) = inner
                .pointer_mut("/Sacrifice")
                .and_then(Value::as_object_mut)
                && sacrifice.get("count") == Some(&count)
            {
                sacrifice.remove("count");
            }
        }
    }
    serde_json::from_value(value).ok()
}

/// "each deal damage equal to their power to target creature an opponent controls": each target of the first deals
/// damage equal to its power to the second target.
fn each_deals(over: &Ref, bind: &str, body: &[Effect], targets: &[TargetSpec]) -> Option<String> {
    let shape = json!([{ "DealDamage": {
        "source": { "Bound": bind },
        "to": { "Target": 1 },
        "amount": { "Stat": { "of": { "Bound": bind }, "stat": "Power" } }
    } }]);
    (*over == Ref::Target(0) && serde_json::to_value(body).ok()? == shape).then_some(())?;
    Some(format!(
        "each deal damage equal to their power to {}",
        spec_text(targets.get(1)?)?
    ))
}

/// Adds the wordings of an ability with a pass over its targets these words say.
pub(super) fn add(ability: &Ability, texts: &mut Vec<String>) {
    let mut changed = ability.clone();
    let Some((targets, effects)) = steps_mut(&mut changed) else {
        return;
    };
    let Some((at, over, bind, body)) =
        effects
            .iter()
            .enumerate()
            .find_map(|(at, step)| match step {
                Effect::RepeatEach {
                    over,
                    bind,
                    effects,
                } => Some((at, over.clone(), bind.clone(), effects.clone())),
                _ => None,
            })
    else {
        return;
    };
    let one = targets
        .first()
        .is_some_and(|spec| spec.bounds.max == Some(Amount::one()));
    let mut found = Vec::new();
    if let Some(step) = delayed(&over, &bind, &body, one) {
        effects[at] = step;
        found.extend(written_variants(&changed));
    } else if at + 1 == effects.len()
        && let Some(deals) = each_deals(&over, &bind, &body, targets)
    {
        let before = effects[..at].to_vec();
        let named =
            serde_json::to_string(&before).is_ok_and(|text| text.contains("{\"Target\":0}"));
        if before.is_empty() {
            if let Some(subject) = targets.first().and_then(spec_text) {
                found.extend(with_effects(ability, &format!("{subject} {deals}")));
            }
        } else if named {
            for head in written_variants(&with_steps(ability, &before))
                .iter()
                .take(RR1_TAKE)
            {
                found.push(format!("{head} They {deals}."));
            }
        }
    }
    for text in found {
        if !texts.contains(&text) {
            texts.push(text);
        }
    }
}
