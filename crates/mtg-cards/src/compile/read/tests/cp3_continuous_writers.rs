//! Goal: a static ability's condition reads back before or after its sentence with the object it names as "it", a change of power and toughness reads back counted by any amount ("for each", "where X is", "other", "it" and "them" in the count),, two statics under a condition and its opposite read back as one with "Otherwise", and a continuous effect of a resolving ability reads back with its verbs of change, its duration before or after it, the objects of the trigger event, its types in one phrase and the player gaining control; data with another color, controller, count, comparison, duration, counter, type or player never does.
use super::*;

/// Whether some wording the checker accepts for the rules is the clause.
fn cp3_written(json: &str, clause: &str) -> bool {
    written_variants(&ability(json))
        .iter()
        .any(|wording| same_written_text(wording, clause))
}

const CP3_FISTS_OF_THE_DEMIGOD: &str = r#"{"Static":{"affected":"Attached","mods":[{"ModifyPT":{"power":1,"toughness":1}},{"AddKeyword":"Wither"}],"condition":{"Matches":{"subject":"Attached","selector":[{"Type":"Creature"},{"Color":"Black"}]}}}}"#;
const CP3_FISTS_OF_THE_DEMIGOD_TEXT: &str =
    "As long as enchanted creature is black, it gets +1/+1 and has wither.";
const CP3_KNIGHT_OF_GRACE: &str = r#"{"Static":{"affected":"This","mods":[{"ModifyPT":{"power":1,"toughness":0}}],"condition":{"Compare":{"left":{"Count":[{"Color":"Black"}]},"op":"Ge","right":1}}}}"#;
const CP3_KNIGHT_OF_GRACE_TEXT: &str =
    "This creature gets +1/+0 as long as any player controls a black permanent.";
const CP3_EARTH_RUMBLE_WRESTLERS: &str = r#"{"Static":{"affected":"This","mods":[{"ModifyPT":{"power":1,"toughness":0}},{"AddKeyword":"Trample"}],"condition":{"Compare":{"left":{"Sum":[{"Count":[{"Type":"Creature"},{"Type":"Land"},{"ControlledBy":"You"}]},{"Tally":{"event":"Entered","who":"EachPlayer","filter":[{"Type":"Land"},{"ControlledBy":"You"}]}}]},"op":"Ge","right":1}}}}"#;
const CP3_EARTH_RUMBLE_WRESTLERS_TEXT: &str = "This creature gets +1/+0 and has trample as long as you control a land creature or a land entered the battlefield under your control this turn.";
const CP3_HOMARID: &str = r#"{"Static":{"affected":"This","mods":[{"ModifyPT":{"power":-1,"toughness":-1}}],"condition":{"Matches":{"subject":"This","selector":[{"CounterCount":{"kind":{"Other":"tide"},"op":"Eq","to":1}}]}}}}"#;
const CP3_HOMARID_TEXT: &str =
    "As long as there is exactly one tide counter on this creature, it gets -1/-1.";
const CP3_GOBLIN_CAVES: &str = r#"{"Static":{"affected":{"Each":[{"Type":"Creature"},{"Subtype":"Goblin"}]},"mods":[{"ModifyPT":{"power":0,"toughness":2}}],"condition":{"Compare":{"left":{"Count":[{"Type":"Land"},{"Is":"Attached"},{"Supertype":"Basic"},{"Subtype":"Mountain"}]},"op":"Ge","right":1}}}}"#;
const CP3_GOBLIN_CAVES_TEXT: &str =
    "As long as enchanted land is a basic Mountain, Goblin creatures get +0/+2.";
const CP3_SIDEWINDER_NAGA: &str = r#"{"Static":{"affected":"This","mods":[{"ModifyPT":{"power":1,"toughness":0}},{"AddKeyword":"Trample"}],"condition":{"Any":[{"Compare":{"left":{"Count":[{"Subtype":"Desert"},{"ControlledBy":"You"}]},"op":"Ge","right":1}},{"Compare":{"left":{"Count":[{"Subtype":"Desert"},{"OwnedBy":"You"},{"In":"Graveyard"}]},"op":"Ge","right":1}}]}}}"#;
const CP3_SIDEWINDER_NAGA_TEXT: &str = "As long as you control a Desert or there is a Desert card in your graveyard, this creature gets +1/+0 and has trample.";
const CP3_INCISOR_STEED: &str = r#"{"Static":{"affected":"This","mods":[{"ModifyPT":{"power":3,"toughness":0}}],"condition":{"All":[{"Compare":{"left":{"HighestCounters":{"who":"Opponents","counter":"poison"}},"op":"Ge","right":3}},{"Compare":{"left":{"Count":[{"Type":"Artifact"},{"ControlledBy":"You"}]},"op":"Ge","right":3}}]}}}"#;
const CP3_INCISOR_STEED_TEXT: &str = "Corrupted Metalcraft — As long as you control three or more artifacts and an opponent has three or more poison counters, ~ gets +3/+0.";
const CP3_SWIMMER_IN_NIGHTMARES: &str = r#"{"Static":{"affected":"This","mods":[{"ModifyPT":{"power":3,"toughness":0}}],"condition":{"Compare":{"left":{"Largest":{"who":"EachPlayer","of":[{"In":"Graveyard"},{"OwnedBy":"You"}]}},"op":"Ge","right":10}}}}"#;
const CP3_SWIMMER_IN_NIGHTMARES_TEXT: &str =
    "This creature gets +3/+0 as long as there are ten or more cards in a single graveyard.";
