//! Goal: a change of control to another player reads back with that player as the subject (a target player or opponent, a target's controller, an opponent chosen for it alone), one change of several targets reads back as their count says, targets a condition picks read back in the step under that condition ("instead", another target, the other count, "any number" of targets a divided amount goes to), a continuous effect of several changes reads back as each change in its own words and duration joined by "and" in either order, and a step done only if the controller's discard, sacrifice or exile did something reads back after "If you do," (a step moving what an exile moved also without it); data with another player, count, condition, amount, duration, change or actor never does.
use super::*;

/// Whether some wording the checker accepts for the rules is the clause.
fn cp10_written(json: &str, clause: &str) -> bool {
    written_variants(&ability(json))
        .iter()
        .any(|wording| same_written_text(wording, clause))
}

const CP10_ACT_OF_HEROISM: &str = r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Untap":{"what":{"Target":0}}},{"Continuous":{"affected":{"Target":0},"mods":[{"ModifyPT":{"power":2,"toughness":2}},{"BlocksAdditional":1}],"duration":"UntilEndOfTurn"}}]}}"#;
const CP10_ACT_OF_HEROISM_TEXT: &str = "Untap target creature. It gets +2/+2 until end of turn and can block an additional creature this turn.";
const CP10_BAZAAR_TRADER: &str = r#"{"Activated":{"cost":["Tap"],"targets":[{"what":"Player"},{"what":{"Object":[{"AnyOf":[{"Type":"Artifact"},{"Type":"Creature"},{"Type":"Land"}]},{"ControlledBy":"You"}]}}],"effects":[{"Continuous":{"affected":{"Target":1},"mods":[{"SetController":{"Target":0}}],"duration":"Forever"}}]}}"#;
const CP10_BAZAAR_TRADER_TEXT: &str =
    "{T}: Target player gains control of target artifact, creature, or land you control.";
