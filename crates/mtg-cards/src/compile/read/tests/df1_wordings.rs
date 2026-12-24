//! Goal: a quality of a group reads back in a clause after the group as printed ("each other creature you control that's a Wolf or a Werewolf", "the number of permanents you control that are creatures and/or Vehicles", "creatures you control that are enchanted"; one member or up to four, the article before each or before the first alone, "or" or "and/or"), a static's last change "can't be blocked" reads back after its other changes, and a target of several objects, a list of one object each and a group opening with "modified" read back as printed; data with another member, join, quality, controller, change or number never does.
use super::*;

/// Whether some wording the checker accepts for the rules is the clause.
fn df1_written(json: &str, clause: &str) -> bool {
    written_variants(&ability(json))
        .iter()
        .any(|wording| same_written_text(wording, clause))
}

const DF1_IMMERWOLF: &str = r#"{"Static":{"affected":{"Each":[{"Type":"Creature"},{"AnyOf":[{"Subtype":"Wolf"},{"Subtype":"Werewolf"}]},"Other",{"ControlledBy":"You"}]},"mods":[{"ModifyPT":{"power":1,"toughness":1}}]}}"#;
const DF1_SPORECROWN: &str = r#"{"Static":{"affected":{"Each":[{"Type":"Creature"},{"AnyOf":[{"Subtype":"Fungus"},{"Subtype":"Saproling"}]},"Other",{"ControlledBy":"You"}]},"mods":[{"ModifyPT":{"power":1,"toughness":1}}]}}"#;
const DF1_DOOMGUIDE: &str = r#"{"Static":{"affected":{"Each":[{"Type":"Creature"},{"AnyOf":[{"Subtype":"Cleric"},{"Subtype":"Rogue"},{"Subtype":"Warrior"},{"Subtype":"Wizard"}]},{"OwnedBy":"You"},{"In":"Graveyard"}]},"mods":[{"AddKeyword":{"Unearth":"{1}{B}"}}]}}"#;
const DF1_COLLISION: &str = r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":{"Count":[{"AnyOf":[{"Type":"Creature"},{"Subtype":"Vehicle"}]},{"ControlledBy":"You"}]}}}]}}"#;
const DF1_FENCER: &str = r#"{"Static":{"affected":{"Each":[{"Type":"Creature"},{"HasAttached":[{"Subtype":"Aura"}]},{"ControlledBy":"You"}]},"mods":[{"ModifyPT":{"power":1,"toughness":1}},{"AddKeyword":"FirstStrike"}]}}"#;
const DF1_HOVERWINGS: &str = r#"{"Static":{"affected":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"},{"HasAttached":[{"Subtype":"Equipment"}]}]},"mods":[{"ModifyPT":{"power":1,"toughness":0}}]}}"#;
const DF1_MYCODERM: &str = r#"{"Activated":{"cost":[{"Sacrifice":{"filter":[{"Subtype":"Saproling"}]}}],"effects":[{"Continuous":{"affected":{"Each":[{"Type":"Creature"},{"AnyOf":[{"Subtype":"Fungus"},{"Subtype":"Saproling"}]},{"ControlledBy":"You"}]},"mods":[{"ModifyPT":{"power":1,"toughness":1}}],"duration":"UntilEndOfTurn"}}]}}"#;
/// A Werewolf of any type or a Wolf creature: no single quality per member, no clause.
const DF1_WEREWOLF_PERMANENT: &str = r#"{"Static":{"affected":{"Each":[{"AnyOf":[{"Subtype":"Werewolf"},{"Not":{"AnyOf":[{"Not":{"Type":"Creature"}},{"Not":{"Subtype":"Wolf"}}]}}]},"Other",{"ControlledBy":"You"}]},"mods":[{"ModifyPT":{"power":1,"toughness":1}}]}}"#;
const DF1_STEEL: &str = r#"{"Static":{"affected":"Attached","mods":[{"ModifyPT":{"power":1,"toughness":1}},"CantBeBlocked"],"condition":{"Matches":{"subject":"Attached","selector":[{"Type":"Creature"},{"Color":"Blue"}]}}}}"#;
const DF1_STEEL_NO_BLOCK: &str = r#"{"Static":{"affected":"Attached","mods":[{"ModifyPT":{"power":1,"toughness":1}},"CantBlock"],"condition":{"Matches":{"subject":"Attached","selector":[{"Type":"Creature"},{"Color":"Blue"}]}}}}"#;
const DF1_ICHOR: &str = r#"{"Static":{"affected":"This","mods":[{"ModifyPT":{"power":2,"toughness":0}},"CantBeBlocked"],"condition":{"Matches":{"subject":"This","selector":[{"CounterCount":{"kind":{"Other":"oil"},"op":"Ge","to":4}}]}}}}"#;

