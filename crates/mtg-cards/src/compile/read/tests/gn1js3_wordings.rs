//! Goal: the gn1js3 and gn1cte wordings write each ability as its card says it: the cards a step named ("If it was a
//! creature card", "If you sacrifice an Island this way"), a Case's "To solve" and "Solved", the object of a typed
//! trigger, a second counter as "another", a cast condition "instead", a permanent that becomes a kind with its size and
//! keywords in any order, an object that enters under your control, fixed phrases of one meaning and a target chosen
//! first; and the near misses (many cards as "it", an opponent's sacrifice, a trigger with a target, a counter on
//! another object, a lasting change "this turn", an entering creature as a spell, an opponent's discard, any graveyard,
//! one step on the target, your own upkeep, a condition that is no Case and a land still a land
//! twice) are never written.
use rstest::rstest;

use super::*;

/// Mind Whip's upkeep trigger, as its draft words it.
const MIND_WHIP: &str = r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep","whose":{"ControllerOf":"Attached"}}},"effects":[{"Pay":{"who":"Triggering","cost":"{3}","unpaid":[{"DealDamage":{"to":"Triggering","amount":2}},{"Tap":{"what":"Attached"}}]}}]}}"#;

/// Eshki, Temur's Roar's cast trigger, as its draft words it.
const ESHKI_TEMURS_ROAR: &str = r#"{"Triggered":{"when":{"SpellCast":{"what":[{"Type":"Creature"}],"by":"You"}},"effects":[{"PutCounters":{"on":"This","counter":"+1/+1"}},{"If":{"condition":{"Compare":{"left":{"Stat":{"of":"Triggering","stat":"Power"}},"op":"Ge","right":4}},"then":[{"Draw":{}}]}},{"If":{"condition":{"Compare":{"left":{"Stat":{"of":"Triggering","stat":"Power"}},"op":"Ge","right":6}},"then":[{"DealDamage":{"to":"Opponents","amount":{"Stat":{"of":"This","stat":"Power"}}}}]}}]}}"#;

/// Vhati il-Dal's ability, as its draft words it.
const VHATI_IL_DAL: &str = r#"{"Activated":{"cost":["Tap"],"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Either":{"first":[{"Continuous":{"affected":{"Target":0},"mods":[{"SetPower":1}],"duration":"UntilEndOfTurn"}}],"second":[{"Continuous":{"affected":{"Target":0},"mods":[{"SetToughness":1}],"duration":"UntilEndOfTurn"}}]}}]}}"#;

/// Angelic Renewal's trigger, as its draft words it.
const ANGELIC_RENEWAL: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":[{"Type":"Creature"},{"OwnedBy":"You"}],"from":"Battlefield","to":"Graveyard"}},"effects":[{"Pay":{"cost":["SacrificeSelf"],"paid":[{"Move":{"what":"Triggering","to":{"Battlefield":{}}}}]}}]}}"#;

/// Pitchstone Wall's discard trigger, as its draft words it.
const PITCHSTONE_WALL: &str = r#"{"Triggered":{"when":{"Discarded":{"by":"You"}},"effects":[{"Pay":{"cost":["SacrificeSelf"],"paid":[{"Move":{"what":"Triggering","to":"Hand"}}]}}]}}"#;

/// Quag Feast, as its draft words it.
const QUAG_FEAST: &str = r#"{"Spell":{"targets":[{"what":{"Object":[{"AnyOf":[{"Type":"Creature"},{"Type":"Planeswalker"},{"Subtype":"Vehicle"}]}]}}],"effects":[{"Mill":{"count":2}},{"If":{"condition":{"Compare":{"left":{"Stat":{"of":{"Target":0},"stat":"ManaValue"}},"op":"Le","right":{"Count":[{"OwnedBy":"You"},{"In":"Graveyard"}]}}},"then":[{"Destroy":{"what":{"Target":0}}}]}}]}}"#;