const CP10_BLOOD_BECKONING: &str = r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"},{"OwnedBy":"You"},{"In":"Graveyard"}]},"bounds":{"min":{"When":{"condition":"Kicked","then":2,"otherwise":1}},"max":{"When":{"condition":"Kicked","then":2,"otherwise":1}}}}],"effects":[{"Move":{"what":{"Target":0},"to":"Hand"}}]}}"#;
const CP10_BLOOD_BECKONING_TEXT: &str = "Return target creature card from your graveyard to your hand. If this spell was kicked, instead return two target creature cards from your graveyard to your hand.";
const CP10_BLOODCHIEFS_THIRST: &str = r#"{"Spell":{"targets":[{"what":{"Object":[{"AnyOf":[{"Type":"Creature"},{"Type":"Planeswalker"}]},{"Compare":{"stat":"ManaValue","op":"Le","to":2}}]},"bounds":{"min":{"When":{"condition":"Kicked","then":0,"otherwise":1}},"max":{"When":{"condition":"Kicked","then":0,"otherwise":1}}}},{"what":{"Object":[{"AnyOf":[{"Type":"Creature"},{"Type":"Planeswalker"}]}]},"bounds":{"min":{"When":{"condition":"Kicked","then":1,"otherwise":0}},"max":{"When":{"condition":"Kicked","then":1,"otherwise":0}}}}],"effects":[{"Destroy":{"what":{"Target":0}}},{"Destroy":{"what":{"Target":1}}}]}}"#;
const CP10_BLOODCHIEFS_THIRST_TEXT: &str = "Destroy target creature or planeswalker with mana value 2 or less. If this spell was kicked, instead destroy target creature or planeswalker.";
const CP10_DIVINE_RESILIENCE: &str = r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"You"}]},"bounds":{"min":{"When":{"condition":"Kicked","then":0,"otherwise":1}},"max":{"When":{"condition":"Kicked","then":{"Count":[{"Type":"Creature"},{"ControlledBy":"You"}]},"otherwise":1}}}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"AddKeyword":"Indestructible"}],"duration":"UntilEndOfTurn"}}]}}"#;
const CP10_DIVINE_RESILIENCE_TEXT: &str = "Target creature you control gains indestructible until end of turn. If this spell was kicked, instead any number of target creatures you control gain indestructible until end of turn.";
const CP10_DONATE: &str = r#"{"Spell":{"targets":[{"what":"Player"},{"what":{"Object":[{"ControlledBy":"You"}]}}],"effects":[{"Continuous":{"affected":{"Target":1},"mods":[{"SetController":{"Target":0}}],"duration":"Forever"}}]}}"#;
const CP10_DONATE_TEXT: &str = "Target player gains control of target permanent you control.";
const CP10_FALLING_TIMBER: &str = r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]},"bounds":{"min":{"When":{"condition":"Kicked","then":2,"otherwise":1}},"max":{"When":{"condition":"Kicked","then":2,"otherwise":1}}}}],"effects":[{"Shield":{"when":{"Damage":{"source":[{"Is":{"Target":0}}],"combat":true}},"by":"Prevent","duration":"UntilEndOfTurn"}}]}}"#;
const CP10_FALLING_TIMBER_TEXT: &str = "Prevent all combat damage target creature would deal this turn. If this spell was kicked, prevent all combat damage another target creature would deal this turn.";
const CP10_FIGHT_WITH_FIRE: &str = r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]},"bounds":{"min":{"When":{"condition":"Kicked","then":0,"otherwise":1}},"max":{"When":{"condition":"Kicked","then":0,"otherwise":1}}}},{"what":"AnyTarget","bounds":{"min":0,"max":{"When":{"condition":"Kicked","then":10,"otherwise":0}}},"divide":10}],"effects":[{"If":{"condition":"Kicked","then":[{"DealDamage":{"to":{"Target":1},"amount":"Divided"}}],"otherwise":[{"DealDamage":{"to":{"Target":0},"amount":5}}]}}]}}"#;
const CP10_FIGHT_WITH_FIRE_TEXT: &str = "~ deals 5 damage to target creature. If this spell was kicked, it deals 10 damage divided as you choose among any number of targets instead.";
const CP10_GIVE_NO_GROUND: &str = r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"ModifyPT":{"power":2,"toughness":6}},{"BlocksAdditional":99}],"duration":"UntilEndOfTurn"}}]}}"#;
const CP10_GIVE_NO_GROUND_TEXT: &str =
    "Target creature gets +2/+6 until end of turn and can block any number of creatures this turn.";
const CP10_HARMLESS_OFFERING: &str = r#"{"Spell":{"targets":[{"what":"Opponent"},{"what":{"Object":[{"ControlledBy":"You"}]}}],"effects":[{"Continuous":{"affected":{"Target":1},"mods":[{"SetController":{"Target":0}}],"duration":"Forever"}}]}}"#;
const CP10_HARMLESS_OFFERING_TEXT: &str =
    "Target opponent gains control of target permanent you control.";
const CP10_HIGHLY_ILLOGICAL: &str = r#"{"Spell":{"targets":[{"what":{"Object":["Spell",{"Compare":{"stat":"ManaValue","op":"Le","to":2}}]},"bounds":{"min":{"When":{"condition":"Kicked","then":0,"otherwise":1}},"max":{"When":{"condition":"Kicked","then":0,"otherwise":1}}}},{"what":{"Object":["Spell"]},"bounds":{"min":{"When":{"condition":"Kicked","then":1,"otherwise":0}},"max":{"When":{"condition":"Kicked","then":1,"otherwise":0}}}}],"effects":[{"Counter":{"what":{"Target":0}}},{"Counter":{"what":{"Target":1}}}]}}"#;
const CP10_HIGHLY_ILLOGICAL_TEXT: &str = "Counter target spell with mana value 2 or less. If this spell was kicked, instead counter target spell.";
const CP10_JACE_INGENIOUS_MIND_MAGE: &str = r#"{"Loyalty":{"cost":{"Minus":9},"targets":[{"what":{"Object":[{"Type":"Creature"}]},"bounds":{"min":0,"max":3}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"SetController":"You"}],"duration":"Forever"}}]}}"#;
const CP10_JACE_INGENIOUS_MIND_MAGE_TEXT: &str =
    "−9: Gain control of up to three target creatures.";