const DF1_IGNITE: &str = r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"},{"AnyOf":[{"Color":"Blue"},{"Color":"White"}]}]},"bounds":{"min":1,"max":3},"divide":3}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":"Divided"}}]}}"#;
const DF1_ONE_TARGET: &str = r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"},{"AnyOf":[{"Color":"Blue"},{"Color":"White"}]}]}}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":3}}]}}"#;
const DF1_SKYCYCLE: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"targets":[{"what":{"Object":[{"AnyOf":[{"Type":"Creature"},{"Subtype":"Vehicle"}]},{"ControlledBy":"You"},"Other"]},"bounds":{"min":1,"max":2},"divide":2}],"effects":[{"PutCounters":{"on":{"Target":0},"counter":"+1/+1","count":"Divided"}}]}}"#;
const DF1_DROID: &str = r#"{"Activated":{"cost":[{"Mana":"{U}"},"SacrificeSelf"],"targets":[{"what":{"Object":["Spell",{"AnyOf":[{"Targeting":[{"Type":"Artifact"},{"ControlledBy":"You"}]},{"Targeting":[{"Type":"Creature"},{"ControlledBy":"You"}]}]}]}}],"effects":[{"Counter":{"what":{"Target":0}}}]}}"#;
const DF1_SILKGUARD: &str = r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"You"}]},"bounds":{"min":0,"max":"X"}}],"effects":[{"PutCounters":{"on":{"Target":0},"counter":"+1/+1"}},{"Continuous":{"affected":{"Each":[{"AnyOf":[{"Subtype":"Aura"},{"Subtype":"Equipment"},{"Not":{"AnyOf":[{"Not":{"Type":"Creature"}},{"Not":"Modified"}]}}]},{"ControlledBy":"You"}]},"mods":[{"AddKeyword":"Hexproof"}],"duration":"UntilEndOfTurn"}}]}}"#;

#[rstest]
#[case::two_subtypes(
    DF1_IMMERWOLF,
    "Each other creature you control that's a Wolf or a Werewolf gets +1/+1."
)]
#[case::article_before_the_first(
    DF1_SPORECROWN,
    "Each other creature you control that's a Fungus or Saproling gets +1/+1."
)]
#[case::four_and_or(
    DF1_DOOMGUIDE,
    "Each creature card in your graveyard that's a Cleric, Rogue, Warrior, and/or Wizard has unearth {1}{B}."
)]
#[case::count_of_types(
    DF1_COLLISION,
    "~ deals X damage to target creature, where X is the number of permanents you control that are creatures and/or Vehicles."
)]
#[case::enchanted(
    DF1_FENCER,
    "Creatures you control that are enchanted get +1/+1 and have first strike."
)]
#[case::equipped(DF1_HOVERWINGS, "Creatures you control that are equipped get +1/+0.")]
#[case::after_a_cost(
    DF1_MYCODERM,
    "Sacrifice a Saproling: Each creature you control that's a Fungus or a Saproling gets +1/+1 until end of turn."
)]
#[case::blue_unblockable(
    DF1_STEEL,
    "As long as enchanted creature is blue, it gets +1/+1 and can't be blocked."
)]
#[case::counters_unblockable(
    DF1_ICHOR,
    "As long as this creature has four or more oil counters on it, it gets +2/+0 and can't be blocked."
)]
#[case::several_targets_and_or(
    DF1_IGNITE,
    "~ deals 3 damage divided as you choose among one, two, or three target white and/or blue creatures."
)]
#[case::other_targets_and_or(
    DF1_SKYCYCLE,
    "When ~ enters, distribute two +1/+1 counters among one or two other target Vehicles and/or creatures you control."
)]
#[case::article_once(
    DF1_DROID,
    "{U}, Sacrifice ~: Counter target spell that targets an artifact or creature you control."
)]
#[case::modified_in_a_list(
    DF1_SILKGUARD,
    "Put a +1/+1 counter on each of up to X target creatures you control. Auras, Equipment, and modified creatures you control gain hexproof until end of turn."
)]
fn df1_reads_as_printed(#[case] json: &str, #[case] clause: &str) {
    assert!(df1_written(json, clause), "{clause}");
}

