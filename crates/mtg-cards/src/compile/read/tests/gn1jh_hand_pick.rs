//! Goal: a card chosen from a revealed hand and exiled writes as printed whatever order the hand's predicates come in
//! and whether the exiled card is named for a later step ("If the card's mana value is 1 or less, ..."), and near
//! misses are never written.
use super::*;
use serde_json::{Value, json};

/// Target opponent's hand: revealed, a card of `kind` chosen from it and exiled as `exiled`, then `after`.
fn pick(revealed: &Value, kind: &Value, after: &[Value]) -> Ability {
    let mut chosen = vec![kind.clone()];
    chosen.extend([
        json!({ "In": "Hand" }),
        json!({ "OwnedBy": { "Target": 0 } }),
    ]);
    let mut effects = vec![
        json!({ "Reveal": { "what": { "Each": revealed } } }),
        json!({ "Choose": { "from": { "Each": chosen }, "as": "picked" } }),
        json!({ "Exile": { "what": { "Bound": "picked" }, "as": "exiled" } }),
    ];
    effects.extend(after.iter().cloned());
    serde_json::from_value(
        json!({ "Spell": { "targets": [{ "what": "Opponent" }], "effects": effects } }),
    )
    .expect("a spell")
}

/// The hand of the target opponent, its predicates in the order given.
fn hand(owner_first: bool) -> Value {
    let (owned, kept) = (
        json!({ "OwnedBy": { "Target": 0 } }),
        json!({ "In": "Hand" }),
    );
    if owner_first {
        json!([owned, kept])
    } else {
        json!([kept, owned])
    }
}

fn nonland() -> Value {
    json!({ "Not": { "Type": "Land" } })
}

/// A 1/1 white and black Spirit with flying if the exiled card's mana value is `op` 1.
fn spirit(op: &str) -> Value {
    json!({ "If": {
        "condition": { "Compare": { "left": { "Stat": { "of": { "Bound": "exiled" }, "stat": "ManaValue" } }, "op": op, "right": 1 } },
        "then": [{ "CreateToken": { "token": { "Custom": {
            "name": "Spirit", "colors": ["White", "Black"], "types": ["Creature"], "subtypes": ["Spirit"],
            "power": 1, "toughness": 1, "abilities": [{ "Keyword": "Flying" }]
        } } } }]
    } })
}

const PICKED: &str =
    "Target opponent reveals their hand. You choose a nonland card from it. Exile that card.";

#[rstest]
#[case::the_owner_first(pick(&hand(true), &nonland(), &[]), PICKED.to_owned())]
#[case::the_zone_first(pick(&hand(false), &nonland(), &[]), PICKED.to_owned())]
#[case::the_card_named_again(
    pick(&hand(true), &nonland(), &[spirit("Le")]),
    format!("{PICKED} If the card's mana value is 1 or less, create a 1/1 white and black Spirit creature token with flying.")
)]
fn a_hand_pick_writes_as_printed(#[case] ability: Ability, #[case] printed: String) {
    let texts = written_variants(&ability);
    assert!(texts.contains(&printed), "{printed} not in {texts:#?}");
}

#[rstest]
#[case::another_kind(pick(&hand(true), &json!({ "Type": "Creature" }), &[]), PICKED.to_owned())]
#[case::another_hand(pick(&json!([{ "In": "Hand" }, { "OwnedBy": "You" }]), &nonland(), &[]), PICKED.to_owned())]
#[case::the_other_comparison(
    pick(&hand(true), &nonland(), &[spirit("Ge")]),
    format!("{PICKED} If the card's mana value is 1 or less, create a 1/1 white and black Spirit creature token with flying.")
)]
fn a_near_miss_is_not_written(#[case] ability: Ability, #[case] wrong: String) {
    let texts = written_variants(&ability);
    assert!(!texts.contains(&wrong), "{wrong} in {texts:#?}");
}