const CP10_MAGMA_BURST: &str = r#"{"Spell":{"targets":[{"what":"AnyTarget","bounds":{"min":{"When":{"condition":"Kicked","then":2,"otherwise":1}},"max":{"When":{"condition":"Kicked","then":2,"otherwise":1}}}}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":3}}]}}"#;
const CP10_MAGMA_BURST_TEXT: &str = "~ deals 3 damage to any target. If this spell was kicked, it deals 3 damage to another target.";
const CP10_MASS_MANIPULATION: &str = r#"{"Spell":{"targets":[{"what":{"Object":[{"AnyOf":[{"Type":"Creature"},{"Type":"Planeswalker"}]}]},"bounds":{"min":"X","max":"X"}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"SetController":"You"}],"duration":"Forever"}}]}}"#;
const CP10_MASS_MANIPULATION_TEXT: &str =
    "Gain control of X target creatures and/or planeswalkers.";
const CP10_MINSC_BELOVED_RANGER: &str = r#"{"Activated":{"cost":"{X}","timing":"Sorcery","targets":[{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"You"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"SetPT":{"power":"X","toughness":"X"}},{"AddSubtype":"Giant"}],"duration":"UntilEndOfTurn"}}]}}"#;
const CP10_MINSC_BELOVED_RANGER_TEXT: &str = "{X}: Until end of turn, target creature you control has base power and toughness X/X and becomes a Giant in addition to its other types. Activate only as a sorcery.";
const CP10_RAINBOW_VALE: &str = r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"AnyColor":1}}},{"DelayedTrigger":{"when":{"StepBegins":{"step":"End"}},"effects":[{"Choose":{"from":"Opponents","as":"opponent"}},{"Continuous":{"affected":"This","mods":[{"SetController":{"Bound":"opponent"}}],"duration":"Forever"}}]}}]}}"#;
const CP10_RAINBOW_VALE_TEXT: &str = "{T}: Add one mana of any color. An opponent gains control of this land at the beginning of the next end step.";
const CP10_RUSHING_RIVER: &str = r#"{"Spell":{"targets":[{"what":{"Object":[{"Not":{"Type":"Land"}}]},"bounds":{"min":{"When":{"condition":"Kicked","then":2,"otherwise":1}},"max":{"When":{"condition":"Kicked","then":2,"otherwise":1}}}}],"effects":[{"Move":{"what":{"Target":0},"to":"Hand"}}]}}"#;
const CP10_RUSHING_RIVER_TEXT: &str = "Return target nonland permanent to its owner's hand. If this spell was kicked, return another target nonland permanent to its owner's hand.";
const CP10_SKY_SWALLOWER: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"targets":[{"what":"Opponent"}],"effects":[{"Continuous":{"affected":{"Each":["Other",{"ControlledBy":"You"}]},"mods":[{"SetController":{"Target":0}}],"duration":"Forever"}}]}}"#;
const CP10_SKY_SWALLOWER_TEXT: &str =
    "When this creature enters, target opponent gains control of all other permanents you control.";
const CP10_STARKE_OF_RATH: &str = r#"{"Activated":{"cost":["Tap"],"targets":[{"what":{"Object":[{"AnyOf":[{"Type":"Artifact"},{"Type":"Creature"}]}]}}],"effects":[{"Destroy":{"what":{"Target":0}}},{"Continuous":{"affected":"This","mods":[{"SetController":{"ControllerOf":{"Target":0}}}],"duration":"Forever"}}]}}"#;
const CP10_STARKE_OF_RATH_TEXT: &str =
    "{T}: Destroy target artifact or creature. That permanent's controller gains control of ~.";