const CP3_COAT_OF_ARMS: &str = r#"{"Static":{"affected":{"Each":[{"Type":"Creature"}]},"mods":[{"ModifyPT":{"power":{"Count":[{"Type":"Creature"},{"SharesSubtype":"Affected"},{"Not":{"Is":"Affected"}}]},"toughness":{"Count":[{"Type":"Creature"},{"SharesSubtype":"Affected"},{"Not":{"Is":"Affected"}}]}}}]}}"#;
const CP3_COAT_OF_ARMS_TEXT: &str = "Each creature gets +1/+1 for each other creature on the battlefield that shares at least one creature type with it.";
const CP3_DEATHS_APPROACH: &str = r#"{"Static":{"affected":"Attached","mods":[{"ModifyPT":{"power":{"Times":{"by":-1,"of":{"Count":[{"Type":"Creature"},{"OwnedBy":{"ControllerOf":"Attached"}},{"In":"Graveyard"}]}}},"toughness":{"Times":{"by":-1,"of":{"Count":[{"Type":"Creature"},{"OwnedBy":{"ControllerOf":"Attached"}},{"In":"Graveyard"}]}}}}}]}}"#;
const CP3_DEATHS_APPROACH_TEXT: &str = "Enchanted creature gets -X/-X, where X is the number of creature cards in its controller's graveyard.";
const CP3_MORAUG_FURY_OF_AKOUM: &str = r#"{"Static":{"affected":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]},"mods":[{"ModifyPT":{"power":{"Tally":{"event":"Attacked","who":"EachPlayer","filter":[{"Is":"Affected"}]}},"toughness":0}}]}}"#;
const CP3_MORAUG_FURY_OF_AKOUM_TEXT: &str =
    "Each creature you control gets +1/+0 for each time it has attacked this turn.";
const CP3_NEPHILIM_EPOCHAL: &str = r#"{"Static":{"affected":{"Each":[{"Subtype":"Nephilim"},{"ControlledBy":"You"}]},"mods":[{"ModifyPT":{"power":{"Sum":[{"Count":[{"Subtype":"Nephilim"},{"ControlledBy":"You"}]},-1]},"toughness":{"Sum":[{"Count":[{"Subtype":"Nephilim"},{"ControlledBy":"You"}]},-1]}}},{"CantBeBlockedBy":[{"Type":"Creature"},{"Compare":{"stat":"Colors","op":"Eq","to":1}}]}]}}"#;
const CP3_NEPHILIM_EPOCHAL_TEXT: &str = "Nephilim you control get +1/+1 for each other Nephilim you control and can't be blocked by monocolored creatures.";
const CP3_TOXRILL_THE_CORROSIVE: &str = r#"{"Static":{"affected":{"Each":[{"Type":"Creature"},{"Not":{"ControlledBy":"You"}}]},"mods":[{"ModifyPT":{"power":{"Times":{"by":-1,"of":{"Counters":{"on":"Affected","counter":{"Other":"slime"}}}}},"toughness":{"Times":{"by":-1,"of":{"Counters":{"on":"Affected","counter":{"Other":"slime"}}}}}}}]}}"#;
const CP3_TOXRILL_THE_CORROSIVE_TEXT: &str =
    "Creatures you don't control get -1/-1 for each slime counter on them.";
const CP3_WITH_GREAT_POWER: &str = r#"{"Static":{"affected":"Attached","mods":[{"ModifyPT":{"power":{"Times":{"by":2,"of":{"Count":[{"AnyOf":[{"Subtype":"Aura"},{"Subtype":"Equipment"}]},{"AttachedTo":{"Each":[{"Type":"Creature"},{"Is":"Attached"}]}}]}}},"toughness":{"Times":{"by":2,"of":{"Count":[{"AnyOf":[{"Subtype":"Aura"},{"Subtype":"Equipment"}]},{"AttachedTo":{"Each":[{"Type":"Creature"},{"Is":"Attached"}]}}]}}}}}]}}"#;
const CP3_WITH_GREAT_POWER_TEXT: &str =
    "Enchanted creature gets +2/+2 for each Aura and Equipment attached to it.";
