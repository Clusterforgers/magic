//! Goal: a permission to play or cast the cards an earlier step exiled, milled or chose writes after that step with its
//! duration, its verb and its mana ("Exile the top card of each player's library. Until the end of your next turn, you
//! may play those cards, and you may spend mana as though it were mana of any type to cast those spells."), the exile
//! it follows writes when no other writer words it, a target card in a graveyard cast as the first step writes, and near
//! misses (another duration, "play" for "cast", another library, once a turn, a target the exile moved) are never
//! written so.
use super::*;
use serde_json::{Value, json};

/// The ability of the JSON.
fn ability(value: Value) -> Ability {
    serde_json::from_value(value).expect("an ability")
}

/// The JSON object of one key and the fields.
fn object_of(key: &str, fields: Vec<(&str, Value)>) -> Value {
    let body = fields
        .into_iter()
        .map(|(name, value)| (name.to_owned(), value))
        .collect();
    json!({ key: Value::Object(body) })
}

/// A spell of the targets and the steps.
fn spell(targets: Value, effects: Value) -> Ability {
    ability(object_of(
        "Spell",
        vec![("targets", targets), ("effects", effects)],
    ))
}

/// An activated ability of the cost, the targets and the steps.
fn activated(cost: Value, targets: Value, effects: Value) -> Ability {
    ability(object_of(
        "Activated",
        vec![("cost", cost), ("targets", targets), ("effects", effects)],
    ))
}

/// A trigger of the event, the targets and the steps.
fn triggered(when: Value, targets: Value, effects: Value) -> Ability {
    ability(object_of(
        "Triggered",
        vec![("when", when), ("targets", targets), ("effects", effects)],
    ))
}

/// The permission to play or cast the cards bound to `name` from the zone for the duration, with more fields.
fn may(name: &str, zone: &str, duration: &str, more: &Value) -> Value {
    let mut permission = json!({ "from": zone, "only": { "Bound": name } });
    if let (Some(fields), Some(extra)) = (permission.as_object_mut(), more.as_object()) {
        fields.extend(extra.clone());
    }
    json!({ "Rule": { "rule": { "MayCast": permission }, "duration": duration } })
}

/// The exile of the top cards of the player's library, bound to "exiled".
fn exile_top(who: &Value, count: u32) -> Value {
    json!({ "ExileTop": { "who": who, "count": count, "as": "exiled" } })
}

/// "Whenever ~ deals combat damage to a player".
fn combat_damage() -> Value {
    json!({ "DealsDamage": { "source": ["This"], "to": "EachPlayer", "combat": true } })
}

/// "When ~ enters".
fn enters() -> Value {
    json!({ "ZoneChange": { "what": ["This"], "to": "Battlefield" } })
}

