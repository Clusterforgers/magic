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
    let waiting = w12a_soonest(&mut value);
    if waiting == 0 {
        return;
    }
    let Ok(twin) = ability_of(&value) else {
        return;
    };
    texts.extend(
        crate::compile::written_variants(&twin)
            .into_iter()
            .filter_map(|text| {
                // Each of them is said, so none that waits for the same turn's upkeep is taken for one that does not.
                let said: usize = (W12A_STEP.iter())
                    .map(|(from, _)| text.matches(from).count())
                    .sum();
                (said == waiting).then(|| {
                    (W12A_STEP.iter()).fold(text, |text, (from, to)| text.replace(from, to))
                })
            }),
    );
}

/// Takes the later turn out of every delayed trigger at the beginning of an upkeep with no player named; how many.
fn w12a_soonest(value: &mut Value) -> usize {
    match value {
        Value::Object(map) => {
            let here = map.get_mut("DelayedTrigger").is_some_and(|delayed| {
                let upkeep = delayed.pointer("/when/StepBegins").is_some_and(|step| {
                    step.get("step").and_then(Value::as_str) == Some("Upkeep")
                        && step.get("whose").is_none()
                });
                upkeep
                    && delayed
                        .as_object_mut()
                        .is_some_and(|fields| fields.remove("later_turn").is_some())
            });
            usize::from(here) + map.values_mut().map(w12a_soonest).sum::<usize>()
        }
        Value::Array(items) => items.iter_mut().map(w12a_soonest).sum(),
        _ => 0,
    }
}
