//! Goal: steps under opposite conditions write as the card says them ("If this spell was bargained, destroy that
//! creature instead.", "If ..., ~ deals 3 damage instead.", "instead destroy that creature. It can't be regenerated."),
//! a returned card is "that permanent", and a wording that drops a rider of the data is never written.
use super::*;
use serde_json::{Value, json};

/// A spell of the one target and steps.
fn spell(target: &Value, effects: &Value) -> Ability {
    serde_json::from_value(json!({ "Spell": { "targets": [target], "effects": effects } }))
        .expect("a spell")
}

/// One target of the predicates.
fn target(preds: &Value) -> Value {
    json!({ "what": { "Object": preds } })
}

/// The steps done if the condition holds.
fn when(condition: &Value, then: &Value) -> Value {
    json!({ "If": { "condition": condition, "then": then } })
}

/// The number of cards in your graveyard, of the kind, compared with `right`.
fn graveyard(kind: &[Value], op: &str, right: i32) -> Value {
    let mut count = kind.to_vec();
    count.extend([json!({ "OwnedBy": "You" }), json!({ "In": "Graveyard" })]);
    json!({ "Compare": { "left": { "Count": count }, "op": op, "right": right } })
}

/// Damage to the one target.
fn damage(amount: i32, unpreventable: bool) -> Value {
    if unpreventable {
        json!({ "DealDamage": { "to": { "Target": 0 }, "amount": amount, "unpreventable": true } })
    } else {
        json!({ "DealDamage": { "to": { "Target": 0 }, "amount": amount } })
    }
}

/// Instants and sorceries.
fn spells() -> Vec<Value> {
    vec![json!({ "AnyOf": [{ "Type": "Instant" }, { "Type": "Sorcery" }] })]
}

/// Opposite steps: `small` below the count, `big` at it or above.
fn threshold(kind: &[Value], count: i32, small: &Value, big: &Value) -> Value {
    json!([
        when(&graveyard(kind, "Lt", count), &json!([small])),
        when(&graveyard(kind, "Ge", count), &json!([big]))
    ])
}

/// Toxic Stench's target and steps, the destruction with `regenerate`.
fn stench(regenerate: bool) -> Ability {
    spell(
        &target(&json!([{ "Type": "Creature" }, { "Not": { "Color": "Black" } }])),
        &threshold(
            &[],
            7,
            &json!({ "Continuous": { "affected": { "Target": 0 }, "mods": [{ "ModifyPT": { "power": -1, "toughness": -1 } }], "duration": "UntilEndOfTurn" } }),
            &json!({ "Destroy": { "what": { "Target": 0 }, "regenerate": regenerate } }),
        ),
    )
}

/// Kellan's Lightblades: 3 damage, or destroy the creature if the additional cost was paid.
fn lightblades() -> Ability {
    spell(
        &target(&json!([{ "Type": "Creature" }, { "AnyOf": ["Attacking", "Blocking"] }])),
        &json!([
            when(
                &json!({ "Not": "AdditionalCostPaid" }),
                &json!([damage(3, false)])
            ),
            when(
                &json!("AdditionalCostPaid"),
                &json!([{ "Destroy": { "what": { "Target": 0 } } }])
            )
        ]),
    )
}

/// Okiba Salvage: a returned card and counters on it under a condition.
fn salvage() -> Ability {
    let controls = |kind: &str| json!({ "Compare": { "left": { "Count": [{ "Type": kind }, { "ControlledBy": "You" }] }, "op": "Ge", "right": 1 } });
    spell(
        &target(
            &json!([{ "AnyOf": [{ "Type": "Creature" }, { "Subtype": "Vehicle" }] }, { "OwnedBy": "You" }, { "In": "Graveyard" }]),
        ),
        &json!([
            { "Move": { "what": { "Target": 0 }, "to": { "Battlefield": {} } } },
            when(
                &json!({ "All": [controls("Artifact"), controls("Enchantment")] }),
                &json!([{ "PutCounters": { "on": { "Target": 0 }, "counter": "+1/+1", "count": 2 } }])
            )
        ]),
    )
}

