//! The upkeep of a later turn: "Draw a card at the beginning of the next turn's upkeep." A second upkeep of the same turn
//! is not the one meant, as it is for "the next upkeep", from whose words these are written.

use crate::ability::Ability;
use crate::compile::read::ability_json::{ability_of, value_of};
use serde_json::Value;

/// The renderers' words for the next upkeep and the oracle's for the one of the next turn.
const W12A_STEP: [(&str, &str); 2] = [
    (
        "the beginning of the next upkeep",
        "the beginning of the next turn's upkeep",
    ),
    (
        "At the beginning of the next upkeep",
        "At the beginning of the next turn's upkeep",
    ),
];

/// Adds the wordings with "the next turn's upkeep" for an ability whose delayed triggers wait for an upkeep of a later
/// turn, from those of the ability that waits for the next upkeep.
pub(super) fn add(ability: &Ability, texts: &mut Vec<String>) {
    let Some(mut value) = value_of(ability) else {
        return;
    };
    let (later, soonest) = w12a_soonest(&mut value);
    // Where one waits for the very next upkeep, no wording tells which of them is meant.
    if later == 0 || soonest > 0 {
        return;
    }
    let Ok(twin) = ability_of(&value) else {
        return;
    };
    texts.extend(
        crate::compile::written_variants(&twin)
            .into_iter()
            .filter(|text| W12A_STEP.iter().any(|(from, _)| text.contains(from)))
            .map(|text| (W12A_STEP.iter()).fold(text, |text, (from, to)| text.replace(from, to))),
    );
}

/// Takes the later turn out of every delayed trigger at the beginning of an upkeep with no player named; how many had it
/// and how many had not.
fn w12a_soonest(value: &mut Value) -> (usize, usize) {
    fn sum<'a>(inner: impl Iterator<Item = &'a mut Value>) -> (usize, usize) {
        inner
            .map(w12a_soonest)
            .fold((0, 0), |all, one| (all.0 + one.0, all.1 + one.1))
    }
    match value {
        Value::Object(map) => {
            let here = map.get_mut("DelayedTrigger").and_then(|delayed| {
                let upkeep = delayed.pointer("/when/StepBegins").is_some_and(|step| {
                    step.get("step").and_then(Value::as_str) == Some("Upkeep")
                        && step.get("whose").is_none()
                });
                let fields = delayed.as_object_mut().filter(|_| upkeep)?;
                Some(fields.remove("later_turn").is_some())
            });
            let (later, soonest) = sum(map.values_mut());
            (
                later + usize::from(here == Some(true)),
                soonest + usize::from(here == Some(false)),
            )
        }
        Value::Array(items) => sum(items.iter_mut()),
        _ => (0, 0),
    }
}
