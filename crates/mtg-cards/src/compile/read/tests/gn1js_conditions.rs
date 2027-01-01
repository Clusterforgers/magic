//! Goal: a condition inside an effect writes as the card says it: one object's kind or quality ("If it's renowned"),
//! a paid object ("If the sacrificed creature was legendary"), life and creatures against an opponent, the main phase,
//! counters on an object, the cards a step milled counted alike in each condition; steps under opposite conditions on
//! one object say "instead" and steps under one condition join; and the near misses (all opponents' creatures together,
//! life below each opponent's, a cost that pays another kind, "it" for many cards) are never written.
use super::*;

/// Enshrouding Mist, as its draft words it.
const MIST: &str = r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"ModifyPT":{"power":1,"toughness":1}}],"duration":"UntilEndOfTurn"}},{"Shield":{"when":{"Damage":{"to":{"Target":0}}},"by":"Prevent","duration":"UntilEndOfTurn"}},{"If":{"condition":{"CountOf":{"subject":{"Target":0},"selector":["Renowned"],"op":"Ge","right":1}},"then":[{"Untap":{"what":{"Target":0}}}]}}]}}"#;

/// Timely Reinforcements, as its draft words it.
const TIMELY: &str = r#"{"Spell":{"effects":[{"If":{"condition":{"Compare":{"left":{"Life":"You"},"op":"Lt","right":{"HighestLife":"Opponents"}}},"then":[{"GainLife":{"amount":6}}]}},{"If":{"condition":{"Compare":{"left":{"Count":[{"Type":"Creature"},{"ControlledBy":"You"}]},"op":"Lt","right":{"Largest":{"who":"Opponents","of":[{"Type":"Creature"},{"ControlledBy":"You"}]}}}},"then":[{"CreateToken":{"token":{"Custom":{"name":"Soldier","colors":["White"],"types":["Creature"],"subtypes":["Soldier"],"power":1,"toughness":1}},"count":3}}]}}]}}"#;

/// Thallid Omnivore's pump, as its draft words it.
const OMNIVORE: &str = r#"{"Activated":{"cost":[{"Mana":"{1}"},{"Sacrifice":{"filter":[{"Type":"Creature"},"Other"]}}],"effects":[{"Continuous":{"affected":"This","mods":[{"ModifyPT":{"power":2,"toughness":2}}],"duration":"UntilEndOfTurn"}},{"If":{"condition":{"CountOf":{"subject":"Paid","selector":[{"Subtype":"Saproling"}],"op":"Ge","right":1}},"then":[{"GainLife":{"amount":2}}]}}]}}"#;

/// Gríma Wormtongue's drain, as its draft words it.
const GRIMA: &str = r#"{"Activated":{"cost":["Tap",{"Sacrifice":{"filter":[{"Type":"Creature"},"Other"]}}],"targets":[{"what":"Player"}],"effects":[{"LoseLife":{"who":{"Target":0},"amount":1}},{"If":{"condition":{"CountOf":{"subject":"Paid","selector":[{"Type":"Creature"},{"Supertype":"Legendary"}],"op":"Ge","right":1}},"then":[{"Amass":{"subtype":"Orc","count":2}}]}}]}}"#;

/// Hickory Woodlot's mana, as its draft words it.
const WOODLOT: &str = r#"{"Activated":{"cost":["Tap",{"RemoveCounters":{"counter":{"Other":"depletion"}}}],"effects":[{"AddMana":{"mana":{"Fixed":["Green","Green"]}}},{"If":{"condition":{"Compare":{"left":{"Count":["This",{"Not":{"HasCounter":{"Other":"depletion"}}}]},"op":"Ge","right":1}},"then":[{"Sacrifice":{"filter":["This"]}}]}}]}}"#;

/// Pulse of the Fields, as its draft words it.
const PULSE: &str = r#"{"Spell":{"effects":[{"GainLife":{"amount":4}},{"If":{"condition":{"Compare":{"left":{"Life":"You"},"op":"Lt","right":{"HighestLife":"Opponents"}}},"then":[{"Move":{"what":"This","to":"Hand"}}]}}]}}"#;