const CP3_ABERRANT_MANAWURM: &str = r#"{"Triggered":{"when":{"SpellCast":{"what":[{"AnyOf":[{"Type":"Instant"},{"Type":"Sorcery"}]}],"by":"You"}},"effects":[{"Continuous":{"affected":"This","mods":[{"ModifyPT":{"power":{"Stat":{"of":"Triggering","stat":"ManaSpent"}},"toughness":0}}],"duration":"UntilEndOfTurn"}}]}}"#;
const CP3_ABERRANT_MANAWURM_TEXT: &str = "Whenever you cast an instant or sorcery spell, this creature gets +X/+0 until end of turn, where X is the amount of mana spent to cast that spell.";
const CP3_SIGIL_OF_VALOR: &str = r#"{"Triggered":{"when":{"AttacksAlone":{"what":[{"Is":"Attached"}]}},"effects":[{"Continuous":{"affected":"Triggering","mods":[{"ModifyPT":{"power":{"Count":[{"Type":"Creature"},{"ControlledBy":"You"},{"Not":{"Is":"Triggering"}}]},"toughness":{"Count":[{"Type":"Creature"},{"ControlledBy":"You"},{"Not":{"Is":"Triggering"}}]}}}],"duration":"UntilEndOfTurn"}}]}}"#;
const CP3_SIGIL_OF_VALOR_TEXT: &str = "Whenever equipped creature attacks alone, it gets +1/+1 until end of turn for each other creature you control.";
const CP3_BANEBLADE_SCOUNDREL_BANECLAW_MARAUDER: &str = r#"{"Triggered":{"when":{"BecomesBlocked":{"what":["This"]}},"effects":[{"Continuous":{"affected":{"Each":[{"Type":"Creature"},{"Blocks":"This"}]},"mods":[{"ModifyPT":{"power":-1,"toughness":-1}}],"duration":"UntilEndOfTurn"}}]}}"#;
const CP3_BANEBLADE_SCOUNDREL_BANECLAW_MARAUDER_TEXT: &str = "Whenever this creature becomes blocked, each creature blocking it gets -1/-1 until end of turn.";
const CP3_ORDER_OF_THE_MIRROR_ORDER_OF_THE_ALABASTER_HOST: &str = r#"{"Triggered":{"when":{"BecomesBlocked":{"what":["This"],"by":[{"Type":"Creature"}]}},"effects":[{"Continuous":{"affected":"Dealer","mods":[{"ModifyPT":{"power":-1,"toughness":-1}}],"duration":"UntilEndOfTurn"}}]}}"#;
const CP3_ORDER_OF_THE_MIRROR_ORDER_OF_THE_ALABASTER_HOST_TEXT: &str = "Whenever this creature becomes blocked by a creature, the blocking creature gets -1/-1 until end of turn.";
const CP3_CONTESTED_WAR_ZONE: &str = r#"{"Triggered":{"when":{"DealsDamage":{"source":[{"Type":"Creature"}],"to":"You","combat":true}},"effects":[{"Continuous":{"affected":"This","mods":[{"SetController":{"ControllerOf":"Dealer"}}],"duration":"Forever"}}]}}"#;
const CP3_CONTESTED_WAR_ZONE_TEXT: &str = "Whenever a creature deals combat damage to you, that creature's controller gains control of this land.";
const CP3_DROOLING_OGRE: &str = r#"{"Triggered":{"when":{"SpellCast":{"what":[{"Type":"Artifact"}]}},"effects":[{"Continuous":{"affected":"This","mods":[{"SetController":"Triggering"}],"duration":"Forever"}}]}}"#;
const CP3_DROOLING_OGRE_TEXT: &str =
    "Whenever a player casts an artifact spell, that player gains control of this creature.";
const CP3_FRACTURED_LOYALTY: &str = r#"{"Triggered":{"when":{"BecomesTarget":{"what":[{"Is":"Attached"}]}},"effects":[{"Continuous":{"affected":"TriggeringFirst","mods":[{"SetController":{"ControllerOf":"Dealer"}}],"duration":"Forever"}}]}}"#;
const CP3_FRACTURED_LOYALTY_TEXT: &str = "Whenever enchanted creature becomes the target of a spell or ability, that spell or ability's controller gains control of that creature.";
const CP3_EXTRACTION_SPECIALIST: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"targets":[{"what":{"Object":[{"Type":"Creature"},{"OwnedBy":"You"},{"Compare":{"stat":"ManaValue","op":"Le","to":2}},{"In":"Graveyard"}]}}],"effects":[{"Move":{"what":{"Target":0},"to":{"Battlefield":{}}}},{"Continuous":{"affected":{"Target":0},"mods":["CantAttack","CantBlock"],"duration":"WhileYouControlSource"}}]}}"#;
const CP3_EXTRACTION_SPECIALIST_TEXT: &str = "When this creature enters, return target creature card with mana value 2 or less from your graveyard to the battlefield. That creature can't attack or block for as long as you control this creature.";
const CP3_FLUMMOXED_CYCLOPS: &str = r#"{"Triggered":{"when":{"GroupAttacks":{"as_one":true,"what":[{"Type":"Creature"},{"ControlledBy":"Opponents"}],"at_least":2}},"effects":[{"Continuous":{"affected":"This","mods":["CantBlock"],"duration":"UntilEndOfCombat"}}]}}"#;
const CP3_FLUMMOXED_CYCLOPS_TEXT: &str = "Whenever two or more creatures your opponents control attack, this creature can't block this combat.";
const CP3_SOMNOPHORE: &str = r#"{"Triggered":{"when":{"DealsDamage":{"source":["This"],"to":"EachPlayer"}},"targets":[{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"Triggering"}]}}],"effects":[{"Tap":{"what":{"Target":0}}},{"Continuous":{"affected":{"Target":0},"mods":["DoesntUntap"],"duration":"WhileSourceOnBattlefield"}}]}}"#;
const CP3_SOMNOPHORE_TEXT: &str = "Whenever this creature deals damage to a player, tap target creature that player controls. That creature doesn't untap during its controller's untap step for as long as this creature remains on the battlefield.";
const CP3_SHIELD_BROKER: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"targets":[{"what":{"Object":[{"Type":"Creature"},{"Not":"Commander"},{"Not":{"ControlledBy":"You"}}]}}],"effects":[{"PutCounters":{"on":{"Target":0},"counter":{"Other":"shield"}}},{"Continuous":{"affected":{"Target":0},"mods":[{"SetController":"You"}],"duration":{"WhileHasCounter":{"Other":"shield"}}}}]}}"#;
const CP3_SHIELD_BROKER_TEXT: &str = "When this creature enters, put a shield counter on target noncommander creature you don't control. You gain control of that creature for as long as it has a shield counter on it.";
const CP3_THE_WRETCHED: &str = r#"{"Triggered":{"when":{"StepBegins":{"step":"EndCombat"}},"effects":[{"Continuous":{"affected":{"Each":[{"Type":"Creature"},{"Blocks":"This"}]},"mods":[{"SetController":"You"}],"duration":"WhileYouControlSource"}}]}}"#;
const CP3_THE_WRETCHED_TEXT: &str = "At end of combat, gain control of all creatures blocking this creature for as long as you control this creature.";
const CP3_SEALOCK_MONSTER: &str = r#"{"Triggered":{"when":{"BecomesMonstrous":{"what":["This"]}},"targets":[{"what":{"Object":[{"Type":"Land"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"AddSubtype":"Island"}],"duration":"Forever"}}]}}"#;
const CP3_SEALOCK_MONSTER_TEXT: &str = "When this creature becomes monstrous, target land becomes an Island in addition to its other types.";
const CP3_SARKHAN_DRAGON_ASCENDANT: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":[{"Subtype":"Dragon"},{"ControlledBy":"You"}],"to":"Battlefield"}},"effects":[{"PutCounters":{"on":"This","counter":"+1/+1"}},{"Continuous":{"affected":"This","mods":[{"AddSubtype":"Dragon"},{"AddKeyword":"Flying"}],"duration":"UntilEndOfTurn"}}]}}"#;
const CP3_SARKHAN_DRAGON_ASCENDANT_TEXT: &str = "Whenever a Dragon you control enters, put a +1/+1 counter on ~. Until end of turn, ~ becomes a Dragon in addition to his other types and gains flying.";
const CP3_THE_THANOS_COPTER: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"effects":[{"Continuous":{"affected":{"Each":[{"Subtype":"Vehicle"},{"ControlledBy":"You"}]},"mods":[{"AddType":"Creature"},{"AddType":"Artifact"}],"duration":"UntilEndOfTurn"}}]}}"#;
const CP3_THE_THANOS_COPTER_TEXT: &str =
    "When ~ enters, Vehicles you control become artifact creatures until end of turn.";