#[rstest]
#[case::other_member(
    DF1_IMMERWOLF,
    "Each other creature you control that's a Wolf or a Goblin gets +1/+1."
)]
#[case::other_amount(
    DF1_IMMERWOLF,
    "Each other creature you control that's a Wolf or a Werewolf gets +1/+0."
)]
#[case::without_other(
    DF1_IMMERWOLF,
    "Each creature you control that's a Wolf or a Werewolf gets +1/+1."
)]
#[case::member_left_out(
    DF1_DOOMGUIDE,
    "Each creature card in your graveyard that's a Cleric, Rogue, or Warrior has unearth {1}{B}."
)]
#[case::other_type(
    DF1_COLLISION,
    "~ deals X damage to target creature, where X is the number of permanents you control that are artifacts and/or Vehicles."
)]
#[case::other_quality(
    DF1_FENCER,
    "Creatures you control that are equipped get +1/+1 and have first strike."
)]
#[case::other_controller(
    DF1_HOVERWINGS,
    "Creatures your opponents control that are equipped get +1/+0."
)]
#[case::member_of_two_qualities(
    DF1_WEREWOLF_PERMANENT,
    "Each other creature you control that's a Werewolf or a Wolf gets +1/+1."
)]
#[case::cant_block_for_unblockable(
    DF1_STEEL,
    "As long as enchanted creature is blue, it gets +1/+1 and can't block."
)]
#[case::unblockable_for_cant_block(
    DF1_STEEL_NO_BLOCK,
    "As long as enchanted creature is blue, it gets +1/+1 and can't be blocked."
)]
#[case::other_bonus(
    DF1_ICHOR,
    "As long as this creature has four or more oil counters on it, it gets +2/+2 and can't be blocked."
)]
#[case::and_or_for_one_target(
    DF1_ONE_TARGET,
    "~ deals 3 damage to target white and/or blue creature."
)]
#[case::targets_of_another_controller(
    DF1_SKYCYCLE,
    "When ~ enters, distribute two +1/+1 counters among one or two other target Vehicles and/or creatures an opponent controls."
)]
#[case::article_once_other_controller(
    DF1_DROID,
    "{U}, Sacrifice ~: Counter target spell that targets an artifact or creature an opponent controls."
)]
#[case::other_quality_in_a_list(
    DF1_SILKGUARD,
    "Put a +1/+1 counter on each of up to X target creatures you control. Auras, Equipment, and tapped creatures you control gain hexproof until end of turn."
)]
fn df1_near_misses_do_not_read(#[case] json: &str, #[case] clause: &str) {
    assert!(!df1_written(json, clause), "{clause}");
}

/// Every wording the checker accepts for the rules of the `DF1_JSON` file's abilities (a development aid).
#[test]
#[ignore = "prints the wordings of DF1_JSON"]
fn df1_print_wordings() {
    let Ok(path) = std::env::var("DF1_JSON") else {
        return;
    };
    let text = std::fs::read_to_string(path).unwrap();
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        println!("== {line}");
        for wording in written_variants(&ability(line)) {
            println!("  {wording}");
        }
    }
}

