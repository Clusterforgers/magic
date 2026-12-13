//! Goal: a conditional last step joins the steps before it as the card says it ("If that creature is a Bear, ...", "...
//! if it's a creature.", "Then if ...", "If an opponent controls that creature, ...", "If it isn't a creature, ..."), two
//! steps under opposite conditions are one step replaced ("... instead"), and near misses are never written.
use super::*;
use serde_json::{Value, json};

/// A spell of the one target and steps.
fn spell(target: &Value, effects: &Value) -> Ability {
    serde_json::from_value(json!({ "Spell": { "targets": [target], "effects": effects } }))
        .expect("a spell")
}

/// One target of the predicates.
fn target(preds: &Value) -> Value {
    json!({ "what": { "Object": preds }, "bounds": { "min": 1, "max": 1 } })
}

/// Target creature or planeswalker an opponent controls.
fn smitten() -> Value {
    target(
        &json!([{ "AnyOf": [{ "Type": "Creature" }, { "Type": "Planeswalker" }] }, { "ControlledBy": "Opponents" }]),
    )
}

/// Whether the one target is of the kind (`held`) or not.
fn kind(selector: &Value, held: bool) -> Value {
    let (op, right) = if held { ("Ge", 1) } else { ("Eq", 0) };
    json!({ "CountOf": { "subject": { "Target": 0 }, "selector": selector, "op": op, "right": right } })
}

/// The steps done if the condition holds.
fn when(condition: &Value, then: &Value) -> Value {
    json!({ "If": { "condition": condition, "then": then } })
}

/// A counter of the kind on the target.
fn counter(kind: &Value) -> Value {
    json!({ "PutCounters": { "on": { "Target": 0 }, "counter": kind } })
}

/// The target gains the keyword until end of turn.
fn gains(keyword: &str) -> Value {
    json!({ "Continuous": { "affected": { "Target": 0 }, "mods": [{ "AddKeyword": keyword }], "duration": "UntilEndOfTurn" } })
}

#[rstest]
#[case::a_subtype_of_that_creature(
    target(&json!([{ "Type": "Creature" }, "Other", { "ControlledBy": "You" }])),
    json!([{ "Untap": { "what": { "Target": 0 } } }, when(&kind(&json!([{ "Subtype": "Bear" }]), true), &json!([counter(&json!("+1/+1"))]))]),
    "Untap another target creature you control. If that creature is a Bear, put a +1/+1 counter on it."
)]
#[case::the_condition_after_the_step(
    target(&json!([{ "ControlledBy": "You" }])),
    json!([gains("Hexproof"), when(&kind(&json!([{ "Type": "Creature" }]), true), &json!([counter(&json!("+1/+1"))]))]),
    "Target permanent you control gains hexproof until end of turn. Put a +1/+1 counter on it if it's a creature."
)]
#[case::then_opens_the_last_step(
    target(&json!([{ "Type": "Creature" }, { "Crewed": "This" }])),
    json!([counter(&json!("+1/+1")), when(&kind(&json!([{ "Subtype": "Turtle" }]), true), &json!([{ "MultiplyCounters": { "on": { "Target": 0 }, "counter": "+1/+1" } }]))]),
    "Put a +1/+1 counter on target creature that crewed it this turn. Then if that creature is a Turtle, double the number of +1/+1 counters on it."
)]
#[case::who_controls_it(
    target(&json!([{ "Type": "Creature" }])),
    json!([{ "Tap": { "what": { "Target": 0 } } }, when(&kind(&json!([{ "Type": "Creature" }, { "ControlledBy": "Opponents" }]), true), &json!([counter(&json!({ "Other": "stun" }))]))]),
    "Tap target creature. If an opponent controls that creature, put a stun counter on it."
)]
#[case::one_step_replaced_by_its_opposite(
    smitten(),
    json!([
        when(&kind(&json!([{ "Color": "Black" }]), false), &json!([{ "PhaseOut": { "what": { "Target": 0 } } }])),
        when(&kind(&json!([{ "Color": "Black" }]), true), &json!([{ "Exile": { "what": { "Target": 0 } } }]))
    ]),
    "Target creature or planeswalker an opponent controls phases out. If that permanent is black, exile it instead."
)]
#[case::colors_in_the_order_of_the_wheel(
    smitten(),
    json!([
        when(&kind(&json!([{ "AnyOf": [{ "Color": "Red" }, { "Color": "Black" }] }]), false), &json!([{ "PhaseOut": { "what": { "Target": 0 } } }])),
        when(&kind(&json!([{ "AnyOf": [{ "Color": "Red" }, { "Color": "Black" }] }]), true), &json!([{ "Exile": { "what": { "Target": 0 } } }]))
    ]),
    "Target creature or planeswalker an opponent controls phases out. If it's black or red, exile it instead."
)]
fn a_conditional_last_step_joins(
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

#[rstest]
#[case::a_permanent_is_no_card(
    target(&json!([{ "ControlledBy": "You" }])),
    json!([gains("Hexproof"), when(&kind(&json!([{ "Type": "Creature" }]), true), &json!([counter(&json!("+1/+1"))]))]),
    "Target permanent you control gains hexproof until end of turn. If it's a creature card, put a +1/+1 counter on it."
)]
#[case::conditions_that_are_not_opposite_replace_nothing(
    smitten(),
    json!([
        when(&kind(&json!([{ "Color": "Black" }]), true), &json!([{ "PhaseOut": { "what": { "Target": 0 } } }])),
        when(&kind(&json!([{ "Color": "Black" }]), true), &json!([{ "Exile": { "what": { "Target": 0 } } }]))
    ]),
    "Target creature or planeswalker an opponent controls phases out. If that permanent is black, exile it instead."
)]
#[case::another_kind_replaces_nothing(
    smitten(),
    json!([
        when(&kind(&json!([{ "Color": "Black" }]), false), &json!([{ "PhaseOut": { "what": { "Target": 0 } } }])),
        when(&kind(&json!([{ "Color": "Red" }]), true), &json!([{ "Exile": { "what": { "Target": 0 } } }]))
    ]),
    "Target creature or planeswalker an opponent controls phases out. If that permanent is red, exile it instead."
)]
fn a_near_miss_is_not_written(#[case] target: Value, #[case] effects: Value, #[case] wrong: &str) {
    let texts = written_variants(&spell(&target, &effects));
    assert!(
        !texts.iter().any(|text| text == wrong),
        "{wrong} in {texts:#?}"
    );
}