const CP10_TEAR_ASUNDER: &str = r#"{"Spell":{"targets":[{"what":{"Object":[{"AnyOf":[{"Type":"Artifact"},{"Type":"Enchantment"}]}]},"bounds":{"min":{"When":{"condition":"Kicked","then":0,"otherwise":1}},"max":{"When":{"condition":"Kicked","then":0,"otherwise":1}}}},{"what":{"Object":[{"Not":{"Type":"Land"}}]},"bounds":{"min":{"When":{"condition":"Kicked","then":1,"otherwise":0}},"max":{"When":{"condition":"Kicked","then":1,"otherwise":0}}}}],"effects":[{"Exile":{"what":{"Target":0}}},{"If":{"condition":"Kicked","then":[{"Exile":{"what":{"Target":1}}}]}}]}}"#;
const CP10_TEAR_ASUNDER_TEXT: &str = "Exile target artifact or enchantment. If this spell was kicked, exile target nonland permanent instead.";
const CP10_WISHCLAW_TALISMAN: &str = r#"{"Activated":{"cost":[{"Mana":"{1}"},"Tap",{"RemoveCounters":{"counter":{"Other":"wish"}}}],"condition":"YourTurn","effects":[{"Search":{"filter":[],"as":"found"}},{"Move":{"what":{"Bound":"found"},"to":"Hand"}},{"Shuffle":{}},{"Choose":{"from":"Opponents","as":"player2"}},{"Continuous":{"affected":"This","mods":[{"SetController":{"Bound":"player2"}}],"duration":"Forever"}}]}}"#;
const CP10_WISHCLAW_TALISMAN_TEXT: &str = "{1}, {T}, Remove a wish counter from this artifact: Search your library for a card, put it into your hand, then shuffle. An opponent gains control of this artifact. Activate only during your turn.";
const CP10_WRONG_TURN: &str = r#"{"Spell":{"targets":[{"what":"Opponent"},{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Continuous":{"affected":{"Target":1},"mods":[{"SetController":{"Target":0}}],"duration":"Forever"}}]}}"#;
const CP10_WRONG_TURN_TEXT: &str = "Target opponent gains control of target creature.";
const CP10_FLEETING_SPIRIT: &str = r#"{"Activated":{"cost":[{"Discard":{}}],"effects":[{"Exile":{"what":"This","as":"exiled"}},{"If":{"condition":{"CountOf":{"subject":{"Bound":"exiled"},"selector":[],"op":"Ge","right":1}},"then":[{"DelayedTrigger":{"when":{"StepBegins":{"step":"End"}},"effects":[{"Move":{"what":{"Bound":"exiled"},"to":{"Battlefield":{}}}}]}}]}}]}}"#;
const CP10_FLEETING_SPIRIT_TEXT: &str = "Discard a card: Exile this creature. Return it to the battlefield under its owner's control at the beginning of the next end step.";
const CP10_GHOST_COUNCIL_OF_ORZHOVA: &str = r#"{"Activated":{"cost":[{"Mana":"{1}"},{"Sacrifice":{"filter":[{"Type":"Creature"}]}}],"effects":[{"Exile":{"what":"This","as":"exiled"}},{"If":{"condition":{"CountOf":{"subject":{"Bound":"exiled"},"selector":[],"op":"Ge","right":1}},"then":[{"DelayedTrigger":{"when":{"StepBegins":{"step":"End"}},"effects":[{"Move":{"what":{"Bound":"exiled"},"to":{"Battlefield":{}}}}]}}]}}]}}"#;
const CP10_GHOST_COUNCIL_OF_ORZHOVA_TEXT: &str = "{1}, Sacrifice a creature: Exile ~. Return it to the battlefield under its owner's control at the beginning of the next end step.";
const CP10_HIKARI_TWILIGHT_GUARDIAN: &str = r#"{"Triggered":{"when":{"SpellCast":{"what":[{"AnyOf":[{"Subtype":"Spirit"},{"Subtype":"Arcane"}]}],"by":"You"}},"effects":[{"May":{"effects":[{"Exile":{"what":"This","as":"exiled"}},{"If":{"condition":{"CountOf":{"subject":{"Bound":"exiled"},"selector":[],"op":"Ge","right":1}},"then":[{"DelayedTrigger":{"when":{"StepBegins":{"step":"End"}},"effects":[{"Move":{"what":{"Bound":"exiled"},"to":{"Battlefield":{}}}}]}}]}}]}}]}}"#;
const CP10_HIKARI_TWILIGHT_GUARDIAN_TEXT: &str = "Whenever you cast a Spirit or Arcane spell, you may exile ~. If you do, return it to the battlefield under its owner's control at the beginning of the next end step.";
const CP10_ROLL_ROLL_ROLL_ROLL: &str = r#"{"Triggered":{"when":{"Chapter":{"number":1}},"targets":[{"what":{"Object":[{"AnyOf":[{"Type":"Creature"},{"Type":"Land"}]},{"ControlledBy":"You"}]},"bounds":{"min":0,"max":1}}],"effects":[{"Exile":{"what":{"Target":0},"as":"exiled"}},{"If":{"condition":{"CountOf":{"subject":{"Bound":"exiled"},"selector":[],"op":"Ge","right":1}},"then":[{"DelayedTrigger":{"when":{"StepBegins":{"step":"End"}},"effects":[{"Move":{"what":{"Bound":"exiled"},"to":{"Battlefield":{}}}}]}}]}}]}}"#;
const CP10_ROLL_ROLL_ROLL_ROLL_TEXT: &str = "I — Exile up to one target creature or land you control. If you do, return it to the battlefield under its owner's control at the beginning of the next end step.";
const CP10_STORMSHRIEK_FERAL_FLUSH_OUT: &str = r#"{"Spell":{"effects":[{"Discard":{"as":"discarded"}},{"If":{"condition":{"CountOf":{"subject":{"Bound":"discarded"},"selector":[],"op":"Ge","right":1}},"then":[{"Draw":{"count":2}}]}}]}}"#;
const CP10_STORMSHRIEK_FERAL_FLUSH_OUT_TEXT: &str = "Discard a card. If you do, draw two cards.";