/// Malakir Rebirth, as its draft words it.
const MALAKIR_REBIRTH_MALAKIR_MIRE: &str = r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"LoseLife":{"amount":2}},{"Continuous":{"affected":{"Target":0},"mods":[{"GrantAbility":{"Triggered":{"when":{"ZoneChange":{"what":["This"],"from":"Battlefield","to":"Graveyard"}},"effects":[{"Move":{"what":"This","to":{"Battlefield":{"tapped":true}}}}]}}}],"duration":"UntilEndOfTurn"}}]}}"#;

/// Vengeful Villagers' attack trigger, as its draft words it.
const VENGEFUL_VILLAGERS: &str = r#"{"Triggered":{"when":{"Attacks":{"what":["This"]}},"targets":[{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"Opponents"}]}}],"effects":[{"Tap":{"what":{"Target":0}}},{"Pay":{"cost":[{"Sacrifice":{"filter":[{"AnyOf":[{"Type":"Artifact"},{"Type":"Creature"}]}]}}],"paid":[{"PutCounters":{"on":{"Target":0},"counter":{"Other":"stun"}}}]}}]}}"#;

/// Carrion Locust's enter trigger, as its draft words it.
const CARRION_LOCUST: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"targets":[{"what":{"Object":[{"OwnedBy":"Opponents"},{"In":"Graveyard"}]}}],"effects":[{"Exile":{"what":{"Target":0},"as":"exiled"}},{"If":{"condition":{"CountOf":{"subject":{"Bound":"exiled"},"selector":[{"Type":"Creature"}],"op":"Ge","right":1}},"then":[{"LoseLife":{"who":{"OwnerOf":{"Target":0}},"amount":1}}]}}]}}"#;

/// Legion Loyalist's battalion trigger, as its draft words it.
const LEGION_LOYALIST: &str = r#"{"Triggered":{"when":{"Attacks":{"what":["This"]}},"if":{"AtTrigger":{"Compare":{"left":{"Count":[{"Type":"Creature"},"Attacking","Other"]},"op":"Ge","right":2}}},"effects":[{"Continuous":{"affected":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]},"mods":[{"AddKeyword":"FirstStrike"},{"AddKeyword":"Trample"}],"duration":"UntilEndOfTurn"}},{"Continuous":{"affected":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]},"mods":[{"CantBeBlockedBy":[{"Type":"Creature"},"Token"]}],"duration":"UntilEndOfTurn"}}]}}"#;

/// Regal Sliver, as its draft words it.
const REGAL_SLIVER: &str = r#"{"Static":{"affected":{"Each":[{"Type":"Creature"},{"Subtype":"Sliver"},{"ControlledBy":"You"}]},"mods":[{"GrantAbility":{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"effects":[{"If":{"condition":{"Monarch":"You"},"then":[{"Continuous":{"affected":{"Each":[{"Subtype":"Sliver"},{"ControlledBy":"You"}]},"mods":[{"ModifyPT":{"power":1,"toughness":1}}],"duration":"UntilEndOfTurn"}}],"otherwise":[{"BecomeMonarch":{}}]}}]}}}]}}"#;

/// Cling to Dust's spell, as its draft words it.
const CLING_TO_DUST: &str = r#"{"Spell":{"targets":[{"what":{"Object":[{"In":"Graveyard"}]}}],"effects":[{"Exile":{"what":{"Target":0},"as":"exiled"}},{"If":{"condition":{"CountOf":{"subject":{"Bound":"exiled"},"selector":[{"Type":"Creature"}],"op":"Eq","right":1}},"then":[{"GainLife":{"amount":3}}]}},{"If":{"condition":{"CountOf":{"subject":{"Bound":"exiled"},"selector":[{"Type":"Creature"}],"op":"Eq","right":0}},"then":[{"Draw":{}}]}}]}}"#;