#[rstest]
#[case("red or green", Some("red or green"))]
#[case("green or red card", Some("red or green"))]
#[case("red or black permanent", Some("black or red"))]
#[case("white, green, or blue permanent", Some("white, blue, or green"))]
#[case("red creature", None)]
#[case("artifact", None)]
fn colors_follow_the_wheel(#[case] phrase: &str, #[case] colors: Option<&str>) {
    assert_eq!(
        super::super::gn1jb_steps::gn1jb_colors(phrase).as_deref(),
        colors
    );
}

/// Whether you control a Mount (`op` 1).
fn mounts(op: &str) -> Value {
    json!({ "Compare": { "left": { "Count": [{ "Subtype": "Mount" }, { "ControlledBy": "You" }] }, "op": op, "right": 1 } })
}

#[rstest]
#[case::that_card_instead_if(
    "Return target permanent card with mana value 3 or less from your graveyard to your hand. Return that card to the battlefield instead if you control a Mount."
)]
#[case::that_permanent_card(
    "Return target permanent card with mana value 3 or less from your graveyard to your hand. If you control a Mount, return that permanent card to the battlefield instead."
)]
fn a_target_card_is_that_card(#[case] printed: &str) {
    let card = target(&json!([
        { "OwnedBy": "You" },
        { "Compare": { "stat": "ManaValue", "op": "Le", "to": 3 } },
        { "AnyOf": [{ "Type": "Artifact" }, { "Type": "Battle" }, { "Type": "Creature" }, { "Type": "Enchantment" }, { "Type": "Land" }, { "Type": "Planeswalker" }] },
        { "In": "Graveyard" }
    ]));
    let effects = json!([
        when(
            &mounts("Lt"),
            &json!([{ "Move": { "what": { "Target": 0 }, "to": "Hand" } }])
        ),
        when(
            &mounts("Ge"),
            &json!([{ "Move": { "what": { "Target": 0 }, "to": { "Battlefield": {} } } }])
        )
    ]);
    let texts = written_variants(&spell(&card, &effects));
    assert!(
        texts.iter().any(|text| text == printed),
        "{printed} not in {texts:#?}"
    );
}

/// Two last steps under conditions that are not opposite are left to a writer of both conditions (gn1jf): the
/// composition words neither.
#[test]
fn two_conditions_are_left_alone() {
    let effects = json!([
        gains("Hexproof"),
        when(
            &kind(&json!([{ "Type": "Creature" }]), true),
            &json!([counter(&json!("+1/+1"))])
        ),
        when(
            &kind(&json!([{ "Type": "Planeswalker" }]), true),
            &json!([counter(&json!("loyalty"))])
        )
    ]);
    let texts = written_variants(&spell(
        &target(&json!([{ "ControlledBy": "You" }])),
        &effects,
    ));
    assert!(
        !texts.iter().any(|text| text.contains("a planeswalker")),
        "{texts:#?}"
    );
}