const DF1_FESTIVITIES: &str = r#"{"Spell":{"effects":[{"DealDamage":{"to":{"Each":[{"AnyOf":[{"Type":"Creature"},{"Type":"Planeswalker"}]},{"ControlledBy":"Opponents"}]},"amount":1}},{"DealDamage":{"to":"Opponents","amount":1}}]}}"#;
const DF1_HAZARD: &str = r#"{"Spell":{"effects":[{"DealDamage":{"to":{"Each":[{"Type":"Creature"},{"ControlledBy":"Opponents"}]},"amount":1}},{"DealDamage":{"to":"Opponents","amount":1}}]}}"#;
const DF1_OWN_CREATURES: &str = r#"{"Spell":{"effects":[{"DealDamage":{"to":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]},"amount":1}},{"DealDamage":{"to":"Opponents","amount":1}}]}}"#;
const DF1_TWO_AMOUNTS: &str = r#"{"Spell":{"effects":[{"DealDamage":{"to":{"Each":[{"Type":"Creature"},{"ControlledBy":"Opponents"}]},"amount":1}},{"DealDamage":{"to":"Opponents","amount":2}}]}}"#;
const DF1_FORAYS: &str = r#"{"Activated":{"cost":[{"Mana":"{1}"},{"Sacrifice":{"filter":[{"Type":"Creature"}]}}],"effects":[{"Search":{"filter":[{"Type":"Land"},{"AnyOf":[{"Subtype":"Plains"},{"Subtype":"Island"},{"Subtype":"Swamp"},{"Subtype":"Mountain"},{"Subtype":"Forest"}]}],"as":"found"}},{"Move":{"what":{"Bound":"found"},"to":{"Battlefield":{"tapped":true}}}},{"Shuffle":{}}]}}"#;
const DF1_BOSEIJU: &str = r#"{"Activated":{"cost":[{"Mana":"{1}{G}"},"DiscardSelf",{"Changed":{"change":"Reduce","mana":"{1}","per":{"Count":[{"Type":"Creature"},{"Supertype":"Legendary"},{"ControlledBy":"You"}]}}}],"from":"Hand","targets":[{"what":{"Object":[{"AnyOf":[{"Type":"Artifact"},{"Type":"Enchantment"},{"Not":{"AnyOf":[{"Not":{"Type":"Land"}},{"Not":{"Not":{"Supertype":"Basic"}}}]}}]},{"ControlledBy":"Opponents"}]}}],"effects":[{"Destroy":{"what":{"Target":0}}},{"May":{"who":{"ControllerOf":{"Target":0}},"effects":[{"Search":{"who":{"ControllerOf":{"Target":0}},"filter":[{"Type":"Land"},{"AnyOf":[{"Subtype":"Plains"},{"Subtype":"Island"},{"Subtype":"Swamp"},{"Subtype":"Mountain"},{"Subtype":"Forest"}]}],"as":"found"}},{"Move":{"what":{"Bound":"found"},"to":{"Battlefield":{}}}},{"Shuffle":{"who":{"ControllerOf":{"Target":0}}}}]}}]}}"#;
const DF1_CIRCLE: &str = r#"{"Triggered":{"when":{"AttacksPlayerOrPlaneswalker":{"what":[{"Type":"Creature"},{"Not":{"HasKeyword":"Flying"}}],"at":"You"}},"effects":[{"DealDamage":{"to":"Triggering","amount":1}}]}}"#;
const DF1_PYROBLAST: &str = r#"{"Spell":{"effects":[{"Modal":{"modes":[{"targets":[{"what":{"Object":["Spell"]}}],"effects":[{"If":{"condition":{"CountOf":{"subject":{"Target":0},"selector":[{"Color":"Blue"}],"op":"Ge","right":1}},"then":[{"Counter":{"what":{"Target":0}}}]}}]},{"targets":[{"what":{"Object":[]}}],"effects":[{"If":{"condition":{"CountOf":{"subject":{"Target":0},"selector":[{"Color":"Blue"}],"op":"Ge","right":1}},"then":[{"Destroy":{"what":{"Target":0}}}]}}]}]}}]}}"#;
const DF1_CAST_OWN_TURN: &str = r#"{"Rule":{"rule":{"Cant":{"who":{"PlayersWhere":{"who":"EachPlayer","test":{"Not":"YourTurn"}}},"action":{"Cast":{}}}}}}"#;
const DF1_ACTIVATE_OWN_TURN: &str = r#"{"Rule":{"rule":{"Cant":{"who":{"PlayersWhere":{"who":"EachPlayer","test":{"Not":"YourTurn"}}},"action":{"ActivateKind":{"kind":"Every"}}}}}}"#;