/// Hisoka, Minamo Sensei's counter, as its draft words it.
const HISOKA: &str = r#"{"Activated":{"cost":[{"Mana":"{2}{U}"},{"Discard":{}}],"targets":[{"what":{"Object":["Spell"]}}],"effects":[{"If":{"condition":{"Compare":{"left":{"Stat":{"of":{"Target":0},"stat":"ManaValue"}},"op":"Eq","right":{"Stat":{"of":"Paid","stat":"ManaValue"}}}},"then":[{"Counter":{"what":{"Target":0}}}]}}]}}"#;

/// Rayne, Academy Chancellor's draws, as its draft words it.
const RAYNE: &str = r#"{"Triggered":{"when":{"AnyOf":[{"PlayerBecomesTarget":{"who":"You","by":[{"ControlledBy":"Opponents"}]}},{"BecomesTarget":{"what":[{"ControlledBy":"You"}],"by":[{"ControlledBy":"Opponents"}]}}]},"effects":[{"May":{"effects":[{"Draw":{}}]}},{"If":{"condition":{"Matches":{"subject":"This","selector":[{"HasAttached":[{"Subtype":"Aura"}]}]}},"then":[{"May":{"effects":[{"Draw":{}}]}}]}}]}}"#;

/// Overpowering Attack, as its draft words it.
const OVERPOWERING: &str = r#"{"Spell":{"effects":[{"Untap":{"what":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"},"AttackedThisTurn"]}}},{"If":{"condition":{"All":[{"Any":[{"Step":"Main1"},{"Step":"Main2"}]},"YourTurn"]},"then":[{"AddPhase":{"phases":["Combat","Main"]}}]}}]}}"#;

/// Desolation Angel's destruction, as its draft words it.
const DESOLATION: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"effects":[{"If":{"condition":{"CountOf":{"subject":"This","selector":[{"Not":"Kicked"}],"op":"Ge","right":1}},"then":[{"Destroy":{"what":{"Each":[{"Type":"Land"},{"ControlledBy":"You"}]}}}]}},{"If":{"condition":{"CountOf":{"subject":"This","selector":["Kicked"],"op":"Ge","right":1}},"then":[{"Destroy":{"what":{"Each":[{"Type":"Land"}]}}}]}}]}}"#;

/// Everflame Eidolon's pump, as its draft words it.
const EVERFLAME: &str = r#"{"Activated":{"cost":"{R}","effects":[{"If":{"condition":{"Compare":{"left":{"Count":["This",{"Not":{"Subtype":"Aura"}}]},"op":"Ge","right":1}},"then":[{"Continuous":{"affected":"This","mods":[{"ModifyPT":{"power":1,"toughness":0}}],"duration":"UntilEndOfTurn"}}]}},{"If":{"condition":{"Compare":{"left":{"Count":["This",{"Subtype":"Aura"}]},"op":"Ge","right":1}},"then":[{"Continuous":{"affected":"Attached","mods":[{"ModifyPT":{"power":1,"toughness":0}}],"duration":"UntilEndOfTurn"}}]}}]}}"#;

/// Ordeal of Thassa's counters, as its draft words it.
const ORDEAL: &str = r#"{"Triggered":{"when":{"Attacks":{"what":[{"Is":"Attached"}]}},"effects":[{"PutCounters":{"on":"Triggering","counter":"+1/+1"}},{"If":{"condition":{"CountOf":{"subject":"Triggering","selector":[{"CounterCount":{"kind":"+1/+1","op":"Ge","to":3}}],"op":"Ge","right":1}},"then":[{"Sacrifice":{"filter":["This"]}}]}}]}}"#;

/// Sphinx's Insight, as its draft words it.
const INSIGHT: &str = r#"{"Spell":{"effects":[{"Draw":{"count":2}},{"If":{"condition":{"All":[{"CountOf":{"subject":"This","selector":[{"WasCast":{"by":"You"}}],"op":"Ge","right":1}},{"Any":[{"Step":"Main1"},{"Step":"Main2"}]},"YourTurn"]},"then":[{"GainLife":{"amount":2}}]}}]}}"#;