/// Scrib Nibblers' ability, as its draft words it.
const SCRIB_NIBBLERS: &str = r#"{"Activated":{"cost":["Tap"],"targets":[{"what":"Player"}],"effects":[{"ExileTop":{"who":{"Target":0},"as":"exiled"}},{"If":{"condition":{"CountOf":{"subject":{"Bound":"exiled"},"selector":[{"Type":"Land"}],"op":"Eq","right":1}},"then":[{"GainLife":{"amount":1}}]}}]}}"#;

/// Serendib Djinn's upkeep trigger, as its draft words it.
const SERENDIB_DJINN: &str = r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep","whose":"You"}},"effects":[{"Sacrifice":{"filter":[{"Type":"Land"}],"as":"sacrificed"}},{"If":{"condition":{"CountOf":{"subject":{"Bound":"sacrificed"},"selector":[{"Subtype":"Island"}],"op":"Eq","right":1}},"then":[{"DealDamage":{"to":"You","amount":3}}]}}]}}"#;

/// Bonehoard Dracosaur's upkeep trigger, as its draft words it.
const BONEHOARD_DRACOSAUR: &str = r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep","whose":"You"}},"effects":[{"ExileTop":{"count":2,"as":"exiled"}},{"Rule":{"rule":{"MayCast":{"from":"Exile","only":{"Bound":"exiled"},"play":true}},"duration":"UntilEndOfTurn"}},{"If":{"condition":{"CountOf":{"subject":{"Bound":"exiled"},"selector":[{"Type":"Land"}],"op":"Ge","right":1}},"then":[{"CreateToken":{"token":{"Custom":{"name":"Dinosaur","colors":["Red"],"types":["Creature"],"subtypes":["Dinosaur"],"power":3,"toughness":1}}}}]}},{"If":{"condition":{"CountOf":{"subject":{"Bound":"exiled"},"selector":[{"Not":{"Type":"Land"}}],"op":"Ge","right":1}},"then":[{"CreateToken":{"token":{"Named":"treasure"}}}]}}]}}"#;

/// Spined Sliver, as its draft words it.
const SPINED_SLIVER: &str = r#"{"Triggered":{"when":{"BecomesBlocked":{"what":[{"Subtype":"Sliver"}]}},"effects":[{"Continuous":{"affected":"Triggering","mods":[{"ModifyPT":{"power":{"Count":[{"Type":"Creature"},{"Blocks":"Triggering"}]},"toughness":{"Count":[{"Type":"Creature"},{"Blocks":"Triggering"}]}}}],"duration":"UntilEndOfTurn"}}]}}"#;

/// Sabertooth Alley Cat's ability, as its draft words it.
const SABERTOOTH_ALLEY_CAT: &str = r#"{"Activated":{"cost":"{1}{R}","effects":[{"Continuous":{"affected":"This","mods":[{"CantBeBlockedBy":[{"Type":"Creature"},{"Not":{"HasKeyword":"Defender"}}]}],"duration":"UntilEndOfTurn"}}]}}"#;

/// Yorvo, Lord of Garenbrig's trigger, as its draft words it.
const YORVO_LORD_OF_GARENBRIG: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":[{"Type":"Creature"},"Other",{"ControlledBy":"You"},{"Color":"Green"}],"to":"Battlefield"}},"effects":[{"PutCounters":{"on":"This","counter":"+1/+1"}},{"If":{"condition":{"Compare":{"left":{"Stat":{"of":"Triggering","stat":"Power"}},"op":"Gt","right":{"Stat":{"of":"This","stat":"Power"}}}},"then":[{"PutCounters":{"on":"This","counter":"+1/+1"}}]}}]}}"#;

/// Kellan, Planar Trailblazer's Detective ability, as its draft words it.
const KELLAN_PLANAR_TRAILBLAZER: &str = r#"{"Activated":{"cost":"{2}{R}","effects":[{"If":{"condition":{"Compare":{"left":{"Count":["This",{"Subtype":"Detective"}]},"op":"Ge","right":1}},"then":[{"Continuous":{"affected":"This","mods":[{"SetPT":{"power":3,"toughness":2}},{"SetCreatureTypes":["Human","Faerie","Rogue"]},{"AddKeyword":"DoubleStrike"}],"duration":"Forever"}}]}}]}}"#;

