//! Goal: statics that set colors, delayed triggers, shields for the turn, counts a condition picks, deaths counted this
//! turn and cards returned with counters write as printed ("All creatures are black.", "Take an extra turn after this
//! one. At the beginning of that turn's end step, you lose the game.", "Prevent the next 1 combat damage that would be
//! dealt to you this turn.", "Draw two cards. If you control a Jace planeswalker, draw three cards instead."), and near
//! misses (another color, this turn's end step, a replacement said as a prevention, all damage for the next time,
//! another count, the condition's numbers swapped, a creature type without "creature", an artifact creature named
//! "that artifact", one of two shields, a group of targets a stand-in names by ~) are never written so. A color is never
//! said as a part that a join adds to the other changes of a land made a creature.
use super::*;
use serde_json::{Value, json};

/// The ability of the JSON.
fn ability(value: Value) -> Ability {
    serde_json::from_value(value).expect("an ability")
}

/// A spell of the targets and the steps.
fn spell(targets: &Value, effects: &Value) -> Ability {
    ability(json!({ "Spell": { "targets": targets, "effects": effects } }))
}

/// An activated ability of the cost, the targets and the steps.
fn activated(cost: &Value, targets: &Value, effects: &Value) -> Ability {
    ability(json!({ "Activated": { "cost": cost, "targets": targets, "effects": effects } }))
}

/// A shield of the event and the replacement until end of turn.
fn shield(when: &Value, by: &Value) -> Value {
    json!({ "Shield": { "when": when, "by": by, "duration": "UntilEndOfTurn" } })
}

/// The target creature.
fn creature() -> Value {
    json!([{ "what": { "Object": [{ "Type": "Creature" }] } }])
}

/// Draws as many cards as the condition picks: `then` while you control a Jace planeswalker, else `otherwise`.
fn jace_draw(then: u32, otherwise: u32) -> Ability {
    let jace = json!({ "Compare": {
        "left": { "Count": [{ "Type": "Planeswalker" }, { "Subtype": "Jace" }, { "ControlledBy": "You" }] },
        "op": "Ge",
        "right": 1
    } });
    spell(
        &json!([]),
        &json!([{ "Draw": { "count": { "When": { "condition": jace, "then": then, "otherwise": otherwise } } } }]),
    )
}

/// An extra turn and the loss of the game at the end step: of that turn (nested in its upkeep) or of this one.
fn extra_turn(nested: bool) -> Ability {
    let lose = json!({ "DelayedTrigger": { "when": { "StepBegins": { "step": "End" } }, "this_turn": true, "effects": [{ "LoseGame": {} }] } });
    let later = if nested {
        json!({ "DelayedTrigger": { "when": { "StepBegins": { "step": "Upkeep" } }, "effects": [lose] } })
    } else {
        lose
    };
    spell(&json!([]), &json!([{ "ExtraTurn": {} }, later]))
}

/// The exile of target creature and its return at the next end step with these counters.
fn exile_and_return(counters: &Value) -> Ability {
    spell(
        &creature(),
        &json!([
            { "Exile": { "what": { "Target": 0 }, "as": "exiled" } },
            { "DelayedTrigger": { "when": { "StepBegins": { "step": "End" } }, "effects": [
                { "Move": { "what": { "Bound": "exiled" }, "to": { "Battlefield": { "counters": counters } } } }
            ] } }
        ]),
    )
}

/// Puts one +1/+1 counter on target creature, or three if a creature died this turn.
fn morbid_counters() -> Ability {
    let died = json!({ "Compare": { "left": { "Tallied": { "who": "EachPlayer", "what": "CreaturesDied" } }, "op": "Ge", "right": 1 } });
    spell(
        &creature(),
        &json!([{ "PutCounters": { "on": { "Target": 0 }, "counter": "+1/+1", "count": { "When": { "condition": died, "then": 3, "otherwise": 1 } } } }]),
    )
}

/// Draws a card when the target of the kind dies this turn.
fn draw_when_target_dies(kind: &Value) -> Ability {
    spell(
        &json!([{ "what": { "Object": kind } }]),
        &json!([{ "DelayedTrigger": {
            "when": { "ZoneChange": { "what": [{ "Is": { "Target": 0 } }], "from": "Battlefield", "to": "Graveyard" } },
            "this_turn": true,
            "effects": [{ "Draw": {} }]
        } }]),
    )
}