/// Feudkiller's Verdict, as its draft words it.
const VERDICT: &str = r#"{"Spell":{"effects":[{"GainLife":{"amount":10}},{"If":{"condition":{"Compare":{"left":{"Life":"You"},"op":"Gt","right":{"LowestLife":"Opponents"}}},"then":[{"CreateToken":{"token":{"Custom":{"name":"Giant Warrior","colors":["White"],"types":["Creature"],"subtypes":["Giant","Warrior"],"power":5,"toughness":5}}}}]}}]}}"#;

/// Old Rutstein's mills, as its draft words it.
const RUTSTEIN: &str = r#"{"Triggered":{"when":{"AnyOf":[{"ZoneChange":{"what":["This"],"to":"Battlefield"}},{"StepBegins":{"step":"Upkeep","whose":"You"}}]},"effects":[{"Mill":{"as":"milled"}},{"If":{"condition":{"CountOf":{"subject":{"Bound":"milled"},"selector":[{"Type":"Land"}],"op":"Ge","right":1}},"then":[{"CreateToken":{"token":{"Named":"treasure"}}}]}},{"If":{"condition":{"CountOf":{"subject":{"Bound":"milled"},"selector":[{"Type":"Creature"}],"op":"Ge","right":1}},"then":[{"CreateToken":{"token":{"Custom":{"name":"Insect","colors":["Green"],"types":["Creature"],"subtypes":["Insect"],"power":1,"toughness":1}}}}]}},{"If":{"condition":{"CountOf":{"subject":{"Bound":"milled"},"selector":[{"Not":{"Type":"Creature"}},{"Not":{"Type":"Land"}}],"op":"Ge","right":1}},"then":[{"CreateToken":{"token":{"Named":"blood"}}}]}}]}}"#;

/// Liliana, Untouched by Death's +1, as its draft words it.
const LILIANA: &str = r#"{"Loyalty":{"cost":{"Plus":1},"effects":[{"Mill":{"count":3,"as":"milled"}},{"If":{"condition":{"CountOf":{"subject":{"Bound":"milled"},"selector":[{"Subtype":"Zombie"}],"op":"Ge","right":1}},"then":[{"LoseLife":{"who":"Opponents","amount":2}}]}},{"If":{"condition":{"CountOf":{"subject":{"Bound":"milled"},"selector":[{"Subtype":"Zombie"}],"op":"Ge","right":1}},"then":[{"GainLife":{"amount":2}}]}}]}}"#;

/// Primal Amulet's charge, as its draft words it.
const AMULET: &str = r#"{"Triggered":{"when":{"SpellCast":{"what":[{"AnyOf":[{"Type":"Instant"},{"Type":"Sorcery"}]}],"by":"You"}},"effects":[{"PutCounters":{"on":"This","counter":"charge"}},{"If":{"condition":{"Matches":{"subject":"This","selector":[{"CounterCount":{"kind":"charge","op":"Ge","to":4}}]}},"then":[{"May":{"effects":[{"RemoveAllCounters":{"from":"This","counter":"charge"}},{"Transform":{"what":"This"}}]}}]}}]}}"#;

/// Garruk, Veiled Butcher's -2: a sacrifice of yours, which no kind names, as its draft words it.
const GARRUK: &str = r#"{"Loyalty":{"cost":{"Minus":2},"effects":[{"Sacrifice":{"who":"EachPlayer","filter":[{"Type":"Creature"}],"as":"sacrificed"}},{"If":{"condition":{"CountOf":{"subject":{"Bound":"sacrificed"},"selector":[{"ControlledBy":"You"}],"op":"Ge","right":1}},"then":[{"CreateToken":{"token":{"Custom":{"name":"Beast","colors":["Green"],"types":["Creature"],"subtypes":["Beast"],"power":4,"toughness":4,"abilities":[{"Keyword":"Trample"}]}}}}]}}]}}"#;

/// Kaya, Orzhov Usurper's +1: up to two cards exiled by a step of no known verb, as its draft words it.
const KAYA: &str = r#"{"Loyalty":{"cost":{"Plus":1},"targets":[{"what":{"Together":{"what":{"Object":[{"In":"Graveyard"}]},"rule":"SameController"}},"bounds":{"min":0,"max":2}}],"effects":[{"Exile":{"what":{"Target":0},"as":"e"}},{"If":{"condition":{"CountOf":{"subject":{"Bound":"e"},"selector":[{"Type":"Creature"}],"op":"Ge","right":1}},"then":[{"GainLife":{"amount":2}}]}}]}}"#;