const CP3_OTHER_COLOR_MISS: &str = r#"{"Static":{"affected":"Attached","mods":[{"ModifyPT":{"power":1,"toughness":1}},{"AddKeyword":"Wither"}],"condition":{"Matches":{"subject":"Attached","selector":[{"Type":"Creature"},{"Color":"Green"}]}}}}"#;
const CP3_AN_OPPONENT_CONTROLS_MISS: &str = r#"{"Static":{"affected":"This","mods":[{"ModifyPT":{"power":1,"toughness":0}}],"condition":{"Compare":{"left":{"Count":[{"Color":"Black"},{"ControlledBy":"Opponents"}]},"op":"Ge","right":1}}}}"#;
const CP3_ONE_OR_MORE_COUNTERS_MISS: &str = r#"{"Static":{"affected":"This","mods":[{"ModifyPT":{"power":-1,"toughness":-1}}],"condition":{"Matches":{"subject":"This","selector":[{"CounterCount":{"kind":{"Other":"tide"},"op":"Ge","to":1}}]}}}}"#;
const CP3_AN_OPPONENTS_GRAVEYARD_MISS: &str = r#"{"Static":{"affected":"This","mods":[{"ModifyPT":{"power":3,"toughness":0}}],"condition":{"Compare":{"left":{"Largest":{"who":"Opponents","of":[{"In":"Graveyard"},{"OwnedBy":"You"}]}},"op":"Ge","right":10}}}}"#;
const CP3_NOT_OTHER_MISS: &str = r#"{"Static":{"affected":{"Each":[{"Type":"Creature"}]},"mods":[{"ModifyPT":{"power":{"Count":[{"Type":"Creature"},{"SharesSubtype":"Affected"},{"Type":"Creature"}]},"toughness":{"Count":[{"Type":"Creature"},{"SharesSubtype":"Affected"},{"Type":"Creature"}]}}}]}}"#;
const CP3_YOUR_GRAVEYARD_MISS: &str = r#"{"Static":{"affected":"Attached","mods":[{"ModifyPT":{"power":{"Times":{"by":-1,"of":{"Count":[{"Type":"Creature"},{"OwnedBy":"You"},{"In":"Graveyard"}]}}},"toughness":{"Times":{"by":-1,"of":{"Count":[{"Type":"Creature"},{"OwnedBy":"You"},{"In":"Graveyard"}]}}}}}]}}"#;
const CP3_EACH_CREATURE_ATTACKED_MISS: &str = r#"{"Static":{"affected":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]},"mods":[{"ModifyPT":{"power":{"Tally":{"event":"Attacked","who":"You","filter":[{"Type":"Creature"}]}},"toughness":0}}]}}"#;
const CP3_UNTIL_YOUR_NEXT_TURN_MISS: &str = r#"{"Triggered":{"when":{"BecomesBlocked":{"what":["This"]}},"effects":[{"Continuous":{"affected":{"Each":[{"Type":"Creature"},{"Blocks":"This"}]},"mods":[{"ModifyPT":{"power":-1,"toughness":-1}}],"duration":"UntilYourNextTurn"}}]}}"#;
const CP3_THAT_CREATURE_NOT_BLOCKING_MISS: &str = r#"{"Triggered":{"when":{"BecomesBlocked":{"what":["This"],"by":[{"Type":"Creature"}]}},"effects":[{"Continuous":{"affected":"Triggering","mods":[{"ModifyPT":{"power":-1,"toughness":-1}}],"duration":"UntilEndOfTurn"}}]}}"#;
const CP3_THAT_PLAYER_NOT_CONTROLLER_MISS: &str = r#"{"Triggered":{"when":{"DealsDamage":{"source":[{"Type":"Creature"}],"to":"You","combat":true}},"effects":[{"Continuous":{"affected":"This","mods":[{"SetController":"Triggering"}],"duration":"Forever"}}]}}"#;
const CP3_YOU_GAIN_CONTROL_MISS: &str = r#"{"Triggered":{"when":{"SpellCast":{"what":[{"Type":"Artifact"}]}},"effects":[{"Continuous":{"affected":"This","mods":[{"SetController":"You"}],"duration":"Forever"}}]}}"#;
const CP3_YOU_GAIN_CONTROL_OF_IT_MISS: &str = r#"{"Triggered":{"when":{"BecomesTarget":{"what":[{"Is":"Attached"}]}},"effects":[{"Continuous":{"affected":"TriggeringFirst","mods":[{"SetController":"You"}],"duration":"Forever"}}]}}"#;
const CP3_WHILE_ON_BATTLEFIELD_MISS: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"targets":[{"what":{"Object":[{"Type":"Creature"},{"OwnedBy":"You"},{"Compare":{"stat":"ManaValue","op":"Le","to":2}},{"In":"Graveyard"}]}}],"effects":[{"Move":{"what":{"Target":0},"to":{"Battlefield":{}}}},{"Continuous":{"affected":{"Target":0},"mods":["CantAttack","CantBlock"],"duration":"WhileSourceOnBattlefield"}}]}}"#;
const CP3_THIS_TURN_MISS: &str = r#"{"Triggered":{"when":{"GroupAttacks":{"what":[{"Type":"Creature"},{"ControlledBy":"Opponents"}],"at_least":2}},"effects":[{"Continuous":{"affected":"This","mods":["CantBlock"],"duration":"UntilEndOfTurn"}}]}}"#;
const CP3_OTHER_COUNTER_MISS: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"targets":[{"what":{"Object":[{"Type":"Creature"},{"Not":"Commander"},{"Not":{"ControlledBy":"You"}}]}}],"effects":[{"PutCounters":{"on":{"Target":0},"counter":{"Other":"stun"}}},{"Continuous":{"affected":{"Target":0},"mods":[{"SetController":"You"}],"duration":{"WhileHasCounter":{"Other":"stun"}}}}]}}"#;
const CP3_OTHER_LAND_TYPE_MISS: &str = r#"{"Triggered":{"when":{"BecomesMonstrous":{"what":["This"]}},"targets":[{"what":{"Object":[{"Type":"Land"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"AddSubtype":"Swamp"}],"duration":"Forever"}}]}}"#;
const CP3_CREATURES_ONLY_MISS: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"effects":[{"Continuous":{"affected":{"Each":[{"Subtype":"Vehicle"},{"ControlledBy":"You"}]},"mods":[{"AddType":"Creature"}],"duration":"UntilEndOfTurn"}}]}}"#;