#[rstest]
#[case::target_player_gains(CP10_DONATE, CP10_DONATE_TEXT)]
#[case::target_opponent_gains(CP10_HARMLESS_OFFERING, CP10_HARMLESS_OFFERING_TEXT)]
#[case::of_any_creature(CP10_WRONG_TURN, CP10_WRONG_TURN_TEXT)]
#[case::activated(CP10_BAZAAR_TRADER, CP10_BAZAAR_TRADER_TEXT)]
#[case::of_a_group(CP10_SKY_SWALLOWER, CP10_SKY_SWALLOWER_TEXT)]
#[case::a_targets_controller(CP10_STARKE_OF_RATH, CP10_STARKE_OF_RATH_TEXT)]
#[case::an_opponent_chosen(CP10_WISHCLAW_TALISMAN, CP10_WISHCLAW_TALISMAN_TEXT)]
#[case::inside_a_delayed_trigger(CP10_RAINBOW_VALE, CP10_RAINBOW_VALE_TEXT)]
#[case::up_to_three(CP10_JACE_INGENIOUS_MIND_MAGE, CP10_JACE_INGENIOUS_MIND_MAGE_TEXT)]
#[case::x_targets_of_two_types(CP10_MASS_MANIPULATION, CP10_MASS_MANIPULATION_TEXT)]
#[case::other_target_instead_after(CP10_TEAR_ASUNDER, CP10_TEAR_ASUNDER_TEXT)]
#[case::other_target_instead_before(CP10_BLOODCHIEFS_THIRST, CP10_BLOODCHIEFS_THIRST_TEXT)]
#[case::counter_instead(CP10_HIGHLY_ILLOGICAL, CP10_HIGHLY_ILLOGICAL_TEXT)]
#[case::another_target(CP10_RUSHING_RIVER, CP10_RUSHING_RIVER_TEXT)]
#[case::another_target_by_the_source(CP10_MAGMA_BURST, CP10_MAGMA_BURST_TEXT)]
#[case::another_target_of_a_shield(CP10_FALLING_TIMBER, CP10_FALLING_TIMBER_TEXT)]
#[case::two_targets_instead(CP10_BLOOD_BECKONING, CP10_BLOOD_BECKONING_TEXT)]
#[case::any_number_instead(CP10_DIVINE_RESILIENCE, CP10_DIVINE_RESILIENCE_TEXT)]
#[case::divided_among_any_number(CP10_FIGHT_WITH_FIRE, CP10_FIGHT_WITH_FIRE_TEXT)]
#[case::until_end_of_turn_and_this_turn(CP10_ACT_OF_HEROISM, CP10_ACT_OF_HEROISM_TEXT)]
#[case::any_number_of_blocks(CP10_GIVE_NO_GROUND, CP10_GIVE_NO_GROUND_TEXT)]
#[case::duration_first(CP10_MINSC_BELOVED_RANGER, CP10_MINSC_BELOVED_RANGER_TEXT)]
#[case::either_order(
    &CP10_ACT_OF_HEROISM.replace(
        r#"[{"ModifyPT":{"power":2,"toughness":2}},{"BlocksAdditional":1}]"#,
        r#"[{"BlocksAdditional":1},{"ModifyPT":{"power":2,"toughness":2}}]"#
    ),
    CP10_ACT_OF_HEROISM_TEXT
)]
#[case::implied_return(CP10_FLEETING_SPIRIT, CP10_FLEETING_SPIRIT_TEXT)]
#[case::implied_return_of_the_card(
    CP10_GHOST_COUNCIL_OF_ORZHOVA,
    CP10_GHOST_COUNCIL_OF_ORZHOVA_TEXT
)]
#[case::inside_an_optional_step(CP10_HIKARI_TWILIGHT_GUARDIAN, CP10_HIKARI_TWILIGHT_GUARDIAN_TEXT)]
#[case::if_you_do(
    CP10_STORMSHRIEK_FERAL_FLUSH_OUT,
    CP10_STORMSHRIEK_FERAL_FLUSH_OUT_TEXT
)]
#[case::if_you_do_before_a_return(CP10_ROLL_ROLL_ROLL_ROLL, CP10_ROLL_ROLL_ROLL_ROLL_TEXT)]
fn cp10_writes_the_print(#[case] json: &str, #[case] clause: &str) {
    assert!(cp10_written(json, clause), "{clause}");
}