/// Wonderscape Sage's draw: a returned land, discarded by no earlier step, as its draft words it.
const WONDERSCAPE: &str = r#"{"Activated":{"cost":["Tap",{"ReturnToHand":{"filter":[{"Type":"Land"}]}}],"effects":[{"Draw":{}},{"If":{"condition":{"Not":{"Matches":{"subject":"Paid","selector":[{"AnyOf":[{"Subtype":"Cave"},{"Subtype":"Cloud"},{"Subtype":"Desert"},{"Subtype":"Gate"},{"Subtype":"Lair"},{"Subtype":"Locus"},{"Subtype":"Mine"},{"Subtype":"Power-Plant"},{"Subtype":"Sphere"},{"Subtype":"Tower"},{"Subtype":"Town"},{"Subtype":"Urza's"},{"Subtype":"Planet"}]}]}}},"then":[{"Discard":{}}]}}]}}"#;

/// Rayne's trigger with only the conditional draw.
const RAYNE_ALONE: &str = r#"{"Triggered":{"when":{"PlayerBecomesTarget":{"who":"You","by":[{"ControlledBy":"Opponents"}]}},"effects":[{"If":{"condition":{"Matches":{"subject":"This","selector":[{"HasAttached":[{"Subtype":"Aura"}]}]}},"then":[{"May":{"effects":[{"Draw":{}}]}}]}}]}}"#;

/// Desolation Angel's destruction with both steps under the same condition.
const BOTH_KICKED: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"effects":[{"If":{"condition":{"CountOf":{"subject":"This","selector":["Kicked"],"op":"Ge","right":1}},"then":[{"Destroy":{"what":{"Each":[{"Type":"Land"},{"ControlledBy":"You"}]}}}]}},{"If":{"condition":{"CountOf":{"subject":"This","selector":["Kicked"],"op":"Ge","right":1}},"then":[{"Destroy":{"what":{"Each":[{"Type":"Land"}]}}}]}}]}}"#;

/// More creatures among all opponents together than you control: no one opponent need control more.
const ALL_OPPONENTS: &str = r#"{"Spell":{"effects":[{"Draw":{}},{"If":{"condition":{"Compare":{"left":{"Count":[{"Type":"Creature"},{"ControlledBy":"Opponents"}]},"op":"Gt","right":{"Count":[{"Type":"Creature"},{"ControlledBy":"You"}]}}},"then":[{"GainLife":{"amount":2}}]}}]}}"#;

/// Less life than each opponent.
const LEAST_LIFE: &str = r#"{"Spell":{"effects":[{"If":{"condition":{"Compare":{"left":{"Life":"You"},"op":"Lt","right":{"LowestLife":"Opponents"}}},"then":[{"GainLife":{"amount":6}}]}}]}}"#;

/// A returned land that is not a Cave.
const RETURNED_LAND: &str = r#"{"Activated":{"cost":["Tap",{"ReturnToHand":{"filter":[{"Type":"Land"}]}}],"effects":[{"Draw":{}},{"If":{"condition":{"Not":{"Matches":{"subject":"Paid","selector":[{"Subtype":"Cave"}]}}},"then":[{"Discard":{}}]}}]}}"#;

/// An additional combat and main phase with no condition.
const PHASES: &str = r#"{"Spell":{"effects":[{"AddPhase":{"phases":["Combat","Main"]}}]}}"#;

/// The ability of the JSON.
fn ability(json: &str) -> Ability {
    serde_json::from_str(json).expect("an ability")
}

