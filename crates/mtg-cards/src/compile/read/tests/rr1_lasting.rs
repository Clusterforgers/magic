//! Goal: a rule a resolving spell or ability sets for a while writes as its static ability with the duration ("Your
//! opponents can't cast spells this turn.", "Until your next turn, target player can't cast noncreature spells."), forced
//! combat, "can't be regenerated this turn", the next spell's benefit, a player's protection and detain write in words
//! of their own, and near misses (another duration, half of detain, a creature as a player) are never written so.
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

/// A rule for the duration.
fn rule(rule: Value, duration: &str) -> Value {
    object_of("Rule", vec![("rule", rule), ("duration", json!(duration))])
}

/// One target of the predicates.
fn object(preds: Value) -> Value {
    object_of("what", vec![("Object", preds)])
}

/// "Whenever ~ attacks".
fn attacks() -> Value {
    json!({ "Attacks": { "what": ["This"] } })
}

/// "When ~ enters".
fn enters() -> Value {
    json!({ "ZoneChange": { "what": ["This"], "to": "Battlefield" } })
}

/// The players can't cast spells but those the filter keeps out.
fn cant_cast(who: Value, filter: Value) -> Value {
    let action = object_of("Cast", vec![("filter", filter)]);
    object_of("Cant", vec![("who", who), ("action", action)])
}

/// The two steps of detaining the permanents for the duration, both halves or only the combat half.
fn detain(what: Value, duration: &str, whole: bool) -> Value {
    // A group is bound first: the permanents detained are those and no later ones (CR 611.2c, 701.35a).
    let group = what.get("Each").is_some().then(|| what.clone());
    let what = if group.is_some() {
        json!({ "Bound": "those" })
    } else {
        what
    };
    let held = vec![
        ("affected", what.clone()),
        ("mods", json!(["CantAttack", "CantBlock"])),
        ("duration", json!(duration)),
    ];
    let mut steps: Vec<Value> = group
        .map(|group| json!({ "Bind": { "what": group, "as": "those" } }))
        .into_iter()
        .collect();
    steps.push(object_of("Continuous", held));
    if whole {
        let action = json!({ "ActivateKind": { "kind": "Every" } });
        steps.push(rule(
            object_of("Cant", vec![("who", what), ("action", action)]),
            duration,
        ));
    }
    Value::Array(steps)
}

/// The next spell of the kind gets the benefit this turn.
fn next_spell(what: Value, benefit: Value) -> Value {
    rule(
        object_of("NextSpell", vec![("what", what), ("benefit", benefit)]),
        "UntilEndOfTurn",
    )
}