const CP3_TEZZERET: &str = r#"{"Loyalty":{"cost":"Zero","targets":[{"what":{"Object":[{"Type":"Artifact"},{"ControlledBy":"You"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"SetPT":{"power":5,"toughness":5}},{"AddType":"Creature"}],"duration":"UntilYourNextTurn"}}]}}"#;
const CP3_TEZZERET_TEXT: &str = "0: Until your next turn, target artifact you control becomes a 5/5 creature in addition to its other types.";
const CP3_NISSA_VITAL_FORCE: &str = r#"{"Loyalty":{"cost":{"Plus":1},"targets":[{"what":{"Object":[{"Type":"Land"},{"ControlledBy":"You"}]}}],"effects":[{"Untap":{"what":{"Target":0}}},{"Continuous":{"affected":{"Target":0},"mods":[{"SetPT":{"power":5,"toughness":5}},{"AddSubtype":"Elemental"},{"AddType":"Creature"},{"AddKeyword":"Haste"}],"duration":"UntilYourNextTurn"}}]}}"#;
const CP3_NISSA_VITAL_FORCE_TEXT: &str = "+1: Untap target land you control. Until your next turn, it becomes a 5/5 Elemental creature with haste. It's still a land.";

const CP3_VIHAAN: &str = r#"{"Triggered":{"when":{"StepBegins":{"step":"BeginCombat","whose":"You"}},"effects":[{"May":{"effects":[{"Continuous":{"affected":{"Each":[{"Subtype":"Treasure"},{"ControlledBy":"You"}]},"mods":[{"AddType":"Artifact"},{"AddType":"Creature"},{"AddSubtype":"Construct"},{"AddSubtype":"Assassin"},{"SetPT":{"power":3,"toughness":3}}],"duration":"UntilEndOfTurn"}}]}}]}}"#;
const CP3_VIHAAN_TEXT: &str = "At the beginning of combat on your turn, you may have Treasures you control become 3/3 Construct Assassin artifact creatures in addition to their other types until end of turn.";
const CP3_VIHAAN_SET_TEXT: &str = "At the beginning of combat on your turn, you may have Treasures you control become 3/3 Construct Assassin artifact creatures until end of turn.";