#[rstest]
#[case::renowned(
    MIST,
    "Target creature gets +1/+1 until end of turn. Prevent all damage that would be dealt to it this turn. If it's renowned, untap it."
)]
#[case::life_and_creatures_against_an_opponent(
    TIMELY,
    "If you have less life than an opponent, you gain 6 life. If you control fewer creatures than an opponent, create three 1/1 white Soldier creature tokens."
)]
#[case::a_kind_sacrificed_this_way(
    OMNIVORE,
    "{1}, Sacrifice another creature: ~ gets +2/+2 until end of turn. If a Saproling was sacrificed this way, you gain 2 life."
)]
#[case::the_sacrificed_creature_was_legendary(
    GRIMA,
    "{T}, Sacrifice another creature: Target player loses 1 life. If the sacrificed creature was legendary, amass Orcs 2."
)]
#[case::no_counters_on_it(
    WOODLOT,
    "{T}, Remove a depletion counter from ~: Add {G}{G}. If there are no depletion counters on ~, sacrifice it."
)]
#[case::an_opponent_with_more_life(
    PULSE,
    "You gain 4 life. Then if an opponent has more life than you, return ~ to its owner's hand."
)]
#[case::the_same_mana_value(
    HISOKA,
    "{2}{U}, Discard a card: Counter target spell if it has the same mana value as the discarded card."
)]
#[case::an_additional_card(
    RAYNE,
    "Whenever you or a permanent you control becomes the target of a spell or ability an opponent controls, you may draw a card. You may draw an additional card if ~ is enchanted."
)]
#[case::phases_in_a_main_phase(
    OVERPOWERING,
    "Untap all creatures you control that attacked this turn. If it's your main phase, there is an additional combat phase after this phase, followed by an additional main phase."
)]
#[case::kicked_instead(
    DESOLATION,
    "When ~ enters, destroy all lands you control. If it was kicked, destroy all lands instead."
)]
#[case::an_aura_instead(
    EVERFLAME,
    "{R}: ~ gets +1/+0 until end of turn. If it's an Aura, enchanted creature gets +1/+0 until end of turn instead."
)]
#[case::counters_on_the_enchanted(
    ORDEAL,
    "Whenever enchanted creature attacks, put a +1/+1 counter on it. Then if it has three or more +1/+1 counters on it, sacrifice ~."
)]
#[case::cast_in_a_main_phase(
    INSIGHT,
    "Draw two cards. If you cast this spell during your main phase, you gain 2 life."
)]
#[case::milled_kinds_alike(
    RUTSTEIN,
    "When ~ enters and at the beginning of your upkeep, mill a card. If a land card is milled this way, create a Treasure token. If a creature card is milled this way, create a 1/1 green Insect creature token. If a noncreature, nonland card is milled this way, create a Blood token."
)]
#[case::two_steps_under_one_condition(
    LILIANA,
    "+1: Mill three cards. If at least one Zombie card is milled this way, each opponent loses 2 life and you gain 2 life."
)]
#[case::those_counters(
    AMULET,
    "Whenever you cast an instant or sorcery spell, put a charge counter on ~. Then if there are four or more charge counters on it, you may remove those counters and transform it."
)]
#[case::more_life_than_an_opponent(
    VERDICT,
    "You gain 10 life. Then if you have more life than an opponent, create a 5/5 white Giant Warrior creature token."
)]
fn conditions_write_as_printed(#[case] json: &str, #[case] printed: &str) {
    let texts = written_variants(&ability(json));
    assert!(
        texts.iter().any(|text| text == printed),
        "{printed} not in {} wordings",
        texts.len()
    );
}

#[rstest]
#[case::all_opponents_together(ALL_OPPONENTS, "an opponent controls more creatures than you")]
#[case::less_than_each_opponent(LEAST_LIFE, "less life than an opponent")]
#[case::a_returned_land_is_no_creature(RETURNED_LAND, "the returned creature")]
#[case::no_additional_card_without_a_draw(RAYNE_ALONE, "an additional card")]
#[case::the_same_condition_is_no_instead(BOTH_KICKED, " instead")]
#[case::phases_without_the_main_phase(PHASES, "after this phase, followed by")]
#[case::a_target_creature_is_no_artifact(MIST, "that artifact is renowned")]
#[case::a_sacrifice_of_yours_is_no_kind(GARRUK, "that card")]
#[case::many_exiled_cards_are_not_it(KAYA, "if that card was a creature card")]
#[case::nothing_was_discarded_before(WONDERSCAPE, "was discarded this way")]
fn near_misses_are_not_written(#[case] json: &str, #[case] wrong: &str) {
    let texts = written_variants(&ability(json));
    assert!(
        !texts.iter().any(|text| text.contains(wrong)),
        "{wrong} written in {:#?}",
        texts.iter().find(|text| text.contains(wrong))
    );
}
