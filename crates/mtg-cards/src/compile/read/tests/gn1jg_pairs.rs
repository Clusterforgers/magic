//! Goal: a source and its one target that one step each does alike write as named together ("Return ~ and another
//! target creature to their owners' hands.", "tap it and up to one target creature ..."), and near misses (other
//! places, a step left out) are never written so.
use super::*;
use serde_json::{Value, json};

/// An activated ability of the cost, the one target and the steps.
fn activated(cost: &Value, target: &Value, effects: &Value) -> Ability {
    serde_json::from_value(
        json!({ "Activated": { "cost": cost, "targets": [target], "effects": effects } }),
    )
    .expect("an activated ability")
}

/// The source's enters trigger of the one target and the steps.
fn enters(target: &Value, effects: &Value) -> Ability {
    serde_json::from_value(json!({ "Triggered": {
        "when": { "ZoneChange": { "what": ["This"], "to": "Battlefield" } },
        "targets": [target],
        "effects": effects
    } }))
    .expect("a trigger")
}

/// One target of the predicates.
fn target(preds: &Value) -> Value {
    json!({ "what": { "Object": preds } })
}

/// Moves of the source to `first` and of the target to `second`.
fn moves(first: &Value, second: &Value) -> Value {
    json!([
        { "Move": { "what": "This", "to": first } },
        { "Move": { "what": { "Target": 0 }, "to": second } }
    ])
}

/// The steps of Dragon Turtle: both tapped, both held tapped through their next untap step; `held` of the source.
fn drag_below(held: bool) -> Value {
    let stays = |what: Value| json!({ "Continuous": { "affected": what, "mods": ["DoesntUntap"], "duration": "NextUntapStep" } });
    let mut steps = vec![
        json!({ "Tap": { "what": "This" } }),
        json!({ "Tap": { "what": { "Target": 0 } } }),
    ];
    if held {
        steps.push(stays(json!("This")));
    }
    steps.push(stays(json!({ "Target": 0 })));
    json!(steps)
}

/// Target creature an opponent controls, up to one.
fn opposing() -> Value {
    json!({ "what": { "Object": [{ "Type": "Creature" }, { "ControlledBy": "Opponents" }] }, "bounds": { "min": 0, "max": 1 } })
}

fn shuffled() -> Value {
    json!({ "Library": { "place": "Shuffled" } })
}

#[rstest]
#[case::to_their_hands(
    activated(&json!(["Tap"]), &target(&json!([{ "Type": "Creature" }, "Other"])), &moves(&json!("Hand"), &json!("Hand"))),
    "{T}: Return ~ and another target creature to their owners' hands."
)]
#[case::shuffled_in(
    activated(&json!([{ "Mana": "{1}{U}" }, "Tap"]), &target(&json!([{ "Type": "Creature" }, { "HasCounter": { "Other": "stun" } }])), &moves(&shuffled(), &shuffled())),
    "{1}{U}, {T}: Shuffle ~ and target creature with a stun counter on it into their owners' libraries."
)]
#[case::on_top_then_shuffled(
    activated(&json!([{ "Mana": "{2}{U}" }, "Tap"]), &target(&json!([{ "Type": "Creature" }])), &moves(&shuffled(), &shuffled())),
    "{2}{U}, {T}: Put ~ and target creature on top of their owners' libraries, then those players shuffle their libraries."
)]
#[case::tapped_and_held(
    enters(&opposing(), &drag_below(true)),
    "When ~ enters, tap it and up to one target creature an opponent controls. They don't untap during their controllers' next untap steps."
)]
fn a_source_and_a_target_write_together(#[case] ability: Ability, #[case] printed: &str) {
    let texts = written_variants(&ability);
    assert!(
        texts.iter().any(|text| text == printed),
        "{printed} not in {texts:#?}"
    );
}

#[rstest]
#[case::other_places(
    activated(&json!(["Tap"]), &target(&json!([{ "Type": "Creature" }, "Other"])), &moves(&json!("Hand"), &shuffled())),
    "{T}: Return ~ and another target creature to their owners' hands."
)]
#[case::the_source_not_held(
    enters(&opposing(), &drag_below(false)),
    "When ~ enters, tap it and up to one target creature an opponent controls. They don't untap during their controllers' next untap steps."
)]
fn a_near_miss_is_not_written(#[case] ability: Ability, #[case] wrong: &str) {
    let texts = written_variants(&ability);
    assert!(
        !texts.iter().any(|text| text == wrong),
        "{wrong} in {texts:#?}"
    );
}