const CP3_MYOJIN: &str = r#"{"Static":{"affected":"This","mods":[{"AddKeyword":"Indestructible"}],"condition":{"Matches":{"subject":"This","selector":[{"HasCounter":{"Other":"divinity"}}]}}}}"#;
const CP3_MYOJIN_TEXT: &str = "~ has indestructible as long as it has a divinity counter on it.";
const CP3_MYOJIN_TWO_TEXT: &str =
    "~ has indestructible as long as it has two or more divinity counters on it.";
const CP3_ZHAO: &str = r#"{"Static":{"affected":{"Each":[{"Type":"Land"},{"Not":{"Supertype":"Basic"}}]},"mods":[{"SetLandTypes":["Mountain"]}],"condition":{"Compare":{"left":{"Count":["This",{"HasCounter":{"Other":"conqueror"}}]},"op":"Ge","right":1}}}}"#;
const CP3_ZHAO_TEXT: &str =
    "As long as ~ has a conqueror counter on him, nonbasic lands are Mountains.";
const CP3_ZHAO_OTHER_TEXT: &str =
    "As long as ~ has a shield counter on him, nonbasic lands are Mountains.";

const CP3_STATION: &str = r#"{"Static":{"affected":"This","mods":[{"AddKeyword":"Flying"}],"condition":{"Compare":{"left":{"Counters":{"on":"This","counter":"charge"}},"op":"Ge","right":8}}}}"#;
const CP3_STATION_TEXT: &str =
    "~ has flying as long as it has eight or more charge counters on it.";
const CP3_VEHICLES: &str = r#"{"Spell":{"effects":[{"Continuous":{"affected":{"Each":[{"Subtype":"Vehicle"},{"ControlledBy":"You"}]},"mods":[{"SetPT":{"power":3,"toughness":3}},{"AddType":"Creature"}],"duration":"UntilEndOfTurn"}}]}}"#;
const CP3_VEHICLES_TEXT: &str =
    "Vehicles you control become 3/3 creatures that are still lands until end of turn.";

const CP3_LAND_ANIMATED: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"targets":[{"what":{"Object":[{"Type":"Land"},{"ControlledBy":"You"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"SetPT":{"power":3,"toughness":3}},{"AddSubtype":"Elemental"},{"AddType":"Creature"}],"duration":"UntilEndOfTurn"}}]}}"#;
const CP3_LAND_ANIMATED_TEXT: &str = "When this creature enters, target land you control becomes a 3/3 Elemental creature until end of turn. It's still a land.";
const CP3_LAND_ANIMATED_BARE_TEXT: &str = "When this creature enters, target land you control becomes a 3/3 Elemental creature until end of turn.";

#[rstest]
#[case::leading_condition_it(CP3_FISTS_OF_THE_DEMIGOD, CP3_FISTS_OF_THE_DEMIGOD_TEXT)]
#[case::any_player_controls(CP3_KNIGHT_OF_GRACE, CP3_KNIGHT_OF_GRACE_TEXT)]
#[case::or_entered_this_turn(CP3_EARTH_RUMBLE_WRESTLERS, CP3_EARTH_RUMBLE_WRESTLERS_TEXT)]
#[case::exactly_one_counter(CP3_HOMARID, CP3_HOMARID_TEXT)]
#[case::basic_land_type(CP3_GOBLIN_CAVES, CP3_GOBLIN_CAVES_TEXT)]
#[case::control_or_graveyard(CP3_SIDEWINDER_NAGA, CP3_SIDEWINDER_NAGA_TEXT)]
#[case::both_parts_either_order(CP3_INCISOR_STEED, CP3_INCISOR_STEED_TEXT)]
#[case::single_graveyard(CP3_SWIMMER_IN_NIGHTMARES, CP3_SWIMMER_IN_NIGHTMARES_TEXT)]
#[case::other_sharing_a_type(CP3_COAT_OF_ARMS, CP3_COAT_OF_ARMS_TEXT)]
#[case::x_in_its_controllers_graveyard(CP3_DEATHS_APPROACH, CP3_DEATHS_APPROACH_TEXT)]
#[case::times_it_attacked(CP3_MORAUG_FURY_OF_AKOUM, CP3_MORAUG_FURY_OF_AKOUM_TEXT)]
#[case::other_of_the_group(CP3_NEPHILIM_EPOCHAL, CP3_NEPHILIM_EPOCHAL_TEXT)]
#[case::counters_on_them(CP3_TOXRILL_THE_CORROSIVE, CP3_TOXRILL_THE_CORROSIVE_TEXT)]
#[case::auras_and_equipment_attached(CP3_WITH_GREAT_POWER, CP3_WITH_GREAT_POWER_TEXT)]
#[case::mana_spent(CP3_ABERRANT_MANAWURM, CP3_ABERRANT_MANAWURM_TEXT)]
#[case::other_in_a_trigger(CP3_SIGIL_OF_VALOR, CP3_SIGIL_OF_VALOR_TEXT)]
#[case::each_creature_blocking_it(
    CP3_BANEBLADE_SCOUNDREL_BANECLAW_MARAUDER,
    CP3_BANEBLADE_SCOUNDREL_BANECLAW_MARAUDER_TEXT
)]
#[case::the_blocking_creature(
    CP3_ORDER_OF_THE_MIRROR_ORDER_OF_THE_ALABASTER_HOST,
    CP3_ORDER_OF_THE_MIRROR_ORDER_OF_THE_ALABASTER_HOST_TEXT
)]
#[case::that_creatures_controller_gains_control(
    CP3_CONTESTED_WAR_ZONE,
    CP3_CONTESTED_WAR_ZONE_TEXT
)]
#[case::that_player_gains_control(CP3_DROOLING_OGRE, CP3_DROOLING_OGRE_TEXT)]
#[case::spell_or_abilitys_controller(CP3_FRACTURED_LOYALTY, CP3_FRACTURED_LOYALTY_TEXT)]
#[case::while_you_control_source(CP3_EXTRACTION_SPECIALIST, CP3_EXTRACTION_SPECIALIST_TEXT)]
#[case::this_combat(CP3_FLUMMOXED_CYCLOPS, CP3_FLUMMOXED_CYCLOPS_TEXT)]
#[case::doesnt_untap_while_on_battlefield(CP3_SOMNOPHORE, CP3_SOMNOPHORE_TEXT)]
#[case::while_it_has_a_counter(CP3_SHIELD_BROKER, CP3_SHIELD_BROKER_TEXT)]
#[case::all_creatures_blocking(CP3_THE_WRETCHED, CP3_THE_WRETCHED_TEXT)]
#[case::becomes_in_addition(CP3_SEALOCK_MONSTER, CP3_SEALOCK_MONSTER_TEXT)]
#[case::until_end_of_turn_before(CP3_SARKHAN_DRAGON_ASCENDANT, CP3_SARKHAN_DRAGON_ASCENDANT_TEXT)]
#[case::land_still_a_land(CP3_LAND_ANIMATED, CP3_LAND_ANIMATED_TEXT)]
#[case::creature_in_addition(CP3_TEZZERET, CP3_TEZZERET_TEXT)]
#[case::still_a_land_after_the_duration(CP3_NISSA_VITAL_FORCE, CP3_NISSA_VITAL_FORCE_TEXT)]
#[case::you_may_have_a_group(CP3_VIHAAN, CP3_VIHAAN_TEXT)]
#[case::it_has_a_counter(CP3_MYOJIN, CP3_MYOJIN_TEXT)]
#[case::a_counter_on_him(CP3_ZHAO, CP3_ZHAO_TEXT)]
fn cp3_writes_the_print(#[case] json: &str, #[case] clause: &str) {
    assert!(cp3_written(json, clause), "{clause}");
}

