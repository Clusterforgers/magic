//! czd: what a card keeps in mind from one ability for another ("the tokens created with it", "the chosen creature").
//! The words of the ability that asks cannot say whether another wrote it down, so the whole card is asked.

use std::collections::BTreeSet;

use serde_json::Value;

use crate::ability::Ability;
use crate::card::Card;
use crate::load::LoadError;

/// The names of the memories a card reads that none of its steps writes, each as a problem.
pub(super) fn unwritten(card: &Card, file: &str) -> Vec<LoadError> {
    let Ok(value) = serde_json::to_value(card) else {
        return Vec::new();
    };
    let (mut read, mut written) = (BTreeSet::new(), BTreeSet::new());
    gather(&value, &mut read, &mut written);
    read.difference(&written)
        .map(|slot| LoadError {
            file: file.to_owned(),
            path: String::new(),
            message: format!("reads the memory \"{slot}\", which no step writes"),
        })
        .collect()
}

/// Of the `proposed` abilities the one that does what `compiled` does and writes down besides what another ability of the
/// card reads. The compiler reads a clause for itself and cannot know that "that player" of a later one means its target.
pub(super) fn keeping<'a>(proposed: &'a [Ability], compiled: &Ability) -> Option<&'a Ability> {
    let all = serde_json::to_value(proposed).ok()?;
    let (mut read, mut written) = (BTreeSet::new(), BTreeSet::new());
    gather(&all, &mut read, &mut written);
    if read.is_empty() {
        return None;
    }
    let compiled = serde_json::to_value(compiled).ok()?;
    proposed.iter().find(|ability| {
        serde_json::to_value(ability).is_ok_and(|mut value| {
            let mut slots = BTreeSet::new();
            without_memory(&mut value, &mut slots);
            !slots.is_empty()
                && slots.iter().all(|slot| read.contains(slot.as_str()))
                && value == compiled
        })
    })
}

/// Takes the steps that write or forget a memory out of every list; `slots` gathers their names.
fn without_memory(value: &mut Value, slots: &mut BTreeSet<String>) {
    match value {
        Value::Array(items) => {
            items.retain(|item| match memory_of(item) {
                Some(slot) => {
                    slots.insert(slot.to_owned());
                    false
                }
                None => true,
            });
            for item in items {
                without_memory(item, slots);
            }
        }
        Value::Object(map) => {
            for inner in map.values_mut() {
                without_memory(inner, slots);
            }
        }
        _ => {}
    }
}

/// The memory a step writes or forgets, when it does nothing else.
fn memory_of(step: &Value) -> Option<&str> {
    let steps = step.as_object().filter(|map| map.len() == 1)?;
    let (kind, body) = steps.iter().next()?;
    matches!(kind.as_str(), "Remember" | "Forget" | "RememberValue")
        .then(|| body.get("slot").and_then(Value::as_str))?
}

/// Gathers the memories read and written anywhere in the value.
fn gather<'v>(value: &'v Value, read: &mut BTreeSet<&'v str>, written: &mut BTreeSet<&'v str>) {
    match value {
        Value::Object(map) => {
            for (kind, body) in map {
                if let Some(slot) = body.get("slot").and_then(Value::as_str) {
                    match kind.as_str() {
                        "Remembered" | "R113Stored" => read.insert(slot),
                        "Forget" => false,
                        _ => written.insert(slot),
                    };
                }
                gather(body, read, written);
            }
        }
        Value::Array(items) => {
            for item in items {
                gather(item, read, written);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    //! Goal: a memory is read only where a step of the card writes it: forgetting it or writing another is not enough.

    use rstest::rstest;
    use serde_json::{Value, json};

    use super::*;

    #[rstest]
    #[case::written(json!([{ "Remember": { "what": "This", "slot": "a" } }]), 0)]
    #[case::a_number_written(json!([{ "RememberValue": { "value": 1, "slot": "a" } }]), 0)]
    #[case::written_deep(json!([{ "If": { "then": [{ "Remember": { "slot": "a" } }] } }]), 0)]
    #[case::another(json!([{ "Remember": { "what": "This", "slot": "b" } }]), 1)]
    #[case::forgotten_only(json!([{ "Forget": { "slot": "a" } }]), 1)]
    #[case::nothing(json!([]), 1)]
    fn a_memory_is_written_by_a_step(#[case] steps: Value, #[case] missing: usize) {
        let card = json!([steps, { "Exile": { "what": { "Remembered": { "on": "This", "slot": "a" } } } }]);
        let (mut read, mut written) = (BTreeSet::new(), BTreeSet::new());
        gather(&card, &mut read, &mut written);
        assert_eq!(read.difference(&written).count(), missing);
    }

    /// An ability of a card that enters, with these steps.
    fn entering(steps: &Value) -> Ability {
        serde_json::from_value(json!({ "Triggered": {
            "when": { "ZoneChange": { "what": ["This"], "to": "Battlefield" } },
            "targets": [{ "what": "Player" }],
            "effects": steps
        } }))
        .unwrap()
    }

    #[rstest]
    #[case::the_player_is_kept(3, "remembered", "remembered", true)]
    #[case::another_number(4, "remembered", "remembered", false)]
    #[case::a_memory_nobody_reads(3, "other", "remembered", false)]
    fn an_ability_that_writes_down_what_another_reads_stays(
        #[case] amount: i32,
        #[case] written: &str,
        #[case] asked: &str,
        #[case] kept: bool,
    ) {
        let compiled = entering(&json!([{ "LoseLife": { "who": { "Target": 0 }, "amount": 3 } }]));
        let proposed = [
            entering(&json!([
                { "LoseLife": { "who": { "Target": 0 }, "amount": amount } },
                { "Forget": { "slot": written } },
                { "Remember": { "what": { "Target": 0 }, "slot": written } }
            ])),
            serde_json::from_value(json!({ "Triggered": {
                "when": { "ZoneChange": { "what": ["This"], "from": "Battlefield" } },
                "effects": [{ "GainLife": {
                    "who": { "Remembered": { "on": "This", "slot": asked } }, "amount": 3
                } }]
            } }))
            .unwrap(),
        ];
        assert_eq!(
            keeping(&proposed, &compiled).is_some_and(|found| *found == proposed[0]),
            kept
        );
        assert_eq!(keeping(&proposed[..1], &compiled), None);
    }
}