/// Case of the Crimson Pulse's "To solve", as its draft words it.
const CASE_OF_THE_CRIMSON_PULSE: &str = r#"{"Triggered":{"when":{"StepBegins":{"step":"End","whose":"You"}},"if":{"All":[{"Compare":{"left":{"Count":["This",{"Not":"Solved"}]},"op":"Ge","right":1}},{"Compare":{"left":{"Count":[{"In":"Hand"},{"OwnedBy":"You"}]},"op":"Eq","right":0}}]},"effects":[{"Solve":{"what":"This"}}]}}"#;

/// Case of the Crimson Pulse's "Solved", as its draft words it.
const CASE_OF_THE_CRIMSON_PULSE_2: &str = r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep","whose":"You"}},"if":{"Compare":{"left":{"Count":["This","Solved"]},"op":"Ge","right":1}},"effects":[{"Discard":{"count":{"Count":[{"In":"Hand"},{"OwnedBy":"You"}]}}},{"Draw":{"count":2}}]}}"#;

/// Case of the Ransacked Lab's "To solve", as its draft words it.
const CASE_OF_THE_RANSACKED_LAB: &str = r#"{"Triggered":{"when":{"StepBegins":{"step":"End","whose":"You"}},"if":{"All":[{"Compare":{"left":{"Count":["This",{"Not":"Solved"}]},"op":"Ge","right":1}},{"Compare":{"left":{"Tallied":{"who":"You","what":"InstantsAndSorceriesCast"}},"op":"Ge","right":4}}]},"effects":[{"Solve":{"what":"This"}}]}}"#;

/// Might of Old Krosa, as its draft words it.
const MIGHT_OF_OLD_KROSA: &str = r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"ModifyPT":{"power":{"When":{"condition":{"All":[{"CountOf":{"subject":"This","selector":[{"WasCast":{"by":"You"}}],"op":"Ge","right":1}},{"Any":[{"Step":"Main1"},{"Step":"Main2"}]},"YourTurn"]},"then":4,"otherwise":2}},"toughness":{"When":{"condition":{"All":[{"CountOf":{"subject":"This","selector":[{"WasCast":{"by":"You"}}],"op":"Ge","right":1}},{"Any":[{"Step":"Main1"},{"Step":"Main2"}]},"YourTurn"]},"then":4,"otherwise":2}}}}],"duration":"UntilEndOfTurn"}}]}}"#;

/// Instill Furor's granted trigger, as its draft words it.
const INSTILL_FUROR: &str = r#"{"Static":{"affected":"Attached","mods":[{"GrantAbility":{"Triggered":{"when":{"StepBegins":{"step":"End","whose":"You"}},"effects":[{"If":{"condition":{"Compare":{"left":{"Count":["This",{"Not":"AttackedThisTurn"}]},"op":"Ge","right":1}},"then":[{"Sacrifice":{"filter":["This"]}}]}}]}}}]}}"#;

/// Sage-Eye Avengers' attack trigger, as its draft words it.
const SAGE_EYE_AVENGERS: &str = r#"{"Triggered":{"when":{"Attacks":{"what":["This"]}},"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"May":{"effects":[{"If":{"condition":{"Compare":{"left":{"CountOf":{"of":{"Target":0},"filter":[{"Type":"Creature"},{"Compare":{"stat":"Power","op":"Lt","to":{"Stat":{"of":"This","stat":"Power"}}}}]}},"op":"Eq","right":1}},"then":[{"Move":{"what":{"Target":0},"to":"Hand"}}]}}]}}]}}"#;