#[rstest]
#[case::players_first(
    DF1_FESTIVITIES,
    "~ deals 1 damage to each opponent and each creature and planeswalker they control.",
    true
)]
#[case::players_first_one_type(
    DF1_HAZARD,
    "~ deals 1 damage to each opponent and each creature they control.",
    true
)]
#[case::own_creatures(
    DF1_OWN_CREATURES,
    "~ deals 1 damage to each opponent and each creature they control.",
    false
)]
#[case::two_amounts(
    DF1_TWO_AMOUNTS,
    "~ deals 1 damage to each opponent and each creature they control.",
    false
)]
#[case::players_first_other_type(
    DF1_HAZARD,
    "~ deals 1 damage to each opponent and each artifact they control.",
    false
)]
#[case::basic_land_type(
    DF1_FORAYS,
    "{1}, Sacrifice a creature: Search your library for a land card with a basic land type, put it onto the battlefield tapped, then shuffle.",
    true
)]
#[case::basic_land_card(
    DF1_FORAYS,
    "{1}, Sacrifice a creature: Search your library for a basic land card, put it onto the battlefield tapped, then shuffle.",
    false
)]
#[case::that_player(
    DF1_BOSEIJU,
    "{1}{G}, Discard this card: Destroy target artifact, enchantment, or nonbasic land an opponent controls. That player may search their library for a land card with a basic land type, put it onto the battlefield, then shuffle. This ability costs {1} less to activate for each legendary creature you control.",
    true
)]
#[case::that_player_tapped(
    DF1_BOSEIJU,
    "{1}{G}, Discard this card: Destroy target artifact, enchantment, or nonbasic land an opponent controls. That player may search their library for a land card with a basic land type, put it onto the battlefield tapped, then shuffle. This ability costs {1} less to activate for each legendary creature you control.",
    false
)]
#[case::attacker_dealt_damage(
    DF1_CIRCLE,
    "Whenever a creature without flying attacks you or a planeswalker you control, ~ deals 1 damage to that creature.",
    true
)]
#[case::attacker_dealt_other_damage(
    DF1_CIRCLE,
    "Whenever a creature without flying attacks you or a planeswalker you control, ~ deals 2 damage to that creature.",
    false
)]
#[case::mode_alone(
    DF1_PYROBLAST,
    "Choose one —\n• Counter target spell if it's blue.\n• Destroy target permanent if it's blue.",
    true
)]
#[case::mode_of_another_color(
    DF1_PYROBLAST,
    "Choose one —\n• Counter target spell if it's red.\n• Destroy target permanent if it's blue.",
    false
)]
#[case::activate_on_own_turns(
    DF1_ACTIVATE_OWN_TURN,
    "Players can activate abilities only during their own turns.",
    true
)]
#[case::activate_on_your_turn(
    DF1_ACTIVATE_OWN_TURN,
    "Players can activate abilities only during your turn.",
    false
)]
fn df1_phrases_read_as_printed(#[case] json: &str, #[case] clause: &str, #[case] reads: bool) {
    assert_eq!(df1_written(json, clause), reads, "{clause}");
}

#[rstest]
#[case::cast_and_activate(
    DF1_CAST_OWN_TURN,
    DF1_ACTIVATE_OWN_TURN,
    "Players can cast spells and activate abilities only during their own turns.",
    true
)]
#[case::other_time(
    DF1_CAST_OWN_TURN,
    DF1_ACTIVATE_OWN_TURN,
    "Players can cast spells and activate abilities only during your turn.",
    false
)]
#[case::one_rule_twice(
    DF1_CAST_OWN_TURN,
    DF1_CAST_OWN_TURN,
    "Players can cast spells and cast spells only during their own turns.",
    false
)]
fn df1_two_rules_of_one_time_read_as_one(
    #[case] first: &str,
    #[case] second: &str,
    #[case] clause: &str,
    #[case] reads: bool,
) {
    let texts = static_pair_texts(&ability(first), &ability(second));
    let found = texts.iter().any(|text| same_written_text(text, clause));
    assert_eq!(found, reads, "{clause}: {texts:#?}");
}

