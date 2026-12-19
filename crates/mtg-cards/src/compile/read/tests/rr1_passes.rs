//! Goal: a pass over the targets writes as what it does to them: a delayed trigger about the object of the pass as the
//! trigger about the target ("Sacrifice it at the beginning of the next end step."), and each target dealing damage
//! equal to its power to another target as "each deal damage equal to their power to"; near misses (a group sacrificed
//! one at a time, toughness for power, another source) are never written so.
use super::*;
use serde_json::{Map, Value, json};

/// A spell of the targets and the steps.
fn spell(targets: Value, effects: Value) -> Ability {
    let body = Map::from_iter([
        ("targets".to_owned(), targets),
        ("effects".to_owned(), effects),
    ]);
    serde_json::from_value(json!({ "Spell": Value::Object(body) })).expect("a spell")
}

/// A target of the predicates and bounds.
fn target(preds: Value, min: u32, max: u32) -> Value {
    let what = Map::from_iter([("Object".to_owned(), preds)]);
    json!({ "what": Value::Object(what), "bounds": { "min": min, "max": max } })
}

/// A pass over the first target that does the steps at the beginning of the next end step.
fn later(steps: Value) -> Value {
    let delayed = Map::from_iter([
        (
            "when".to_owned(),
            json!({ "StepBegins": { "step": "End" } }),
        ),
        ("effects".to_owned(), steps),
    ]);
    json!({ "RepeatEach": { "over": { "Target": 0 }, "as": "it", "effects": [
        { "DelayedTrigger": Value::Object(delayed) }
    ] } })
}

/// The sacrifice of the object of the pass, as many as it is.
fn sacrificed() -> Value {
    json!([{ "Sacrifice": { "filter": [{ "Is": { "Bound": "it" } }], "count": { "Count": [{ "Is": { "Bound": "it" } }] } } }])
}

/// A pass over the first target in which each deals damage equal to its `stat` to the second target.
fn each_deals(stat: &str) -> Value {
    json!({ "RepeatEach": { "over": { "Target": 0 }, "as": "damager", "effects": [
        { "DealDamage": { "source": { "Bound": "damager" }, "to": { "Target": 1 }, "amount": { "Stat": { "of": { "Bound": "damager" }, "stat": stat } } } }
    ] } })
}

/// Up to two creatures you control and a creature an opponent controls.
fn fighters() -> Value {
    json!([
        target(
            json!([{ "Type": "Creature" }, { "ControlledBy": "You" }]),
            0,
            2
        ),
        target(
            json!([{ "Type": "Creature" }, { "ControlledBy": "Opponents" }]),
            1,
            1
        )
    ])
}

/// Target creature gets +4/+0 until end of turn.
fn pumped() -> Value {
    json!({ "Continuous": { "affected": { "Target": 0 }, "mods": [{ "ModifyPT": { "power": 4, "toughness": 0 } }], "duration": "UntilEndOfTurn" } })
}

#[rstest]
#[case::sacrificed_later(
    spell(json!([target(json!([{ "Type": "Creature" }]), 1, 1)]), json!([pumped(), later(sacrificed())])),
    "Target creature gets +4/+0 until end of turn. Sacrifice it at the beginning of the next end step."
)]
#[case::destroyed_later(
    spell(json!([target(json!([{ "Type": "Creature" }]), 1, 1)]), json!([pumped(), later(json!([{ "Destroy": { "what": { "Bound": "it" } } }]))])),
    "Target creature gets +4/+0 until end of turn. Destroy that creature at the beginning of the next end step."
)]
#[case::each_deals(
    spell(fighters(), json!([each_deals("Power")])),
    "Up to two target creatures you control each deal damage equal to their power to target creature an opponent controls."
)]
#[case::they_each_deal(
    spell(json!([target(json!([{ "Type": "Creature" }, "Untapped", { "ControlledBy": "You" }]), 1, 2), target(json!([{ "Type": "Creature" }, { "ControlledBy": "Opponents" }]), 1, 1)]), json!([{ "Tap": { "what": { "Target": 0 } } }, each_deals("Power")])),
    "Tap one or two target untapped creatures you control. They each deal damage equal to their power to target creature an opponent controls."
)]
fn a_pass_writes(#[case] ability: Ability, #[case] printed: &str) {
    let texts = written_variants(&ability);
    assert!(
        texts.iter().any(|text| text == printed),
        "{printed} not in {texts:#?}"
    );
}

#[rstest]
#[case::a_group_sacrificed(
    spell(json!([target(json!([{ "Type": "Creature" }]), 0, 2)]), json!([pumped(), later(sacrificed())])),
    "Up to two target creatures get +4/+0 until end of turn. Sacrifice it at the beginning of the next end step."
)]
#[case::toughness_for_power(
    spell(fighters(), json!([each_deals("Toughness")])),
    "Up to two target creatures you control each deal damage equal to their power to target creature an opponent controls."
)]
#[case::another_source(
    spell(fighters(), json!([{ "RepeatEach": { "over": { "Target": 0 }, "as": "damager", "effects": [
        { "DealDamage": { "to": { "Target": 1 }, "amount": { "Stat": { "of": { "Bound": "damager" }, "stat": "Power" } } } }
    ] } }])),
    "Up to two target creatures you control each deal damage equal to their power to target creature an opponent controls."
)]
fn a_near_miss_is_not_written(#[case] ability: Ability, #[case] wrong: &str) {
    let texts = written_variants(&ability);
    assert!(
        !texts.iter().any(|text| text == wrong),
        "{wrong} in {texts:#?}"
    );
}