/// Nissa, Who Shakes the World's +1, as its draft words it.
const NISSA_WHO_SHAKES_THE_WORLD: &str = r#"{"Loyalty":{"cost":{"Plus":1},"targets":[{"what":{"Object":[{"Type":"Land"},{"Not":{"Type":"Creature"}},{"ControlledBy":"You"}]},"bounds":{"min":0,"max":1}}],"effects":[{"PutCounters":{"on":{"Target":0},"counter":"+1/+1","count":3}},{"Untap":{"what":{"Target":0}}},{"Continuous":{"affected":{"Target":0},"mods":[{"SetPT":{"power":0,"toughness":0}},{"AddSubtype":"Elemental"},{"AddType":"Creature"},{"AddKeyword":"Vigilance"},{"AddKeyword":"Haste"}],"duration":"Forever"}}]}}"#;

/// Crawling Barrens' land that may become a creature until end of turn: its card names it again as "it".
const CRAWLING_BARRENS: &str = r#"{"Activated":{"cost":"{4}","effects":[{"PutCounters":{"on":"This","counter":"+1/+1","count":2}},{"May":{"effects":[{"Continuous":{"affected":"This","mods":[{"SetPT":{"power":0,"toughness":0}},{"AddSubtype":"Elemental"},{"AddType":"Creature"}],"duration":"UntilEndOfTurn"}}]}}]}}"#;

/// Case of the Gateway Express's "To solve", as its draft words it.
const GATEWAY_EXPRESS: &str = r#"{"Triggered":{"when":{"StepBegins":{"step":"End","whose":"You"}},"if":{"All":[{"Compare":{"left":{"Count":["This",{"Not":"Solved"}]},"op":"Ge","right":1}},{"Compare":{"left":{"Tallied":{"who":"You","what":"Attackers"}},"op":"Ge","right":3}}]},"effects":[{"Solve":{"what":"This"}}]}}"#;

/// Case of the Uneaten Feast's "To solve", as its draft words it.
const UNEATEN_FEAST: &str = r#"{"Triggered":{"when":{"StepBegins":{"step":"End","whose":"You"}},"if":{"All":[{"Not":{"Matches":{"subject":"This","selector":["Solved"]}}},{"Compare":{"left":{"Tallied":{"who":"You","what":"LifeGainedTotal"}},"op":"Ge","right":5}}]},"effects":[{"Solve":{"what":"This"}}]}}"#;

/// Scrib Nibblers exiling three cards: "it" names none of them.
const SCRIB_MANY: &str = r#"{"Activated":{"cost":["Tap"],"targets":[{"what":"Player"}],"effects":[{"ExileTop":{"who":{"Target":0},"count":3,"as":"exiled"}},{"If":{"condition":{"CountOf":{"subject":{"Bound":"exiled"},"selector":[{"Type":"Land"}],"op":"Eq","right":1}},"then":[{"GainLife":{"amount":1}}]}}]}}"#;

/// Serendib Djinn's trigger with the opponents sacrificing.
const SERENDIB_OPPONENTS: &str = r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep","whose":"You"}},"effects":[{"Sacrifice":{"who":"Opponents","filter":[{"Type":"Land"}],"as":"sacrificed"}},{"If":{"condition":{"CountOf":{"subject":{"Bound":"sacrificed"},"selector":[{"Subtype":"Island"}],"op":"Eq","right":1}},"then":[{"DealDamage":{"to":"You","amount":3}}]}}]}}"#;

/// Spined Sliver's trigger with a target, which "that creature" could name too.
const SPINED_TARGETED: &str = r#"{"Triggered":{"when":{"BecomesBlocked":{"what":[{"Subtype":"Sliver"}]}},"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Continuous":{"affected":"Triggering","mods":[{"ModifyPT":{"power":1,"toughness":1}}],"duration":"UntilEndOfTurn"}}]}}"#;

/// Yorvo's trigger with the second counter on the entering creature.
const YORVO_OTHER: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":[{"Type":"Creature"},"Other",{"ControlledBy":"You"},{"Color":"Green"}],"to":"Battlefield"}},"effects":[{"PutCounters":{"on":"This","counter":"+1/+1"}},{"If":{"condition":{"Compare":{"left":{"Stat":{"of":"Triggering","stat":"Power"}},"op":"Gt","right":{"Stat":{"of":"This","stat":"Power"}}}},"then":[{"PutCounters":{"on":"Triggering","counter":"+1/+1"}}]}}]}}"#;

