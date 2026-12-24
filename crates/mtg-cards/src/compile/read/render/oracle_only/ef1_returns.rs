//! ef1: an exiled card a delayed trigger returns to the battlefield with counters on it (checker only): "Exile target
//! creature. At the beginning of the next end step, return that card to the battlefield under its owner's control with a
//! +1/+1 counter on it." The return is written without its counters, then "with a +1/+1 counter on it" follows the
//! control, with the step after it or before the return.

use crate::compile::read::distinct::Distinct as _;
use serde_json::Value;

use super::w4d_parts::{parts, with_effects};
use super::w4e_counters::w4e_counter_phrase;
use crate::ability::Ability;
use crate::value::{Amount, CounterKind};

/// Where the counters are, in a delayed trigger whose one step returns a card.
const COUNTERS: &str = "/DelayedTrigger/effects/0/Move/to/Battlefield/counters";

/// The step of the return as the writers say it after the control.
const STEP: &str = " at the beginning of the next end step";

/// Adds the wordings of an ability whose delayed trigger returns a card with one kind of counter on it.
pub(super) fn add(ability: &Ability, texts: &mut Vec<String>) {
    let Some((value, mut effects)) = parts(ability) else {
        return;
    };
    let Some(at) = effects
        .iter()
        .position(|effect| effect.pointer(COUNTERS).is_some())
    else {
        return;
    };
    if effects[at]
        .pointer("/DelayedTrigger/effects")
        .and_then(Value::as_array)
        .map(Vec::len)
        != Some(1)
    {
        return;
    }
    let Some(phrase) = effects[at].pointer(COUNTERS).and_then(counter_phrase) else {
        return;
    };
    if let Some(battlefield) = effects[at]
        .pointer_mut("/DelayedTrigger/effects/0/Move/to/Battlefield")
        .and_then(Value::as_object_mut)
    {
        battlefield.remove("counters");
    }
    let with = format!(" with {phrase} on it");
    let mut found = Vec::new();
    for text in with_effects(&value, &effects) {
        for control in ["under its owner's control", "under your control"] {
            let Some((head, tail)) = text.split_once(control) else {
                continue;
            };
            if !head.contains("eturn ") || tail.contains(control) {
                continue;
            }
            found.push(format!("{head}{control}{with}{tail}"));
            // The step said before the return: "At the beginning of the next end step, return that card ...".
            if let (Some(rest), Some((before, returned))) =
                (tail.strip_prefix(STEP), head.rsplit_once("Return "))
            {
                found.push(format!(
                    "{before}At the beginning of the next end step, return {returned}{control}{with}{rest}"
                ));
            }
        }
    }
    found = texts.absent(found);
    found.sort();
    found.dedup();
    texts.extend(found);
}

/// "a +1/+1 counter", "two +1/+1 counters": the one kind of counter a card returns with.
fn counter_phrase(counters: &Value) -> Option<String> {
    let [one] = counters.as_array()?.as_slice() else {
        return None;
    };
    let kind = serde_json::from_value::<CounterKind>(one.get(0)?.clone()).ok()?;
    let count = i32::try_from(one.get(1)?.as_u64()?).ok()?;
    w4e_counter_phrase(&Amount::Fixed(count), &kind)
}
