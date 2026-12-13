//! Goal: the last two steps said of one target are one sentence of two predicates when they open and close alike, several targets are also "each of them", and a different opening or subject is never joined.
use super::*;
use serde_json::{Value, json};

/// A creature target with the bounds.
fn creatures(min: u32, max: u32) -> Value {
    json!({ "what": { "Object": [{ "Type": "Creature" }] }, "bounds": { "min": min, "max": max } })
}

/// A continuous effect on target 0 until `duration`.
fn lasting(mods: &Value, duration: &str) -> Value {
    json!({ "Continuous": { "affected": { "Target": 0 }, "mods": mods, "duration": duration } })
}

/// A spell of the target and steps.
fn spell(target: &Value, effects: &Value) -> Ability {
    serde_json::from_value(json!({ "Spell": { "targets": [target], "effects": effects } }))
        .expect("a spell")
}

#[rstest]
#[case::the_same_duration_closes_both(
    creatures(0, 2),
    json!([
        lasting(&json!([{ "ModifyPT": { "power": 2, "toughness": 0 } }]), "UntilEndOfTurn"),
        lasting(&json!(["AddAllCreatureTypes"]), "UntilEndOfTurn")
    ]),
    "Up to two target creatures each get +2/+0 and gain all creature types until end of turn."
)]
#[case::each_keeps_its_own_duration(
    creatures(0, 2),
    json!([
        lasting(&json!([{ "ModifyPT": { "power": 1, "toughness": 0 } }]), "UntilEndOfTurn"),
        lasting(&json!(["CantBeBlocked"]), "UntilEndOfTurn")
    ]),
    "Up to two target creatures each get +1/+0 until end of turn and can't be blocked this turn."
)]
#[case::an_opening_duration_names_both(
    json!({ "what": { "Object": [{ "Type": "Creature" }, { "ControlledBy": "You" }] } }),
    json!([
        { "PutCounters": { "on": { "Target": 0 }, "counter": "+1/+1" } },
        { "Untap": { "what": { "Target": 0 } } },
        lasting(&json!([{ "ModifyPT": { "power": 1, "toughness": 1 } }]), "UntilEndOfTurn"),
        lasting(&json!([{ "SetCreatureTypes": ["Doctor"] }]), "UntilEndOfTurn")
    ]),
    "Put a +1/+1 counter on target creature you control. Untap it. Until end of turn, it gets +1/+1 and becomes a Doctor."
)]
#[case::several_targets_are_each_of_them(
    creatures(2, 2),
    json!([
        { "Untap": { "what": { "Target": 0 } } },
        lasting(&json!([{ "ModifyPT": { "power": 1, "toughness": 1 } }]), "UntilEndOfTurn")
    ]),
    "Untap two target creatures. Each of them gets +1/+1 until end of turn."
)]
fn the_steps_of_one_target_are_one_sentence(
    #[case] target: Value,
    #[case] effects: Value,
    #[case] printed: &str,
) {
    let texts = written_variants(&spell(&target, &effects));
    assert!(
        texts.iter().any(|text| text == printed),
        "{printed} not in {texts:#?}"
    );
}

/// The cost of a loyalty ability stays in front of the joined sentence.
#[test]
fn a_loyalty_cost_stays_in_front() {
    let ability: Ability = serde_json::from_value(json!({ "Loyalty": {
        "cost": { "Plus": 2 },
        "targets": [creatures(0, 1)],
        "effects": [
            lasting(&json!([{ "ModifyPT": { "power": -2, "toughness": 0 } }]), "UntilYourNextTurn"),
            lasting(&json!([{ "RemoveKeyword": "Flying" }]), "UntilYourNextTurn")
        ]
    } }))
    .expect("a loyalty ability");
    let printed =
        "+2: Until your next turn, up to one target creature gets -2/-0 and loses flying.";
    let texts = written_variants(&ability);
    assert!(
        texts.iter().any(|text| text == printed),
        "{printed} not in {texts:#?}"
    );
}

/// Steps that last for different times, or that one earlier step already worded, are not made one predicate.
#[rstest]
#[case::another_duration(
    json!([
        lasting(&json!([{ "ModifyPT": { "power": 1, "toughness": 1 } }]), "UntilEndOfTurn"),
        lasting(&json!([{ "RemoveKeyword": "Flying" }]), "UntilYourNextTurn")
    ]),
    " and loses flying"
)]
#[case::an_untap_has_no_predicate_of_its_own(
    json!([
        lasting(&json!([{ "ModifyPT": { "power": 1, "toughness": 1 } }]), "UntilEndOfTurn"),
        { "Untap": { "what": { "Target": 0 } } }
    ]),
    " and untaps"
)]
fn unlike_steps_are_not_joined(#[case] effects: Value, #[case] joined: &str) {
    let target = json!({ "what": { "Object": [{ "Type": "Creature" }] } });
    let texts = written_variants(&spell(&target, &effects));
    assert!(
        texts.iter().all(|text| !text.contains(joined)),
        "{joined} in {texts:#?}"
    );
}

/// An artifact or creature is said again as "that permanent", the Oracle's word for either.
#[test]
fn an_artifact_or_creature_is_said_again_as_that_permanent() {
    let target = json!({ "what": { "Object": [{ "AnyOf": [{ "Type": "Artifact" }, { "Type": "Creature" }] }] } });
    let effects = json!([
        { "Continuous": { "affected": { "Target": 0 }, "duration": "UntilEndOfTurn", "mods": [{ "SetController": "You" }] } },
        { "Untap": { "what": { "Target": 0 } } },
        lasting(&json!([{ "AddKeyword": "Haste" }]), "UntilEndOfTurn")
    ]);
    let printed = "Gain control of target artifact or creature until end of turn. Untap that permanent. It gains haste until end of turn.";
    let texts = written_variants(&spell(&target, &effects));
    assert!(
        texts.iter().any(|text| text == printed),
        "{printed} not in {texts:#?}"
    );
}

/// "permanent" names only types that are all permanents.
#[rstest]
#[case::two_types("artifact or creature", Some("permanent"))]
#[case::a_list("artifact, creature, or land", Some("permanent"))]
#[case::plural("artifacts or creatures", Some("permanents"))]
#[case::one_type("creature", None)]
#[case::a_player("creature or player", None)]
#[case::a_spell("creature or spell", None)]
fn permanent_names_only_permanent_types(#[case] noun: &str, #[case] expected: Option<&str>) {
    assert_eq!(super::super::gn1j_compose::gn1j_permanent(noun), expected);
}