/// A spell that draws a card for each death of the kind this turn.
fn draw_per_death(filter: &Value) -> Ability {
    spell(
        &json!([]),
        &json!([{ "Draw": { "count": { "Tally": { "event": "Died", "who": "EachPlayer", "filter": filter } } } }]),
    )
}

#[rstest]
#[case::all_creatures_black(
    ability(json!({ "Static": { "affected": { "Each": [{ "Type": "Creature" }] }, "mods": [{ "SetColors": ["Black"] }] } })),
    "All creatures are black."
)]
#[case::each_nonland_permanent_all_colors(
    ability(json!({ "Static": { "affected": { "Each": [{ "Not": { "Type": "Land" } }, { "ControlledBy": "You" }] }, "mods": [{ "SetColors": ["White", "Blue", "Black", "Red", "Green"] }] } })),
    "Each nonland permanent you control is all colors."
)]
#[case::enchanted_creature_gets_and_is(
    ability(json!({ "Static": { "affected": "Attached", "mods": [{ "ModifyPT": { "power": 3, "toughness": -1 } }, { "SetColors": ["Black"] }] } })),
    "Enchanted creature gets +3/-1 and is black."
)]
#[case::goblins_black_zombies(
    ability(json!({ "Static": { "affected": { "Each": [{ "Subtype": "Goblin" }] }, "mods": [{ "SetColors": ["Black"] }, { "AddSubtype": "Zombie" }] } })),
    "All Goblins are black and are Zombies in addition to their other creature types."
)]
#[case::animated_land_still_a_land(
    ability(json!({ "Static": { "affected": "Attached", "mods": [{ "SetPT": { "power": 4, "toughness": 2 } }, { "AddKeyword": "Trample" }, { "SetColors": ["Red"] }, { "AddType": "Creature" }, { "AddSubtype": "Beast" }], "condition": { "Matches": { "subject": "Attached", "selector": [{ "Type": "Land" }] } } } })),
    "Enchanted creature is a 4/2 red Beast creature with trample. It's still a land."
)]
#[case::sacrifice_itself_later(
    ability(json!({ "Activated": { "cost": "{R}", "effects": [
        { "Continuous": { "affected": "This", "mods": [{ "ModifyPT": { "power": 1, "toughness": 0 } }], "duration": "UntilEndOfTurn" } },
        { "DelayedTrigger": { "when": { "StepBegins": { "step": "End" } }, "effects": [{ "Sacrifice": { "filter": [{ "Is": "This" }], "count": { "Count": [{ "Is": "This" }] } } }] } }
    ] } })),
    "{R}: ~ gets +1/+0 until end of turn. Sacrifice ~ at the beginning of the next end step."
)]
#[case::extra_turn_then_lose(
    extra_turn(true),
    "Take an extra turn after this one. At the beginning of that turn's end step, you lose the game."
)]
#[case::target_dies_this_turn(
    spell(&creature(), &json!([{ "DelayedTrigger": {
        "when": { "ZoneChange": { "what": [{ "Is": { "Target": 0 } }], "from": "Battlefield", "to": "Graveyard" } },
        "this_turn": true,
        "effects": [{ "Move": { "what": "Triggering", "to": { "Battlefield": {} } } }]
    } }])),
    "When target creature dies this turn, return that card to the battlefield under its owner's control."
)]
#[case::double_damage_to_an_opponent(
    activated(&json!([{ "Mana": "{3}{R}" }, "Tap"]), &json!([]), &json!([shield(&json!({ "Damage": { "to": "Opponents", "source": [{ "ControlledBy": "You" }] } }), &json!({ "Multiply": 2 }))])),
    "{3}{R}, {T}: If a source you control would deal damage to an opponent this turn, it deals double that damage to that player instead."
)]
#[case::next_combat_damage_to_you_prevented(
    activated(&json!("{1}{W}"), &json!([]), &json!([shield(&json!({ "Damage": { "to": "You", "combat": true } }), &json!({ "PreventUpTo": 1 }))])),
    "{1}{W}: Prevent the next 1 combat damage that would be dealt to you this turn."
)]
#[case::next_damage_dealt_to_another_target(
    activated(&json!(["Tap"]), &json!([
        { "what": { "Object": [{ "Type": "Creature" }, { "ControlledBy": "You" }] } },
        { "what": { "Another": { "what": { "Object": [{ "Type": "Creature" }] }, "earlier": [0] } } }
    ]), &json!([shield(&json!({ "Damage": { "to": { "Target": 0 } } }), &json!({ "RedirectUpTo": { "most": 3, "to": { "Target": 1 } } }))])),
    "{T}: The next 3 damage that would be dealt to target creature you control this turn is dealt to another target creature instead."
)]
#[case::all_damage_by_target_dealt_to_itself(
    activated(&json!([{ "Mana": "{B}" }, "Tap"]), &json!([{ "what": { "Object": [{ "Type": "Creature" }, "Attacking"] } }]), &json!([
        shield(&json!({ "Damage": { "to": "You", "source": [{ "Is": { "Target": 0 } }] } }), &json!({ "Redirect": { "to": "This" } }))
    ])),
    "{B}, {T}: All damage that would be dealt to you this turn by target attacking creature is dealt to ~ instead."
)]
#[case::next_time_dealt_to_target_instead(
    activated(&json!("{0}"), &creature(), &json!([
        shield(&json!({ "Damage": { "to": "Opponents", "source": ["This"], "combat": true } }), &json!({ "Redirect": { "to": { "Target": 0 }, "next": true } }))
    ])),
    "{0}: The next time ~ would deal combat damage to an opponent this turn, it deals that damage to target creature instead."
)]
#[case::prevented_and_life_gained(
    spell(&creature(), &json!([shield(&json!({ "Damage": { "source": [{ "Is": { "Target": 0 } }] } }), &json!({ "PreventNextAnd": [{ "GainLife": { "amount": "Triggering" } }] }))])),
    "The next time target creature would deal damage this turn, prevent that damage. You gain life equal to the damage prevented this way."
)]
#[case::all_combat_damage_prevented(
    spell(&json!([]), &json!([shield(&json!({ "Damage": { "combat": true } }), &json!("Prevent"))])),
    "Prevent all combat damage that would be dealt this turn."
)]
#[case::uncast_creature_exiled_instead(
    activated(&json!(["SacrificeSelf"]), &json!([]), &json!([shield(
        &json!({ "ZoneChange": { "what": [{ "Type": "Creature" }, { "Not": "Token" }, { "Not": { "WasCast": {} } }], "to": "Battlefield" } }),
        &json!({ "MoveTo": "Exile" })
    )])),
    "Sacrifice ~: Until end of turn, if a nontoken creature would enter and it wasn't cast, exile it instead."
)]
#[case::more_cards_instead(
    jace_draw(3, 2),
    "Draw two cards. If you control a Jace planeswalker, draw three cards instead."
)]
#[case::more_counters_instead_if(
    morbid_counters(),
    "Put a +1/+1 counter on target creature. Put three +1/+1 counters on that creature instead if a creature died this turn."
)]
#[case::artifact_creature_named_back(
    draw_when_target_dies(&json!([{ "Type": "Artifact" }, { "Type": "Creature" }])),
    "Choose target artifact creature. When that creature dies this turn, draw a card."
)]
#[case::either_card_with_its_article(
    ability(json!({ "Triggered": { "when": { "ZoneChange": { "what": ["This"], "to": "Battlefield" } }, "effects": [
        { "Search": { "filter": [{ "AnyOf": [{ "Not": { "AnyOf": [{ "Not": { "Type": "Land" } }, { "Not": { "Supertype": "Basic" } }] } }, { "Subtype": "Desert" }] }], "reveal": true, "as": "found" } },
        { "Move": { "what": { "Bound": "found" }, "to": "Hand" } },
        { "Shuffle": {} }
    ] } })),
    "When ~ enters, search your library for a basic land card or a Desert card, reveal it, put it into your hand, then shuffle."
)]
#[case::creatures_died_this_turn(draw_per_death(&json!([{ "Type": "Creature" }])), "Draw a card for each creature that died this turn.")]
#[case::returned_with_a_counter(
    exile_and_return(&json!([["+1/+1", 1]])),
    "Exile target creature. At the beginning of the next end step, return that card to the battlefield under its owner's control with a +1/+1 counter on it."
)]
fn an_ef1_shape_writes(#[case] ability: Ability, #[case] printed: &str) {
    let texts = written_variants(&ability);
    assert!(
        texts.iter().any(|text| text == printed),
        "{printed} not in {texts:#?}"
    );
}