#[rstest]
#[case::each_players_library_any_type(
    spell(json!([]), json!([exile_top(&json!("EachPlayer"), 1), may("exiled", "Exile", "UntilEndOfYourNextTurn", &json!({ "play": true, "spend_as": "AnyType" }))])),
    "Exile the top card of each player's library. Until the end of your next turn, you may play those cards, and you may spend mana as though it were mana of any type to cast those spells."
)]
#[case::target_opponent_exiles(
    spell(json!([{ "what": "Opponent" }]), json!([exile_top(&json!({ "Target": 0 }), 2), may("exiled", "Exile", "UntilEndOfTurn", &json!({ "play": true }))])),
    "Target opponent exiles the top two cards of their library. You may play those cards this turn."
)]
#[case::that_players_library_cast(
    triggered(combat_damage(), json!([]), json!([exile_top(&json!("Triggering"), 1), may("exiled", "Exile", "UntilEndOfTurn", &json!({}))])),
    "Whenever ~ deals combat damage to a player, exile the top card of that player's library. You may cast that card this turn."
)]
#[case::creature_spells_from_among(
    spell(json!([]), json!([exile_top(&json!("You"), 3), may("exiled", "Exile", "UntilEndOfTurn", &json!({ "what": [{ "Type": "Creature" }] }))])),
    "Exile the top three cards of your library. You may cast creature spells from among them this turn."
)]
#[case::choose_one_of_them(
    activated(json!("{1}"), json!([]), json!([
        exile_top(&json!("You"), 2),
        { "Choose": { "from": { "Each": [{ "Is": { "Bound": "exiled" } }, { "In": "Exile" }] }, "as": "chosen" } },
        may("chosen", "Exile", "UntilEndOfYourNextTurn", &json!({ "play": true }))
    ])),
    "{1}: Exile the top two cards of your library. Choose one of them. Until the end of your next turn, you may play that card."
)]
#[case::look_then_exile_face_down(
    triggered(combat_damage(), json!([]), json!([
        { "LookAtTop": { "who": "Triggering", "as": "top" } },
        { "ExileHidden": { "what": { "Bound": "top" }, "held": true, "as": "exiled" } },
        may("exiled", "Exile", "Forever", &json!({ "play": true, "spend_as": "AnyType" }))
    ])),
    "Whenever ~ deals combat damage to a player, look at the top card of that player's library, then exile it face down. You may play that card for as long as it remains exiled, and mana of any type can be spent to cast that spell."
)]
#[case::exiled_face_down_looked_at_with_the_permission(
    spell(json!([{ "what": "Opponent" }]), json!([
        { "LookAtTop": { "who": { "Target": 0 }, "count": 2, "as": "top" } },
        { "ExileHidden": { "what": { "Bound": "top" }, "held": true, "as": "exiled" } },
        may("exiled", "Exile", "Forever", &json!({ "play": true }))
    ])),
    "Exile the top two cards of target opponent's library face down. You may look at and play those cards for as long as they remain exiled."
)]
#[case::look_choose_exile_rest_on_the_bottom(
    triggered(enters(), json!([{ "what": "Opponent" }]), json!([
        { "LookAtTop": { "who": { "Target": 0 }, "count": 4, "as": "top" } },
        { "Choose": { "from": { "Each": [{ "In": "Library" }, { "Is": { "Bound": "top" } }] }, "as": "kept" } },
        { "ExileHidden": { "what": { "Bound": "kept" }, "held": true, "as": "exiled" } },
        { "Move": { "what": { "Bound": "top" }, "to": { "Library": { "place": "Bottom", "order": "Random" } } } },
        may("exiled", "Exile", "Forever", &json!({ "what": [{ "Not": { "Type": "Land" } }], "spend_as": "AnyType" }))
    ])),
    "When ~ enters, look at the top four cards of target opponent's library, exile one of them face down, then put the rest on the bottom of that library in a random order. You may cast that card for as long as it remains exiled, and mana of any type can be spent to cast that spell."
)]
#[case::hand_exiled_and_drawn(
    spell(json!([]), json!([
        { "Exile": { "what": { "Each": [{ "OwnedBy": "You" }, { "In": "Hand" }] }, "as": "exiled" } },
        { "Draw": { "count": { "Bound": "exiled~moved" } } },
        may("exiled", "Exile", "UntilEndOfYourNextTurn", &json!({ "play": true }))
    ])),
    "Exile all the cards from your hand, then draw that many cards. Until the end of your next turn, you may play cards exiled this way."
)]
#[case::free_until_end_of_turn(
    spell(json!([]), json!([exile_top(&json!("You"), 1), may("exiled", "Exile", "UntilEndOfTurn", &json!({ "free": true }))])),
    "Exile the top card of your library. You may cast that card this turn without paying its mana cost."
)]
#[case::one_of_those_cards(
    spell(json!([]), json!([exile_top(&json!("You"), 2), may("exiled", "Exile", "UntilEndOfTurn", &json!({ "play": true, "limit": 1 }))])),
    "Exile the top two cards of your library. Until end of turn, you may play one of those cards."
)]
#[case::graveyard_target_first(
    activated(json!(["Tap"]), json!([{ "what": { "Object": [{ "Type": "Artifact" }, { "OwnedBy": "You" }, { "In": "Graveyard" }] } }]), json!([
        { "Rule": { "rule": { "MayCast": { "what": [{ "Not": { "Type": "Land" } }], "from": "Graveyard", "only": { "Target": 0 } } }, "duration": "UntilEndOfTurn" } }
    ])),
    "{T}: Choose target artifact card in your graveyard. You may cast that card this turn."
)]
fn a_permission_writes(#[case] ability: Ability, #[case] printed: &str) {
    let texts = written_variants(&ability);
    assert!(
        texts.iter().any(|text| text == printed),
        "{printed} not in {texts:#?}"
    );
}

#[rstest]
#[case::this_turn_for_until_your_next_turn(
    spell(json!([]), json!([exile_top(&json!("You"), 1), may("exiled", "Exile", "UntilEndOfTurn", &json!({ "play": true }))])),
    "Exile the top card of your library. Until the end of your next turn, you may play that card."
)]
#[case::play_for_cast(
    spell(json!([]), json!([exile_top(&json!("You"), 1), may("exiled", "Exile", "UntilEndOfTurn", &json!({}))])),
    "Exile the top card of your library. You may play that card this turn."
)]
#[case::another_library(
    spell(json!([]), json!([exile_top(&json!("You"), 1), may("exiled", "Exile", "UntilEndOfTurn", &json!({ "play": true }))])),
    "Exile the top card of each opponent's library. You may play that card this turn."
)]
#[case::once_a_turn_is_not_one_of_them(
    spell(json!([]), json!([exile_top(&json!("You"), 2), may("exiled", "Exile", "UntilEndOfTurn", &json!({ "play": true, "once": true }))])),
    "Exile the top two cards of your library. Until end of turn, you may play one of those cards."
)]
#[case::a_target_the_exile_moved(
    spell(json!([{ "what": { "Object": [{ "In": "Graveyard" }] } }]), json!([
        { "Exile": { "what": { "Target": 0 } } },
        { "Rule": { "rule": { "MayCast": { "from": "Exile", "only": { "Target": 0 } } }, "duration": "UntilEndOfTurn" } }
    ])),
    "Exile target card from a graveyard. You may cast that card this turn."
)]
#[case::remains_exiled_from_a_graveyard(
    spell(json!([]), json!([
        { "Mill": { "count": 1, "as": "milled" } },
        may("milled", "Graveyard", "Forever", &json!({}))
    ])),
    "Mill a card. You may cast that card for as long as it remains exiled."
)]
#[case::a_choice_of_many(
    activated(json!("{1}"), json!([]), json!([
        exile_top(&json!("You"), 3),
        { "Choose": { "from": { "Each": [{ "Is": { "Bound": "exiled" } }, { "In": "Exile" }] }, "count": { "min": 2, "max": 2 }, "as": "chosen" } },
        may("chosen", "Exile", "UntilEndOfTurn", &json!({ "play": true }))
    ])),
    "{1}: Exile the top three cards of your library. Choose one of them. You may play that card this turn."
)]
fn a_near_miss_is_not_written(#[case] ability: Ability, #[case] wrong: &str) {
    let texts = written_variants(&ability);
    assert!(
        !texts.iter().any(|text| text == wrong),
        "{wrong} in {texts:#?}"
    );
}