#[rstest]
#[case::bargained(
    lightblades(),
    "~ deals 3 damage to target attacking or blocking creature. If this spell was bargained, destroy that creature instead."
)]
#[case::damage_instead_after_the_condition(
    spell(&target(&json!([{ "Type": "Creature" }])), &threshold(&spells(), 2, &damage(2, false), &damage(3, false))),
    "~ deals 2 damage to target creature. If there are two or more instant and/or sorcery cards in your graveyard, ~ deals 3 damage instead."
)]
#[case::instead_with_a_rider(
    stench(false),
    "Target nonblack creature gets -1/-1 until end of turn. If there are seven or more cards in your graveyard, instead destroy that creature. It can't be regenerated."
)]
#[case::a_returned_card_is_that_permanent(
    salvage(),
    "Return target creature or Vehicle card from your graveyard to the battlefield. Then put two +1/+1 counters on that permanent if you control an artifact and an enchantment."
)]
fn opposite_steps_write_as_printed(#[case] ability: Ability, #[case] printed: &str) {
    let texts = written_variants(&ability);
    assert!(
        texts.iter().any(|text| text == printed),
        "{printed} not in {texts:#?}"
    );
}

#[rstest]
#[case::the_rider_is_not_dropped(
    stench(false),
    "Target nonblack creature gets -1/-1 until end of turn. If there are seven or more cards in your graveyard, instead destroy that creature."
)]
#[case::no_rider_without_one(
    stench(true),
    "Target nonblack creature gets -1/-1 until end of turn. If there are seven or more cards in your graveyard, instead destroy that creature. It can't be regenerated."
)]
#[case::unpreventable_damage_says_so(
    spell(&json!({ "what": "AnyTarget" }), &threshold(&[], 7, &damage(4, false), &damage(6, true))),
    "~ deals 4 damage to any target. If there are seven or more cards in your graveyard, ~ deals 6 damage instead."
)]
#[case::another_count_is_no_threshold(
    spell(&target(&json!([{ "Type": "Creature" }])), &threshold(&spells(), 3, &damage(2, false), &damage(3, false))),
    "~ deals 2 damage to target creature. If there are two or more instant and/or sorcery cards in your graveyard, ~ deals 3 damage instead."
)]
#[case::a_card_left_in_the_graveyard_is_no_permanent(
    spell(
        &target(&json!([{ "Type": "Creature" }, { "OwnedBy": "You" }, { "In": "Graveyard" }])),
        &json!([{ "Move": { "what": { "Target": 0 }, "to": "Hand" } }, when(&json!("YourTurn"), &json!([{ "Draw": { "count": 1 } }]))])
    ),
    "Return target creature card from your graveyard to your hand. Then put two +1/+1 counters on that permanent if it's your turn."
)]
fn a_near_miss_is_not_written(#[case] ability: Ability, #[case] wrong: &str) {
    let texts = written_variants(&ability);
    assert!(
        !texts.iter().any(|text| text == wrong),
        "{wrong} in {texts:#?}"
    );
}

/// Two conditions of a tapped and an untapped creature are opposite; a step that taps it first keeps them apart.
#[rstest]
#[case::stun_or_tap(json!({ "PutCounters": { "on": { "Target": 0 }, "counter": { "Other": "stun" } } }), true)]
#[case::a_tap_changes_the_condition(json!({ "Tap": { "what": { "Target": 0 } } }), false)]
fn tapped_or_untapped(#[case] first: Value, #[case] merged: bool) {
    let tapped = |pred: &str| json!({ "CountOf": { "subject": { "Target": 0 }, "selector": [{ "Type": "Creature" }, pred], "op": "Ge", "right": 1 } });
    let before: Vec<crate::effect::Effect> =
        serde_json::from_value(json!([when(&tapped("Untapped"), &json!([first]))])).expect("steps");
    let last: crate::effect::Effect = serde_json::from_value(when(
        &tapped("Tapped"),
        &json!([{ "Untap": { "what": { "Target": 0 } } }]),
    ))
    .expect("a step");
    assert_eq!(
        !super::super::gn1jb_steps::gn1jb_merged(&before, &last).is_empty(),
        merged
    );
}