#[rstest]
#[case::another_color(
    ability(json!({ "Static": { "affected": { "Each": [{ "Type": "Creature" }] }, "mods": [{ "SetColors": ["Black"] }] } })),
    "All creatures are white."
)]
#[case::this_turns_end_step(
    extra_turn(false),
    "Take an extra turn after this one. At the beginning of that turn's end step, you lose the game."
)]
#[case::a_replacement_is_no_prevention(
    spell(&creature(), &json!([shield(&json!({ "Damage": { "source": [{ "Is": { "Target": 0 } }] } }), &json!({ "InsteadNext": [{ "GainLife": { "amount": "Triggering" } }] }))])),
    "The next time target creature would deal damage this turn, prevent that damage. You gain life equal to the damage prevented this way."
)]
#[case::the_next_time_is_not_all_damage(
    activated(&json!("{0}"), &creature(), &json!([
        shield(&json!({ "Damage": { "to": "You" } }), &json!({ "Redirect": { "to": { "Target": 0 }, "next": true } }))
    ])),
    "{0}: All damage that would be dealt to you this turn is dealt to target creature instead."
)]
#[case::damage_dealt_anew_is_not_redirected(
    spell(&creature(), &json!([shield(&json!({ "Damage": { "to": { "Target": 0 } } }), &json!({ "Instead": [{ "DealDamage": { "source": "Dealer", "to": "You", "amount": "Triggering" } }] }))])),
    "All damage that would be dealt to target creature this turn is dealt to you instead."
)]
#[case::another_count_prevented(
    activated(&json!("{1}{W}"), &json!([]), &json!([shield(&json!({ "Damage": { "to": "You", "combat": true } }), &json!({ "PreventUpTo": 2 }))])),
    "{1}{W}: Prevent the next 1 combat damage that would be dealt to you this turn."
)]
#[case::artifact_creature_named_by_its_first_type(
    draw_when_target_dies(&json!([{ "Type": "Artifact" }, { "Type": "Creature" }])),
    "Choose target artifact creature. When that artifact dies this turn, draw a card."
)]
#[case::two_shields_said_apart(
    spell(&json!([]), &json!([
        shield(&json!({ "Damage": { "to": "Opponents", "source": [{ "ControlledBy": "You" }] } }), &json!({ "Multiply": 2 })),
        shield(&json!({ "Damage": { "to": { "Each": [{ "Type": "Battle" }] }, "source": [{ "ControlledBy": "You" }] } }), &json!({ "Multiply": 2 }))
    ])),
    "If a source you control would deal damage to an opponent this turn, it deals double that damage to that player instead."
)]
#[case::numbers_swapped(
    jace_draw(2, 3),
    "Draw two cards. If you control a Jace planeswalker, draw three cards instead."
)]
#[case::a_noncreature_type_alone(draw_per_death(&json!([{ "Subtype": "Equipment" }])), "Draw a card for each Equipment that died this turn.")]
#[case::a_group_stood_for_by_this(
    spell(&json!([]), &json!([{ "Sacrifice": { "filter": ["This"], "count": { "Count": ["This"] } } }])),
    "Sacrifice ~."
)]
#[case::two_counters(
    exile_and_return(&json!([["+1/+1", 2]])),
    "Exile target creature. At the beginning of the next end step, return that card to the battlefield under its owner's control with a +1/+1 counter on it."
)]
fn an_ef1_near_miss_is_not_written(#[case] ability: Ability, #[case] wrong: &str) {
    let texts = written_variants(&ability);
    assert!(
        !texts.iter().any(|text| text == wrong),
        "{wrong} in {texts:#?}"
    );
}

