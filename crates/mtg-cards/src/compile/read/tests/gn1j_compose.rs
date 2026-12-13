//! Goal: steps that each write alone write together, the last naming the one target again by a pronoun, and only when no other writer words them and there is at most one target.
use super::*;
use serde_json::{Value, json};

/// A spell with the steps and one target of the shape.
fn spell(target: &Value, effects: &Value) -> Ability {
    serde_json::from_value(json!({ "Spell": { "targets": [target], "effects": effects } }))
        .expect("a spell")
}

/// Gain control until end of turn, then untap, of target 0.
fn threaten() -> Value {
    json!([
        { "Continuous": { "affected": { "Target": 0 }, "duration": "UntilEndOfTurn", "mods": [{ "SetController": "You" }] } },
        { "Untap": { "what": { "Target": 0 } } }
    ])
}

/// The steps with one more at the end.
fn and(mut steps: Value, last: Value) -> Value {
    if let Some(list) = steps.as_array_mut() {
        list.push(last);
    }
    steps
}

#[rstest]
#[case::hijack(
    json!({ "what": { "Object": [{ "AnyOf": [{ "Type": "Artifact" }, { "Type": "Creature" }] }] } }),
    and(threaten(), json!({ "Continuous": { "affected": { "Target": 0 }, "duration": "UntilEndOfTurn", "mods": [{ "AddKeyword": "Haste" }] } })),
    "Gain control of target artifact or creature until end of turn. Untap it. It gains haste until end of turn."
)]
#[case::unwilling_recruit(
    json!({ "what": { "Object": [{ "Type": "Creature" }] } }),
    and(threaten(), json!({ "Continuous": { "affected": { "Target": 0 }, "duration": "UntilEndOfTurn", "mods": [{ "ModifyPT": { "power": "X", "toughness": 0 } }, { "AddKeyword": "Haste" }] } })),
    "Gain control of target creature until end of turn. Untap that creature. It gets +X/+0 and gains haste until end of turn."
)]
#[case::fancy_footwork(
    json!({ "bounds": { "min": 1, "max": 2 }, "what": { "Object": [{ "Type": "Creature" }] } }),
    json!([
        { "Untap": { "what": { "Target": 0 } } },
        { "Continuous": { "affected": { "Target": 0 }, "duration": "UntilEndOfTurn", "mods": [{ "ModifyPT": { "power": 2, "toughness": 2 } }] } }
    ]),
    "Untap one or two target creatures. They each get +2/+2 until end of turn."
)]
fn steps_write_together(#[case] target: Value, #[case] effects: Value, #[case] printed: &str) {
    let texts = written_variants(&spell(&target, &effects));
    assert!(
        texts.iter().any(|text| text == printed),
        "{printed} not in {texts:#?}"
    );
}

/// Two targets keep their own words: no step is said again by a pronoun.
#[test]
fn two_targets_are_not_composed() {
    let ability: Ability = serde_json::from_value(json!({ "Spell": {
        "targets": [{ "what": { "Object": [{ "Type": "Creature" }] } }, { "what": { "Object": [{ "Type": "Artifact" }] } }],
        "effects": [
            { "Untap": { "what": { "Target": 0 } } },
            { "Tap": { "what": { "Target": 1 } } },
            { "Continuous": { "affected": { "Target": 0 }, "duration": "UntilEndOfTurn", "mods": [{ "AddKeyword": "Haste" }] } }
        ]
    } }))
    .expect("a spell");
    assert!(
        written_variants(&ability)
            .iter()
            .all(|text| !text.contains(" It gains haste"))
    );
}
