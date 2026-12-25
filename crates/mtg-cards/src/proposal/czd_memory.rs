//! czd: what a card keeps in mind from one ability for another ("the tokens created with it", "the chosen creature").
//! The words of the ability that asks cannot say whether another wrote it down, so the whole card is asked.

use std::collections::BTreeSet;

use serde_json::Value;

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
}