/// Sabertooth Alley Cat's evasion as a lasting static.
const SABERTOOTH_LASTING: &str = r#"{"Static":{"affected":"This","mods":[{"CantBeBlockedBy":[{"Type":"Creature"},{"Not":{"HasKeyword":"Defender"}}]}]}}"#;

/// Eshki's condition on a creature that enters, which is no spell.
const ESHKI_ENTERS: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":[{"Type":"Creature"},{"ControlledBy":"You"}],"to":"Battlefield"}},"effects":[{"If":{"condition":{"Compare":{"left":{"Stat":{"of":"Triggering","stat":"Power"}},"op":"Ge","right":4}},"then":[{"Draw":{}}]}}]}}"#;

/// Pitchstone Wall's trigger on an opponent's discard.
const PITCHSTONE_OPPONENT: &str = r#"{"Triggered":{"when":{"Discarded":{"by":"Opponents"}},"effects":[{"Pay":{"cost":["SacrificeSelf"],"paid":[{"Move":{"what":"Triggering","to":"Hand"}}]}}]}}"#;

/// Angelic Renewal's trigger on a creature put into any graveyard.
const ANGELIC_ANY: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":[{"Type":"Creature"}],"from":"Battlefield","to":"Graveyard"}},"effects":[{"Pay":{"cost":["SacrificeSelf"],"paid":[{"Move":{"what":"Triggering","to":{"Battlefield":{}}}}]}}]}}"#;

/// One step on the one target.
const DESTROY: &str = r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Destroy":{"what":{"Target":0}}}]}}"#;

/// Mind Whip's tap in your own upkeep.
const MIND_WHIP_YOURS: &str = r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep","whose":"You"}},"effects":[{"Tap":{"what":"Attached"}}]}}"#;

/// A condition on the permanent that is no Case's.
const TAPPED_UPKEEP: &str = r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep","whose":"You"}},"if":{"Compare":{"left":{"Count":["This","Tapped"]},"op":"Ge","right":1}},"effects":[{"Draw":{}}]}}"#;

/// The ability of the JSON.
fn ability(json: &str) -> Ability {
    serde_json::from_str(json).unwrap_or_else(|error| panic!("{json}: {error}"))
}