/// An ability no other writer words stays unworded: a clause the print does not use would read as other text.
#[rstest]
#[case::historic(r#"{"Static":{"affected":"This","mods":[{"AddKeyword":"Indestructible"}],"condition":{"Compare":{"left":{"Count":[{"AnyOf":[{"Type":"Artifact"},{"Supertype":"Legendary"},{"Subtype":"Saga"}]},{"OwnedBy":"You"},{"In":"Graveyard"}]},"op":"Ge","right":4}}}}"#)]
fn df1_unworded_abilities_stay_unworded(#[case] json: &str) {
    assert_eq!(written_variants(&ability(json)), Vec::<String>::new());
}

/// A union of two colors is said before the noun, never of both colors at once.
#[rstest]
#[case::and_or_colors(
    r#"{"Spell":{"targets":[{"what":"Player"}],"effects":[{"Continuous":{"affected":{"Each":[{"Type":"Creature"},{"ControlledBy":{"Target":0}}]},"mods":["CantBlock"],"duration":"UntilEndOfTurn"}},{"DealDamage":{"to":{"Each":[{"Type":"Creature"},{"AnyOf":[{"Color":"White"},{"Color":"Blue"}]},{"ControlledBy":{"Target":0}}]},"amount":1}}]}}"#,
    "Creatures target player controls can't block this turn. ~ deals 1 damage to each white and/or blue creature that player controls.",
    "Creatures target player controls can't block this turn. ~ deals 1 damage to each white and/or blue creature."
)]
#[case::taxed_spells(
    r#"{"CostModifier":{"applies_to":["Spell",{"Type":"Creature"},{"AnyOf":[{"Color":"Red"},{"Color":"Green"}]}],"change":"Increase","mana":"{1}"}}"#,
    "Red and/or green creature spells cost {1} more to cast.",
    "Red and green creature spells cost {1} more to cast."
)]
#[case::damage_to_two_colors(
    r#"{"Spell":{"effects":[{"DealDamage":{"to":{"Each":[{"Type":"Creature"},{"AnyOf":[{"Color":"White"},{"Color":"Blue"}]}]},"amount":1}}]}}"#,
    "~ deals 1 damage to each white and/or blue creature.",
    "~ deals 1 damage to each white and/or black creature."
)]
fn df1_a_union_of_two_colors_reads_as_printed(
    #[case] json: &str,
    #[case] printed: &str,
    #[case] refused: &str,
) {
    assert!(df1_written(json, printed), "{printed}");
    assert!(!df1_written(json, refused), "{refused}");
}

const DF1_COLORED: &str = r#"{"Loyalty":{"cost":"MinusX","effects":[{"Exile":{"what":{"Each":[{"Not":"Colorless"},{"Compare":{"stat":"ManaValue","op":"Le","to":"X"}}]}}}]}}"#;
const DF1_THREE_STEPS: &str = r#"{"Loyalty":{"cost":{"Minus":10},"effects":[{"GainLife":{"amount":7}},{"Draw":{"count":7}},{"Choose":{"from":{"Each":[{"AnyOf":[{"Type":"Artifact"},{"Type":"Battle"},{"Type":"Creature"},{"Type":"Enchantment"},{"Type":"Land"},{"Type":"Planeswalker"}]},{"In":"Hand"},{"OwnedBy":"You"}]},"count":{"min":0,"max":7},"as":"picked"}},{"Move":{"what":{"Bound":"picked"},"to":{"Battlefield":{}}}}]}}"#;
const DF1_EXPLORER: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"effects":[{"Search":{"filter":[{"Subtype":"Plains"}],"count":{"min":0,"max":{"Players":{"PlayersWhere":{"who":"EachPlayer","test":{"Compare":{"left":{"Count":[{"Type":"Land"},{"ControlledBy":"You"}]},"op":"Gt","right":{"Count":[{"Type":"Land"},{"ControlledBy":"Asker"}]}}}}}}},"reveal":true,"as":"found"}},{"Move":{"what":{"Bound":"found"},"to":"Hand"}},{"Shuffle":{}}]}}"#;
const DF1_CLOWNS: &str = r#"{"Spell":{"effects":[{"CreateToken":{"token":{"Custom":{"name":"Clown Robot","colors":["White"],"types":["Artifact","Creature"],"subtypes":["Clown","Robot"],"power":1,"toughness":1}},"count":2}},{"RollDice":{"sides":6,"results":[{"from":1,"to":6,"effects":[{"If":{"condition":{"Compare":{"left":{"DieResult":"Only"},"op":"Le","right":{"Count":[{"Subtype":"Robot"},{"ControlledBy":"You"}]}}},"then":[{"CreateToken":{"token":{"Custom":{"name":"Clown Robot","colors":["White"],"types":["Artifact","Creature"],"subtypes":["Clown","Robot"],"power":1,"toughness":1}}}}]}}]}]}}]}}"#;