#[rstest]
#[case::other_color(CP3_OTHER_COLOR_MISS, CP3_FISTS_OF_THE_DEMIGOD_TEXT)]
#[case::an_opponent_controls(CP3_AN_OPPONENT_CONTROLS_MISS, CP3_KNIGHT_OF_GRACE_TEXT)]
#[case::one_or_more_counters(CP3_ONE_OR_MORE_COUNTERS_MISS, CP3_HOMARID_TEXT)]
#[case::an_opponents_graveyard(CP3_AN_OPPONENTS_GRAVEYARD_MISS, CP3_SWIMMER_IN_NIGHTMARES_TEXT)]
#[case::not_other(CP3_NOT_OTHER_MISS, CP3_COAT_OF_ARMS_TEXT)]
#[case::your_graveyard(CP3_YOUR_GRAVEYARD_MISS, CP3_DEATHS_APPROACH_TEXT)]
#[case::each_creature_attacked(CP3_EACH_CREATURE_ATTACKED_MISS, CP3_MORAUG_FURY_OF_AKOUM_TEXT)]
#[case::until_your_next_turn(
    CP3_UNTIL_YOUR_NEXT_TURN_MISS,
    CP3_BANEBLADE_SCOUNDREL_BANECLAW_MARAUDER_TEXT
)]
#[case::that_creature_not_blocking(
    CP3_THAT_CREATURE_NOT_BLOCKING_MISS,
    CP3_ORDER_OF_THE_MIRROR_ORDER_OF_THE_ALABASTER_HOST_TEXT
)]
#[case::that_player_not_controller(
    CP3_THAT_PLAYER_NOT_CONTROLLER_MISS,
    CP3_CONTESTED_WAR_ZONE_TEXT
)]
#[case::you_gain_control(CP3_YOU_GAIN_CONTROL_MISS, CP3_DROOLING_OGRE_TEXT)]
#[case::you_gain_control_of_it(CP3_YOU_GAIN_CONTROL_OF_IT_MISS, CP3_FRACTURED_LOYALTY_TEXT)]
#[case::while_on_battlefield(CP3_WHILE_ON_BATTLEFIELD_MISS, CP3_EXTRACTION_SPECIALIST_TEXT)]
#[case::this_turn(CP3_THIS_TURN_MISS, CP3_FLUMMOXED_CYCLOPS_TEXT)]
#[case::other_counter(CP3_OTHER_COUNTER_MISS, CP3_SHIELD_BROKER_TEXT)]
#[case::other_land_type(CP3_OTHER_LAND_TYPE_MISS, CP3_SEALOCK_MONSTER_TEXT)]
#[case::creatures_only(CP3_CREATURES_ONLY_MISS, CP3_THE_THANOS_COPTER_TEXT)]
#[case::types_added_not_set(CP3_THE_THANOS_COPTER, CP3_THE_THANOS_COPTER_TEXT)]
#[case::land_without_still(CP3_LAND_ANIMATED, CP3_LAND_ANIMATED_BARE_TEXT)]
#[case::group_types_set(CP3_VIHAAN, CP3_VIHAAN_SET_TEXT)]
#[case::two_counters(CP3_MYOJIN, CP3_MYOJIN_TWO_TEXT)]
#[case::station_counters(CP3_STATION, CP3_STATION_TEXT)]
#[case::still_lands_of_non_lands(CP3_VEHICLES, CP3_VEHICLES_TEXT)]
#[case::other_counter_on_him(CP3_ZHAO, CP3_ZHAO_OTHER_TEXT)]
fn cp3_near_misses_stay_apart(#[case] json: &str, #[case] clause: &str) {
    assert!(!cp3_written(json, clause), "{clause}");
}

