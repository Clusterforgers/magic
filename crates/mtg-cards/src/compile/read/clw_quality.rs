//! clw: a quality of a group that only some writers word ("enchanted creature you control" of a step, not of an event),
//! written by way of a quality all of them word: the ability with the other quality is written, and the quality's own
//! words are put back in its place.

use serde_json::{Value, json};

use crate::ability::Ability;

/// The most wordings of the twin that are kept.
const MOST: usize = 256;

/// A quality's data, its stand-in and the words of the stand-in with the quality's own.
type Quality = (Value, Value, &'static [(&'static str, &'static str)]);

/// The qualities: the data, the stand-in every writer words, and the words of the stand-in with the quality's own.
fn qualities() -> [Quality; 3] {
    [
        (
            json!({"HasAttached": [{"Subtype": "Aura"}]}),
            json!("Goaded"),
            &[
                ("a goaded ", "an enchanted "),
                ("Goaded ", "Enchanted "),
                ("goaded ", "enchanted "),
            ],
        ),
        (
            json!({"HasAttached": [{"Subtype": "Equipment"}]}),
            json!("Goaded"),
            &[
                ("a goaded ", "an equipped "),
                ("Goaded ", "Equipped "),
                ("goaded ", "equipped "),
            ],
        ),
        (
            json!("DamagedThisTurn"),
            json!("EnteredThisTurn"),
            &[
                (
                    "s that entered this turn",
                    "s that were dealt damage this turn",
                ),
                (
                    " that entered this turn",
                    " that was dealt damage this turn",
                ),
            ],
        ),
    ]
}

/// The wordings of an ability with a quality no writer words where it stands.
pub(super) fn clw_quality_wordings(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    if !texts.is_empty() || super::written_memo::in_parts() {
        return;
    }
    let Ok(value) = serde_json::to_value(ability) else {
        return;
    };
    let data = value.to_string();
    for (quality, stand_in, words) in qualities() {
        // The stand-in is the quality's alone: its words are all put back.
        if !data.contains(&quality.to_string())
            || data.contains(stand_in.as_str().unwrap_or_default())
        {
            continue;
        }
        let mut twin = value.clone();
        replace(&mut twin, &quality, &stand_in);
        let Ok(twin) = serde_json::from_value::<Ability>(twin) else {
            continue;
        };
        for text in written(&twin).into_iter().take(MOST) {
            let mut own = text.clone();
            for (from, to) in words {
                own = own.replace(from, to);
            }
            if own != text && !texts.contains(&own) {
                texts.push(own);
            }
        }
    }
}

/// The value with every `from` as `to`.
fn replace(value: &mut Value, from: &Value, to: &Value) {
    if value == from {
        *value = to.clone();
        return;
    }
    match value {
        Value::Array(all) => all.iter_mut().for_each(|one| replace(one, from, to)),
        Value::Object(map) => map.values_mut().for_each(|one| replace(one, from, to)),
        _ => {}
    }
}