#[rstest]
#[case::it_was_otherwise(
    CLING_TO_DUST,
    "Exile target card from a graveyard. If it was a creature card, you gain 3 life. Otherwise, you draw a card."
)]
#[case::it_is_one_card(
    SCRIB_NIBBLERS,
    "{T}: Exile the top card of target player's library. If it's a land card, you gain 1 life."
)]
#[case::you_sacrifice(
    SERENDIB_DJINN,
    "At the beginning of your upkeep, sacrifice a land. If you sacrifice an Island this way, this creature deals 3 damage to you."
)]
#[case::you_exiled(
    BONEHOARD_DRACOSAUR,
    "At the beginning of your upkeep, exile the top two cards of your library. You may play them this turn. If you exiled a land card this way, create a 3/1 red Dinosaur creature token. If you exiled a nonland card this way, create a Treasure token."
)]
#[case::to_solve(CASE_OF_THE_CRIMSON_PULSE, "To solve — You have no cards in hand.")]
#[case::solved(
    CASE_OF_THE_CRIMSON_PULSE_2,
    "Solved — At the beginning of your upkeep, discard your hand, then draw two cards."
)]
#[case::instants_and_sorceries(
    CASE_OF_THE_RANSACKED_LAB,
    "To solve — You've cast four or more instant and sorcery spells this turn."
)]
#[case::a_land_for_a_turn_named_again(
    CRAWLING_BARRENS,
    "{4}: Put two +1/+1 counters on ~. Then you may have it become a 0/0 Elemental creature until end of turn. It's still a land."
)]
#[case::creatures_attacked_in_your_turn(
    GATEWAY_EXPRESS,
    "To solve — Three or more creatures attacked this turn."
)]
#[case::you_have_gained(UNEATEN_FEAST, "To solve — You've gained 5 or more life this turn.")]
#[case::typed_trigger_object(
    SPINED_SLIVER,
    "Whenever a Sliver becomes blocked, that Sliver gets +1/+1 until end of turn for each creature blocking it."
)]
#[case::cant_block_it(
    SABERTOOTH_ALLEY_CAT,
    "{1}{R}: Creatures without defender can't block this creature this turn."
)]
#[case::another_counter(
    YORVO_LORD_OF_GARENBRIG,
    "Whenever another green creature you control enters, put a +1/+1 counter on ~. Then if that creature's power is greater than ~'s power, put another +1/+1 counter on ~."
)]
#[case::cast_in_a_main_phase_instead(
    MIGHT_OF_OLD_KROSA,
    "Target creature gets +2/+2 until end of turn. If you cast this spell during your main phase, that creature gets +4/+4 until end of turn instead."
)]
#[case::becomes_with_size_first(
    KELLAN_PLANAR_TRAILBLAZER,
    "{2}{R}: If ~ is a Detective, it becomes a 3/2 Human Faerie Rogue and gains double strike."
)]
#[case::spell_stat(
    ESHKI_TEMURS_ROAR,
    "Whenever you cast a creature spell, put a +1/+1 counter on ~. If that spell's power is 4 or greater, draw a card. If that spell's power is 6 or greater, ~ deals damage equal to ~'s power to each opponent."
)]
#[case::that_creature_after_the_trigger(
    MIND_WHIP,
    "At the beginning of the upkeep of enchanted creature's controller, that player may pay {3}. If they don't, this Aura deals 2 damage to that player and you tap that creature."
)]
#[case::either_base(
    VHATI_IL_DAL,
    "{T}: Until end of turn, target creature has base power 1 or base toughness 1."
)]
#[case::your_card_returns(
    ANGELIC_RENEWAL,
    "Whenever a creature is put into your graveyard from the battlefield, you may sacrifice this enchantment. If you do, return that card to the battlefield."
)]
#[case::the_discarded_card(
    PITCHSTONE_WALL,
    "Whenever you discard a card, you may sacrifice this creature. If you do, return the discarded card from your graveyard to your hand."
)]
#[case::unless_it_attacked(
    INSTILL_FUROR,
    "Enchanted creature has \"At the beginning of your end step, sacrifice this creature unless it attacked this turn.\""
)]
#[case::its_power_is_less(
    SAGE_EYE_AVENGERS,
    "Whenever this creature attacks, you may return target creature to its owner's hand if its power is less than this creature's power."
)]
#[case::still_a_land(
    NISSA_WHO_SHAKES_THE_WORLD,
    "+1: Put three +1/+1 counters on up to one target noncreature land you control. Untap it. It becomes a 0/0 Elemental creature with vigilance and haste that's still a land."
)]
#[case::that_player_loses(
    CARRION_LOCUST,
    "When this creature enters, exile target card from an opponent's graveyard. If it was a creature card, that player loses 1 life."
)]
#[case::subject_once(
    LEGION_LOYALIST,
    "Whenever this creature and at least two other creatures attack, creatures you control gain first strike and trample until end of turn and can't be blocked by creature tokens this turn."
)]
#[case::capital_type(
    REGAL_SLIVER,
    "Sliver creatures you control have \"When this creature enters, Slivers you control get +1/+1 until end of turn if you're the monarch. Otherwise, you become the monarch.\""
)]
#[case::choose_then_the_chosen(
    QUAG_FEAST,
    "Choose target creature, planeswalker, or Vehicle. Mill two cards, then destroy the chosen permanent if its mana value is less than or equal to the number of cards in your graveyard."
)]
#[case::choose_then_that_creature(
    MALAKIR_REBIRTH_MALAKIR_MIRE,
    "Choose target creature. You lose 2 life. Until end of turn, that creature gains \"When this creature dies, return it to the battlefield tapped under its owner's control.\""
)]
#[case::choose_in_a_trigger(
    VENGEFUL_VILLAGERS,
    "Whenever this creature attacks, choose target creature an opponent controls. Tap it, then you may sacrifice an artifact or creature. If you do, put a stun counter on the chosen creature."
)]
fn gn1js3_abilities_write_as_printed(#[case] json: &str, #[case] printed: &str) {
    let texts = written_variants(&ability(json));
    assert!(
        texts.iter().any(|text| same_written_text(text, printed)),
        "{printed} not in {} wordings",
        texts.len()
    );
}

