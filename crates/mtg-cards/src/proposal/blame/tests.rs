//! Goal: blame names the unwritten part of each ability kind, and "the combination" only when every part writes alone.

use rstest::rstest;
use serde_json::{Value, json};

use super::construct;
use crate::ability::Ability;

/// Field of the Dead's condition: seven or more lands with different names.
fn seven_names() -> Value {
    json!({ "Compare": { "left": { "Distinct": { "of": [{ "Type": "Land" }, { "ControlledBy": "You" }], "stat": "Name" } }, "op": "Ge", "right": 7 } })
}

#[rstest]
#[case::written_whole(json!({ "Rule": { "rule": { "LookAtTopAnyTime": "You" } } }), "Rule (the combination or its shape)")]
#[case::rule_shape(
    json!({ "Rule": { "rule": { "MayCast": { "from": "Library", "play": true, "what": ["TopOfLibrary"], "rather": [{ "PayLife": { "Stat": { "of": "This", "stat": "ManaValue" } } }] } } } }),
    "Rule (rule MayCast from+play+rather+what)"
)]
#[case::replacement_pair(
    json!({ "Replacement": { "when": { "LifeGain": { "who": "EachPlayer" } }, "by": "Prevent" } }),
    "Replacement (when LifeGain, by Prevent)"
)]
#[case::replacement_condition(
    json!({ "Replacement": { "when": { "Enters": { "what": ["This"] } }, "by": "Tapped", "condition": seven_names() } }),
    "Replacement (condition Compare left:Distinct+op+right)"
)]
#[case::cost_written(
    json!({ "CostModifier": { "applies_to": ["This"], "change": "Reduce", "mana": "{1}", "per": { "Distinct": { "of": [{ "Type": "Land" }, { "ControlledBy": "You" }], "stat": "Name" } } } }),
    "CostModifier (the combination or its shape)"
)]
#[case::trigger_condition(
    json!({ "Triggered": { "when": { "ZoneChange": { "what": ["This"], "to": "Battlefield" } }, "if": seven_names(), "effects": [{ "Draw": {} }] } }),
    "Triggered (trigger ZoneChange with condition Compare left:Distinct+op+right)"
)]
fn names_the_part(#[case] ability: Value, #[case] wanted: &str) {
    let ability: Ability = serde_json::from_value(ability).expect("an ability");
    assert_eq!(construct(&ability), wanted);
}