#[rstest]
#[case::you_gain_control(
    &CP10_DONATE.replace(r#""SetController":{"Target":0}"#, r#""SetController":"You""#),
    CP10_DONATE_TEXT
)]
#[case::any_player(
    &CP10_HARMLESS_OFFERING.replace(r#""what":"Opponent""#, r#""what":"Player""#),
    CP10_HARMLESS_OFFERING_TEXT
)]
#[case::until_end_of_turn(
    &CP10_WRONG_TURN.replace(r#""Forever""#, r#""UntilEndOfTurn""#),
    CP10_WRONG_TURN_TEXT
)]
#[case::not_other(&CP10_SKY_SWALLOWER.replace(r#""Other","#, ""), CP10_SKY_SWALLOWER_TEXT)]
#[case::the_target_itself(
    &CP10_STARKE_OF_RATH.replace(r#""affected":"This""#, r#""affected":{"Target":0}"#),
    CP10_STARKE_OF_RATH_TEXT
)]
#[case::chosen_for_a_while(
    &CP10_WISHCLAW_TALISMAN.replace(r#""Forever""#, r#""UntilEndOfTurn""#),
    CP10_WISHCLAW_TALISMAN_TEXT
)]
#[case::other_step(
    &CP10_RAINBOW_VALE.replace(r#""step":"End""#, r#""step":"Upkeep""#),
    CP10_RAINBOW_VALE_TEXT
)]
#[case::up_to_two(
    &CP10_JACE_INGENIOUS_MIND_MAGE.replace(r#""max":3"#, r#""max":2"#),
    CP10_JACE_INGENIOUS_MIND_MAGE_TEXT
)]
#[case::other_type(
    &CP10_MASS_MANIPULATION.replace("Planeswalker", "Artifact"),
    CP10_MASS_MANIPULATION_TEXT
)]
#[case::both_targets_kicked(
    &CP10_TEAR_ASUNDER.replace(r#""then":0,"otherwise":1"#, r#""then":1,"otherwise":0"#),
    CP10_TEAR_ASUNDER_TEXT
)]
#[case::other_mana_value(
    &CP10_BLOODCHIEFS_THIRST.replace(r#""to":2"#, r#""to":3"#),
    CP10_BLOODCHIEFS_THIRST_TEXT
)]
#[case::two_conditions(
    &CP10_HIGHLY_ILLOGICAL.replacen(r#""condition":"Kicked""#, r#""condition":"YourTurn""#, 2),
    CP10_HIGHLY_ILLOGICAL_TEXT
)]
#[case::three_targets(
    &CP10_RUSHING_RIVER.replace(r#""then":2"#, r#""then":3"#),
    CP10_RUSHING_RIVER_TEXT
)]
#[case::other_damage(
    &CP10_MAGMA_BURST.replace(r#""amount":3"#, r#""amount":2"#),
    CP10_MAGMA_BURST_TEXT
)]
#[case::any_damage(
    &CP10_FALLING_TIMBER.replace(r#""combat":true"#, r#""combat":false"#),
    CP10_FALLING_TIMBER_TEXT
)]
#[case::three_instead(
    &CP10_BLOOD_BECKONING.replace(r#""then":2"#, r#""then":3"#),
    CP10_BLOOD_BECKONING_TEXT
)]
#[case::up_to_two_instead(
    &CP10_DIVINE_RESILIENCE.replace(r#"{"Count":[{"Type":"Creature"},{"ControlledBy":"You"}]}"#, "2"),
    CP10_DIVINE_RESILIENCE_TEXT
)]
#[case::fewer_than_divided(
    &CP10_FIGHT_WITH_FIRE.replace(r#""then":10"#, r#""then":5"#),
    CP10_FIGHT_WITH_FIRE_TEXT
)]
#[case::two_more_blocks(
    &CP10_ACT_OF_HEROISM.replace(r#""BlocksAdditional":1"#, r#""BlocksAdditional":2"#),
    CP10_ACT_OF_HEROISM_TEXT
)]
#[case::other_toughness(
    &CP10_GIVE_NO_GROUND.replace(r#""toughness":6"#, r#""toughness":5"#),
    CP10_GIVE_NO_GROUND_TEXT
)]
#[case::other_subtype(
    &CP10_MINSC_BELOVED_RANGER.replace("Giant", "Dragon"),
    CP10_MINSC_BELOVED_RANGER_TEXT
)]
#[case::returned_to_hand(
    &CP10_ROLL_ROLL_ROLL_ROLL.replace(r#""to":{"Battlefield":{}}"#, r#""to":"Hand""#),
    CP10_ROLL_ROLL_ROLL_ROLL_TEXT
)]
#[case::returned_later(
    &CP10_FLEETING_SPIRIT.replace(r#""step":"End""#, r#""step":"Upkeep""#),
    CP10_FLEETING_SPIRIT_TEXT
)]
#[case::two_or_more(
    &CP10_GHOST_COUNCIL_OF_ORZHOVA.replace(r#""right":1"#, r#""right":2"#),
    CP10_GHOST_COUNCIL_OF_ORZHOVA_TEXT
)]
#[case::another_players_discard(
    &CP10_STORMSHRIEK_FERAL_FLUSH_OUT.replace(r#"{"Discard":{"as""#, r#"{"Discard":{"who":"Opponents","as""#),
    CP10_STORMSHRIEK_FERAL_FLUSH_OUT_TEXT
)]
#[case::other_draw(
    &CP10_STORMSHRIEK_FERAL_FLUSH_OUT.replace(r#""count":2"#, r#""count":3"#),
    CP10_STORMSHRIEK_FERAL_FLUSH_OUT_TEXT
)]
fn cp10_never_writes_other_data(#[case] json: &str, #[case] clause: &str) {
    assert!(!cp10_written(json, clause), "{clause}");
}