#[rstest]
#[case::colored_after_the_mana_value(
    DF1_COLORED,
    "\u{2212}X: Exile each permanent with mana value X or less that's one or more colors.",
    true
)]
#[case::not_colorless(r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"effects":[{"Exile":{"what":{"Each":[{"Type":"Artifact"},{"Not":"Colorless"}]}}}]}}"#, "When ~ enters, exile all artifacts that aren't colorless.", true)]
#[case::colored_two_colors(
    DF1_COLORED,
    "\u{2212}X: Exile each permanent with mana value X or less that's two or more colors.",
    false
)]
#[case::color_left_out(
    DF1_COLORED,
    "\u{2212}X: Exile each permanent with mana value X or less.",
    false
)]
#[case::three_steps(
    DF1_THREE_STEPS,
    "\u{2212}10: You gain 7 life, draw seven cards, then put up to seven permanent cards from your hand onto the battlefield.",
    true
)]
#[case::three_steps_other_order(
    DF1_THREE_STEPS,
    "\u{2212}10: Draw seven cards, you gain 7 life, then put up to seven permanent cards from your hand onto the battlefield.",
    false
)]
#[case::three_steps_one_left_out(
    DF1_THREE_STEPS,
    "\u{2212}10: You gain 7 life, then put up to seven permanent cards from your hand onto the battlefield.",
    false
)]
#[case::found_cards(
    DF1_EXPLORER,
    "When ~ enters, search your library for up to X Plains cards, where X is the number of players who control more lands than you. Reveal those cards, put them into your hand, then shuffle.",
    true
)]
#[case::found_cards_not_revealed(
    DF1_EXPLORER,
    "When ~ enters, search your library for up to X Plains cards, where X is the number of players who control more lands than you. Put them into your hand, then shuffle.",
    false
)]
#[case::found_cards_fewer_lands(
    DF1_EXPLORER,
    "When ~ enters, search your library for up to X Plains cards, where X is the number of players who control fewer lands than you. Reveal those cards, put them into your hand, then shuffle.",
    false
)]
#[case::steps_an_answer_encloses(r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep"}},"effects":[{"May":{"effects":[{"Transform":{"what":"This"}}]}},{"If":{"condition":"Performed","then":[{"GainLife":{"amount":4}},{"Draw":{"count":4}},{"PutCounters":{"on":"This","counter":"+1/+1","count":4}},{"DealDamage":{"to":"Opponents","amount":4}}]}}]}}"#, "At the beginning of each upkeep, you may transform ~. If you do, you gain 4 life, draw four cards, put four +1/+1 counters on him, and he deals 4 damage to each opponent.", true)]
#[case::die_result(
    DF1_CLOWNS,
    "Create two 1/1 white Clown Robot artifact creature tokens, then roll a six-sided die. If the result is equal to or less than the number of Robots you control, create a 1/1 white Clown Robot artifact creature token.",
    true
)]
#[case::die_result_strictly_less(
    DF1_CLOWNS,
    "Create two 1/1 white Clown Robot artifact creature tokens, then roll a six-sided die. If the result is less than the number of Robots you control, create a 1/1 white Clown Robot artifact creature token.",
    false
)]
#[case::die_result_other_group(
    DF1_CLOWNS,
    "Create two 1/1 white Clown Robot artifact creature tokens, then roll a six-sided die. If the result is equal to or less than the number of Clowns you control, create a 1/1 white Clown Robot artifact creature token.",
    false
)]
fn df1_marked_drafts_read_as_printed(
    #[case] json: &str,
    #[case] clause: &str,
    #[case] reads: bool,
) {
    assert_eq!(df1_written(json, clause), reads, "{clause}");
}