#[rstest]
#[case::opponents_this_turn(
    spell(json!([]), json!([rule(cant_cast(json!("Opponents"), json!([])), "UntilEndOfTurn")])),
    "Your opponents can't cast spells this turn."
)]
#[case::until_end_of_turn_first(
    activated(json!(["SacrificeSelf"]), json!([]), json!([rule(cant_cast(json!("Opponents"), json!([{ "Not": { "Type": "Creature" } }])), "UntilEndOfTurn")])),
    "Sacrifice ~: Until end of turn, your opponents can't cast noncreature spells."
)]
#[case::no_life_gained(
    activated(json!("{R}"), json!([]), json!([rule(json!({ "CantGainLife": "Opponents" }), "UntilEndOfTurn")])),
    "{R}: Your opponents can't gain life this turn."
)]
#[case::target_player_until_your_next_turn(
    spell(json!([{ "what": "Player" }]), json!([rule(cant_cast(json!({ "Target": 0 }), json!([{ "Not": { "Type": "Creature" } }])), "UntilYourNextTurn")])),
    "Until your next turn, target player can't cast noncreature spells."
)]
#[case::its_controller_after_a_counter(
    spell(json!([object(json!(["Spell"]))]), json!([{ "Counter": { "what": { "Target": 0 } } }, rule(json!({ "CantCastSpells": { "who": { "ControllerOf": { "Target": 0 } } } }), "UntilEndOfTurn")])),
    "Counter target spell. Its controller can't cast spells this turn."
)]
#[case::defending_player(
    triggered(attacks(), json!([]), json!([rule(json!({ "CantCastSpells": { "who": "Defending" } }), "UntilEndOfTurn")])),
    "Whenever ~ attacks, defending player can't cast spells this turn."
)]
#[case::two_rules_each_with_its_duration(
    spell(json!([]), json!([
        rule(json!({ "CantLoseGame": { "who": "You", "opponents_cant_win": true } }), "UntilEndOfTurn"),
        rule(json!({ "LifeFloor": { "who": "You", "floor": 1 } }), "UntilEndOfTurn")
    ])),
    "You can't lose the game this turn and your opponents can't win the game this turn. Until end of turn, damage that would reduce your life total to less than 1 reduces it to 1 instead."
)]
#[case::rules_then_a_step(
    spell(json!([]), json!([next_spell(json!([{ "Type": "Sorcery" }]), json!("Flash")), { "Draw": {} }])),
    "The next sorcery spell you cast this turn can be cast as though it had flash. Draw a card."
)]
#[case::target_attacks(
    activated(json!("{1}{R}"), json!([object(json!([{ "Type": "Creature" }]))]), json!([rule(json!({ "MustAttack": { "Target": 0 } }), "UntilEndOfTurn")])),
    "{1}{R}: Target creature attacks this turn if able."
)]
#[case::a_group_attacks(
    activated(json!("{6}"), json!([]), json!([rule(json!({ "MustAttack": { "Each": [{ "Type": "Creature" }, { "ControlledBy": "Opponents" }] } }), "UntilEndOfTurn")])),
    "{6}: Creatures your opponents control attack this turn if able."
)]
#[case::target_blocks(
    triggered(enters(), json!([object(json!([{ "Type": "Creature" }]))]), json!([rule(json!({ "MustBlock": { "Target": 0 } }), "UntilEndOfTurn")])),
    "When ~ enters, target creature blocks this turn if able."
)]
#[case::blocks_the_attacker(
    triggered(attacks(), json!([object(json!([{ "Type": "Creature" }, { "ControlledBy": "Defending" }]))]), json!([rule(json!({ "MustBlockAttacker": { "who": { "Target": 0 }, "attacker": "This" } }), "UntilEndOfCombat")])),
    "Whenever ~ attacks, target creature defending player controls blocks it this combat if able."
)]
#[case::attacks_you(
    activated(json!(["Tap"]), json!([object(json!([{ "Type": "Creature" }, { "ControlledBy": "Opponents" }]))]), json!([rule(json!({ "MustAttackPlayers": { "who": { "Target": 0 }, "players": "You" } }), "UntilEndOfTurn")])),
    "{T}: Target creature an opponent controls attacks you this turn if able."
)]
#[case::not_regenerated(
    activated(json!(["Tap"]), json!([object(json!([{ "Type": "Creature" }]))]), json!([rule(json!({ "CantBeRegenerated": { "Target": 0 } }), "UntilEndOfTurn")])),
    "{T}: Target creature can't be regenerated this turn."
)]
#[case::not_regenerated_after_damage(
    spell(json!([object(json!([{ "Type": "Creature" }]))]), json!([{ "DealDamage": { "to": { "Target": 0 }, "amount": 1 } }, rule(json!({ "CantBeRegenerated": { "Target": 0 } }), "UntilEndOfTurn")])),
    "~ deals 1 damage to target creature. It can't be regenerated this turn."
)]
#[case::protection_from_everything(
    triggered(enters(), json!([]), json!([rule(json!({ "PlayersHave": { "who": "You", "keyword": { "Protection": [] } } }), "UntilYourNextTurn")])),
    "When ~ enters, you gain protection from everything until your next turn."
)]
#[case::shroud(
    spell(json!([]), json!([rule(json!({ "PlayersHave": { "who": "You", "keyword": "Shroud" } }), "UntilEndOfTurn")])),
    "You gain shroud until end of turn."
)]
#[case::detain_a_target(
    triggered(enters(), json!([object(json!([{ "Type": "Creature" }, { "ControlledBy": "Opponents" }]))]), detain(json!({ "Target": 0 }), "UntilYourNextTurn", true)),
    "When ~ enters, detain target creature an opponent controls."
)]
#[case::detain_up_to_two(
    spell(json!([{ "what": { "Object": [{ "Type": "Creature" }, { "ControlledBy": "Opponents" }] }, "bounds": { "min": 0, "max": 2 } }]), detain(json!({ "Target": 0 }), "UntilYourNextTurn", true)),
    "Detain up to two target creatures your opponents control."
)]
#[case::improvise(
    activated(json!([{ "Mana": "{U}" }, "Tap"]), json!([]), json!([next_spell(json!([]), json!({ "Keyword": "Improvise" }))])),
    "{U}, {T}: The next spell you cast this turn has improvise."
)]
#[case::storm_for_two_types(
    triggered(attacks(), json!([]), json!([next_spell(json!([{ "AnyOf": [{ "Type": "Instant" }, { "Type": "Sorcery" }] }]), json!({ "Keyword": "Storm" }))])),
    "Whenever ~ attacks, the next instant or sorcery spell you cast this turn has storm."
)]
#[case::costs_less_twice(
    triggered(attacks(), json!([]), json!([next_spell(json!([{ "Subtype": "Giant" }]), json!({ "Cost": { "change": "Reduce", "mana": "{1}", "per": 2 } }))])),
    "Whenever ~ attacks, the next Giant spell you cast this turn costs {2} less to cast."
)]
#[case::free_of_two_colors(
    triggered(attacks(), json!([]), json!([next_spell(json!([{ "Type": "Creature" }, { "AnyOf": [{ "Color": "Red" }, { "Color": "Green" }] }]), json!("Free"))])),
    "Whenever ~ attacks, the next red or green creature spell you cast this turn can be cast without paying its mana cost."
)]
#[case::another_target_blocks_it(
    spell(json!([object(json!([{ "Type": "Creature" }, { "ControlledBy": "You" }])), object(json!([{ "Type": "Creature" }, { "Not": { "Is": { "Target": 0 } } }]))]), json!([{ "PutCounters": { "on": { "Target": 0 }, "counter": "+1/+1" } }, rule(json!({ "MustBlockAttacker": { "who": { "Target": 1 }, "attacker": { "Target": 0 } } }), "UntilEndOfTurn")])),
    "Put a +1/+1 counter on target creature you control. Another target creature blocks it this turn if able."
)]
#[case::attacks_that_player_each_combat(
    triggered(json!({ "DealsDamage": { "source": ["This"], "to": "EachPlayer", "combat": true } }), json!([object(json!([{ "Type": "Creature" }]))]), json!([rule(json!({ "MustAttackPlayers": { "who": { "Target": 0 }, "players": "TriggeringPlayer" } }), "UntilEndOfYourNextTurn")])),
    "Whenever ~ deals combat damage to a player, until the end of your next turn, target creature attacks that player each combat if able."
)]
#[case::its_abilities_silenced(
    activated(json!(["Tap"]), json!([object(json!([{ "AnyOf": [{ "Type": "Creature" }, { "Type": "Planeswalker" }] }]))]), json!([{ "Tap": { "what": { "Target": 0 } } }, rule(json!({ "Cant": { "who": "EachPlayer", "action": { "ActivateKind": { "kind": "Every", "sources": [{ "Is": { "Target": 0 } }] } } } }), "UntilEndOfTurn")])),
    "{T}: Tap target creature or planeswalker. Its activated abilities can't be activated this turn."
)]
#[case::and_attacks(
    spell(json!([object(json!([{ "Type": "Creature" }, { "Not": { "ControlledBy": "You" } }]))]), json!([{ "Continuous": { "affected": { "Target": 0 }, "mods": [{ "ModifyPT": { "power": -2, "toughness": 0 } }], "duration": "UntilEndOfTurn" } }, rule(json!({ "MustAttack": { "Target": 0 } }), "UntilEndOfTurn")])),
    "Target creature you don't control gets -2/-0 until end of turn and attacks this turn if able."
)]
#[case::the_older_flash(
    spell(json!([]), json!([next_spell(json!([{ "Type": "Creature" }]), json!("Flash")), { "Draw": {} }])),
    "The next creature card you play this turn can be played as though it had flash. Draw a card."
)]
#[case::rules_then_a_target(
    spell(json!([{ "what": { "Either": ["Player", { "Object": [{ "Type": "Planeswalker" }] }] } }]), json!([
        rule(json!({ "CantGainLife": "EachPlayer" }), "UntilEndOfTurn"),
        { "DealDamage": { "to": { "Target": 0 }, "amount": 3 } }
    ])),
    "Players can't gain life this turn. ~ deals 3 damage to target player or planeswalker."
)]
#[case::that_creature_blocks(
    spell(json!([object(json!([{ "Type": "Creature" }, { "Not": { "ControlledBy": "You" } }]))]), json!([{ "Untap": { "what": { "Target": 0 } } }, rule(json!({ "MustBlock": { "Target": 0 } }), "UntilEndOfTurn")])),
    "Untap target creature you don't control. That creature blocks this turn if able."
)]
#[case::two_next_spells(
    triggered(attacks(), json!([]), json!([
        next_spell(json!([{ "Type": "Instant" }]), json!({ "Keyword": "Cascade" })),
        next_spell(json!([{ "Type": "Sorcery" }]), json!({ "Keyword": "Cascade" }))
    ])),
    "Whenever ~ attacks, the next instant spell and the next sorcery spell you cast this turn each have cascade."
)]
#[case::two_next_spells_apart(
    triggered(attacks(), json!([]), json!([
        next_spell(json!([{ "Type": "Instant" }]), json!({ "Keyword": "Cascade" })),
        next_spell(json!([{ "Type": "Sorcery" }]), json!({ "Keyword": "Cascade" }))
    ])),
    "Whenever ~ attacks, the next instant spell you cast this turn has cascade. The next sorcery spell you cast this turn has cascade."
)]
#[case::dealt_damage_this_way(
    spell(json!([{ "what": "AnyTarget" }]), json!([
        { "DealDamage": { "source": "This", "to": { "Target": 0 }, "amount": 3 } },
        rule(json!({ "CantBeRegenerated": { "Each": [{ "Type": "Creature" }, { "DamagedBy": "This" }] } }), "UntilEndOfTurn")
    ])),
    "~ deals 3 damage to any target. A creature dealt damage this way can't be regenerated this turn."
)]
#[case::rules_and_a_step(
    spell(json!([]), json!([
        next_spell(json!([]), json!({ "Keyword": "Cascade" })),
        { "May": { "effects": [{ "Planechase": { "act": "Planeswalk" } }] } }
    ])),
    "The next spell you cast this turn has cascade and you may planeswalk."
)]
fn a_lasting_rule_writes(#[case] ability: Ability, #[case] printed: &str) {
    let texts = written_variants(&ability);
    assert!(
        texts.iter().any(|text| text == printed),
        "{printed} not in {texts:#?}"
    );
}