#[rstest]
#[case::many_cards_are_not_it(SCRIB_MANY, "If it's a land card")]
#[case::an_opponents_sacrifice(SERENDIB_OPPONENTS, "If you sacrifice an Island")]
#[case::a_target_could_be_that_creature(SPINED_TARGETED, "that Sliver")]
#[case::a_counter_on_another_object(YORVO_OTHER, "another +1/+1 counter")]
#[case::a_lasting_change_is_not_this_turn(SABERTOOTH_LASTING, "this turn")]
#[case::an_entering_creature_is_no_spell(ESHKI_ENTERS, "If that spell's power")]
#[case::an_opponents_discard(PITCHSTONE_OPPONENT, "from your graveyard to your hand")]
#[case::any_graveyard(ANGELIC_ANY, "return that card to the battlefield.")]
#[case::one_step_on_the_target(DESTROY, "Choose target")]
#[case::your_own_upkeep(MIND_WHIP_YOURS, "tap that creature")]
#[case::no_case(TAPPED_UPKEEP, "Solved")]
#[case::a_land_for_a_turn_is_still_a_land_once(
    CRAWLING_BARRENS,
    "still a land that's still a land"
)]
fn gn1js3_near_misses_are_not_written(#[case] json: &str, #[case] wrong: &str) {
    let texts = written_variants(&ability(json));
    assert!(
        !texts.iter().any(|text| text.contains(wrong)),
        "{wrong} written in {:?}",
        texts.iter().find(|text| text.contains(wrong))
    );
}

#[rstest]
#[case::size_before_the_kind(
    "~ becomes a 3/2 Human Faerie Rogue and gains first strike.",
    "~ has base power and toughness 3/2 and becomes a Human Faerie Rogue and gains first strike.",
    true
)]
#[case::under_a_condition(
    "{2}: If this creature is a Spirit, it becomes a Kithkin Spirit Warrior with base power and toughness 4/4.",
    "{2}: If ~ is a Spirit, it has base power and toughness 4/4 and becomes a Kithkin Spirit Warrior.",
    true
)]
#[case::keywords_after_with(
    "{2}: If this creature is a Warrior, it becomes a Human Spirit Warrior with trample and lifelink.",
    "{2}: If ~ is a Warrior, it becomes a Human Spirit Warrior and gains trample and lifelink.",
    true
)]
#[case::another_size(
    "~ becomes a 3/2 Human Rogue and gains double strike.",
    "~ has base power and toughness 2/3 and becomes a Human Rogue and gains double strike.",
    false
)]
#[case::another_keyword(
    "If ~ is a Spirit, it becomes a Kithkin with flying.",
    "If ~ is a Spirit, it becomes a Kithkin and gains flying and haste.",
    false
)]
#[case::enters_under_your_control(
    "Landfall — Whenever a land enters the battlefield under your control, add one mana of any color.",
    "Landfall — Whenever a land you control enters, add one mana of any color.",
    true
)]
#[case::enters_under_another_control(
    "Whenever a land enters the battlefield under an opponent's control, draw a card.",
    "Whenever a land you control enters, draw a card.",
    false
)]
fn gn1js3_forms_are_one(#[case] printed: &str, #[case] written: &str, #[case] same: bool) {
    assert_eq!(
        same_written_text(written, printed),
        same,
        "{printed} / {written}"
    );
}