const CP3_PHYREXIAN_BOON_BLACK: &str = r#"{"Static":{"affected":"Attached","mods":[{"ModifyPT":{"power":2,"toughness":1}}],"condition":{"Matches":{"subject":"Attached","selector":[{"Type":"Creature"},{"Color":"Black"}]}}}}"#;
const CP3_PHYREXIAN_BOON_OTHERWISE: &str = r#"{"Static":{"affected":"Attached","mods":[{"ModifyPT":{"power":-1,"toughness":-2}}],"condition":{"Matches":{"subject":"Attached","selector":[{"Type":"Creature"},{"Not":{"Color":"Black"}}]}}}}"#;
const CP3_PHYREXIAN_BOON_NOT_WHITE: &str = r#"{"Static":{"affected":"Attached","mods":[{"ModifyPT":{"power":-1,"toughness":-2}}],"condition":{"Matches":{"subject":"Attached","selector":[{"Type":"Creature"},{"Not":{"Color":"White"}}]}}}}"#;
const CP3_PHYREXIAN_BOON_TEXT: &str =
    "Enchanted creature gets +2/+1 as long as it's black. Otherwise, it gets -1/-2.";
const CP3_TAHNGARTHS_RAGE_ATTACKING: &str = r#"{"Static":{"affected":"Attached","mods":[{"ModifyPT":{"power":3,"toughness":0}}],"condition":{"Matches":{"subject":"Attached","selector":[{"Type":"Creature"},"Attacking"]}}}}"#;
const CP3_TAHNGARTHS_RAGE_OTHERWISE: &str = r#"{"Static":{"affected":"Attached","mods":[{"ModifyPT":{"power":-2,"toughness":-1}}],"condition":{"Matches":{"subject":"Attached","selector":[{"Type":"Creature"},{"Not":"Attacking"}]}}}}"#;
const CP3_TAHNGARTHS_RAGE_TEXT: &str =
    "Enchanted creature gets +3/+0 as long as it's attacking. Otherwise, it gets -2/-1.";
const CP3_MISHRAS_DOMINATION_YOURS: &str = r#"{"Static":{"affected":"Attached","mods":[{"ModifyPT":{"power":2,"toughness":2}}],"condition":{"Compare":{"left":{"Count":[{"Is":"Attached"},{"ControlledBy":"You"}]},"op":"Ge","right":1}}}}"#;
const CP3_MISHRAS_DOMINATION_OTHERWISE: &str = r#"{"Static":{"affected":"Attached","mods":["CantBlock"],"condition":{"Compare":{"left":{"Count":[{"Is":"Attached"},{"Not":{"ControlledBy":"You"}}]},"op":"Ge","right":1}}}}"#;
const CP3_MISHRAS_DOMINATION_OPPONENTS: &str = r#"{"Static":{"affected":"Attached","mods":["CantBlock"],"condition":{"Compare":{"left":{"Count":[{"Is":"Attached"},{"ControlledBy":"Opponents"}]},"op":"Ge","right":1}}}}"#;
const CP3_MISHRAS_DOMINATION_TEXT: &str =
    "As long as you control enchanted creature, it gets +2/+2. Otherwise, it can't block.";

/// Whether some wording of the two statics as one sentence is the clause.
fn cp3_pair_written(first: &str, second: &str, clause: &str) -> bool {
    crate::compile::read::static_pair_texts(&ability(first), &ability(second))
        .iter()
        .any(|wording| same_written_text(wording, clause))
}

#[rstest]
#[case::color(
    CP3_PHYREXIAN_BOON_BLACK,
    CP3_PHYREXIAN_BOON_OTHERWISE,
    CP3_PHYREXIAN_BOON_TEXT,
    true
)]
#[case::other_color(
    CP3_PHYREXIAN_BOON_BLACK,
    CP3_PHYREXIAN_BOON_NOT_WHITE,
    CP3_PHYREXIAN_BOON_TEXT,
    false
)]
#[case::state(
    CP3_TAHNGARTHS_RAGE_ATTACKING,
    CP3_TAHNGARTHS_RAGE_OTHERWISE,
    CP3_TAHNGARTHS_RAGE_TEXT,
    true
)]
#[case::controller(
    CP3_MISHRAS_DOMINATION_YOURS,
    CP3_MISHRAS_DOMINATION_OTHERWISE,
    CP3_MISHRAS_DOMINATION_TEXT,
    true
)]
#[case::opponent_controls(
    CP3_MISHRAS_DOMINATION_YOURS,
    CP3_MISHRAS_DOMINATION_OPPONENTS,
    CP3_MISHRAS_DOMINATION_TEXT,
    false
)]
fn cp3_otherwise_is_the_opposite_condition(
    #[case] first: &str,
    #[case] second: &str,
    #[case] clause: &str,
    #[case] reads: bool,
) {
    assert_eq!(cp3_pair_written(first, second, clause), reads, "{clause}");
}