/// The static of Life and Limb with the changes in this order: all Forests and all Saprolings are 1/1 green Saproling
/// creatures and Forest lands in addition to their other types.
fn saproling_forests(mods: &Value) -> Ability {
    ability(json!({ "Static": {
        "affected": { "Each": [{ "AnyOf": [{ "Subtype": "Forest" }, { "Subtype": "Saproling" }] }] },
        "mods": mods
    } }))
}

#[rstest]
#[case::in_the_data_order(saproling_forests(&json!([
    { "AddType": "Creature" }, { "AddType": "Land" }, { "AddSubtype": "Saproling" }, { "AddSubtype": "Forest" },
    { "SetColors": ["Green"] }, { "SetPT": { "power": 1, "toughness": 1 } }
])))]
#[case::size_and_color_first(saproling_forests(&json!([
    { "SetPT": { "power": 1, "toughness": 1 } }, { "SetColors": ["Green"] }, { "AddSubtype": "Saproling" },
    { "AddSubtype": "Forest" }, { "AddType": "Creature" }, { "AddType": "Land" }
])))]
fn a_color_is_no_part_of_a_joined_wording(#[case] ability: Ability) {
    let texts = written_variants(&ability);
    assert!(
        !texts
            .iter()
            .any(|text| text.contains("and is green") || text.contains("is green and")),
        "{texts:#?}"
    );
}