#[rstest]
#[case::attacks_this_combat(
    activated(json!("{1}{R}"), json!([object(json!([{ "Type": "Creature" }]))]), json!([rule(json!({ "MustAttack": { "Target": 0 } }), "UntilEndOfTurn")])),
    "{1}{R}: Target creature attacks this combat if able."
)]
#[case::while_on_the_battlefield(
    spell(json!([]), json!([rule(cant_cast(json!("Opponents"), json!([])), "WhileSourceOnBattlefield")])),
    "Your opponents can't cast spells this turn."
)]
#[case::regenerated_later(
    activated(json!(["Tap"]), json!([object(json!([{ "Type": "Creature" }]))]), json!([rule(json!({ "CantBeRegenerated": { "Target": 0 } }), "Forever")])),
    "{T}: Target creature can't be regenerated this turn."
)]
#[case::detain_without_abilities(
    triggered(enters(), json!([object(json!([{ "Type": "Creature" }, { "ControlledBy": "Opponents" }]))]), detain(json!({ "Target": 0 }), "UntilYourNextTurn", false)),
    "When ~ enters, detain target creature an opponent controls."
)]
#[case::detain_this_turn(
    triggered(enters(), json!([object(json!([{ "Type": "Creature" }, { "ControlledBy": "Opponents" }]))]), detain(json!({ "Target": 0 }), "UntilEndOfTurn", true)),
    "When ~ enters, detain target creature an opponent controls."
)]
#[case::a_creature_as_a_player(
    spell(json!([object(json!([{ "Type": "Creature" }]))]), json!([rule(cant_cast(json!({ "Target": 0 }), json!([])), "UntilEndOfTurn")])),
    "Target creature can't cast spells this turn."
)]
#[case::a_target_who_cant_lose(
    spell(json!([{ "what": "Player" }]), json!([rule(json!({ "CantLoseGame": { "who": { "Target": 0 }, "opponents_cant_win": true } }), "UntilEndOfTurn")])),
    "Target player can't lose the game and your opponents can't win the game this turn."
)]
#[case::costs_less_once(
    triggered(attacks(), json!([]), json!([next_spell(json!([{ "Subtype": "Giant" }]), json!({ "Cost": { "change": "Reduce", "mana": "{1}" } }))])),
    "Whenever ~ attacks, the next Giant spell you cast this turn costs {2} less to cast."
)]
#[case::the_blocker_named_first(
    spell(json!([object(json!([{ "Type": "Creature" }])), object(json!([{ "Type": "Creature" }, { "Not": { "Is": { "Target": 0 } } }]))]), json!([rule(json!({ "MustBlockAttacker": { "who": { "Target": 1 }, "attacker": { "Target": 0 } } }), "UntilEndOfTurn")])),
    "Target creature blocks target creature this turn if able."
)]
#[case::and_after_another_subject(
    spell(json!([object(json!([{ "Type": "Creature" }]))]), json!([{ "DealDamage": { "to": { "Target": 0 }, "amount": 1 } }, rule(json!({ "MustAttack": { "Target": 0 } }), "UntilEndOfTurn")])),
    "~ deals 1 damage to target creature and attacks this turn if able."
)]
#[case::two_next_spells_of_two_benefits(
    triggered(attacks(), json!([]), json!([
        next_spell(json!([{ "Type": "Instant" }]), json!({ "Keyword": "Cascade" })),
        next_spell(json!([{ "Type": "Sorcery" }]), json!({ "Keyword": "Storm" }))
    ])),
    "Whenever ~ attacks, the next instant spell and the next sorcery spell you cast this turn each have cascade."
)]
#[case::no_damage_this_way(
    spell(json!([]), json!([rule(json!({ "CantBeRegenerated": { "Each": [{ "Type": "Creature" }, { "DamagedBy": "This" }] } }), "UntilEndOfTurn")])),
    "Creatures dealt damage this way can't be regenerated this turn."
)]
#[case::a_step_and_rules(
    spell(json!([]), json!([
        { "May": { "effects": [{ "Planechase": { "act": "Planeswalk" } }] } },
        next_spell(json!([]), json!({ "Keyword": "Cascade" }))
    ])),
    "The next spell you cast this turn has cascade and you may planeswalk."
)]
fn a_near_miss_is_not_written(#[case] ability: Ability, #[case] wrong: &str) {
    let texts = written_variants(&ability);
    assert!(
        !texts.iter().any(|text| text == wrong),
        "{wrong} in {texts:#?}"
    );
}
