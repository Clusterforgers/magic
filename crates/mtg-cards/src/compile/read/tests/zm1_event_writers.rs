//! Goal: a trigger event no event writer words and a move no move writer words read back as the card prints them (a quality of the moving card after "if", "this or another", moves between other zones, "without dying", spells cast with a quality, events a spell or ability causes, the cards exiled with ~, ~ itself returned tapped or transformed, a flicker that returns tapped or with a counter), and data with another zone, another limit, a quality that may change or a broken trigger zone never does.
use super::*;

/// Whether some wording the checker accepts for the rules is the clause.
fn zm1_written(json: &str, clause: &str) -> bool {
    written_variants(&ability(json))
        .iter()
        .any(|wording| same_written_text(wording, clause))
}

const ZM1_SPHINX_OF_FALSE_CONCLUSIONS: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This",{"Not":"Token"}],"from":"Battlefield","to":"Graveyard"}},"effects":[{"CreateToken":{"token":{"CopyOf":{"of":"This"}}}}]}}"#;
const ZM1_SPHINX_OF_FALSE_CONCLUSIONS_TEXT: &str =
    "When this creature dies, if it isn't a token, create a token that's a copy of it.";
const ZM1_IRON_APPRENTICE: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This","HasAnyCounter"],"from":"Battlefield","to":"Graveyard"}},"targets":[{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"You"}]}}],"effects":[{"PutCountersOf":{"on":{"Target":0},"of":"Triggering"}}]}}"#;
const ZM1_IRON_APPRENTICE_TEXT: &str = "When this creature dies, if it had counters on it, put those counters on target creature you control.";
const ZM1_BASRIS_LIEUTENANT: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":[{"AnyOf":["This",{"Not":{"AnyOf":[{"Not":{"Type":"Creature"}},{"Not":"Other"},{"Not":{"ControlledBy":"You"}}]}}]},{"HasCounter":"+1/+1"}],"from":"Battlefield","to":"Graveyard"}},"effects":[{"CreateToken":{"token":{"Custom":{"name":"Knight","colors":["White"],"types":["Creature"],"subtypes":["Knight"],"power":2,"toughness":2,"abilities":[{"Keyword":"Vigilance"}]}}}}]}}"#;
const ZM1_BASRIS_LIEUTENANT_TEXT: &str = "Whenever this creature or another creature you control dies, if it had a +1/+1 counter on it, create a 2/2 white Knight creature token with vigilance.";
const ZM1_CHRONOZOA: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This",{"Not":{"HasCounter":{"Other":"time"}}}],"from":"Battlefield","to":"Graveyard"}},"effects":[{"CreateToken":{"token":{"CopyOf":{"of":"Triggering"}},"count":2}}]}}"#;
const ZM1_CHRONOZOA_TEXT: &str = "When this creature dies, if it had no time counters on it, create two tokens that are copies of it.";
const ZM1_DEATHKNELL_BERSERKER: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This",{"Compare":{"stat":"Power","op":"Ge","to":3}}],"from":"Battlefield","to":"Graveyard"}},"effects":[{"CreateToken":{"token":{"Custom":{"name":"Zombie Berserker","colors":["Black"],"types":["Creature"],"subtypes":["Zombie","Berserker"],"power":2,"toughness":2}}}}]}}"#;
const ZM1_DEATHKNELL_BERSERKER_TEXT: &str = "When this creature dies, if its power was 3 or greater, create a 2/2 black Zombie Berserker creature token.";
const ZM1_SLAYERS_PLATE: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":[{"Is":"Attached"},{"Subtype":"Human"}],"from":"Battlefield","to":"Graveyard"}},"effects":[{"CreateToken":{"token":{"Custom":{"name":"Spirit","colors":["White"],"types":["Creature"],"subtypes":["Spirit"],"power":1,"toughness":1,"abilities":[{"Keyword":"Flying"}]}}}}]}}"#;
const ZM1_SLAYERS_PLATE_TEXT: &str = "Whenever equipped creature dies, if it was a Human, create a 1/1 white Spirit creature token with flying.";
const ZM1_CURATORS_WARD: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":[{"Is":"Attached"},{"AnyOf":[{"Type":"Artifact"},{"Supertype":"Legendary"},{"Subtype":"Saga"}]}],"from":"Battlefield"}},"effects":[{"Draw":{"count":2}}]}}"#;
const ZM1_CURATORS_WARD_TEXT: &str =
    "When enchanted permanent leaves the battlefield, if it was historic, draw two cards.";
const ZM1_LEONARDO_LEADER_IN_BLUE: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This",{"CastWith":"Sneak"}],"to":"Battlefield"}},"effects":[{"Continuous":{"affected":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]},"mods":[{"ModifyPT":{"power":2,"toughness":0}}],"duration":"UntilEndOfTurn"}}]}}"#;
const ZM1_LEONARDO_LEADER_IN_BLUE_TEXT: &str =
    "When ~ enters, if his sneak cost was paid, creatures you control get +2/+0 until end of turn.";
const ZM1_TYRANT_OF_VALAKUT: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This",{"CastWith":"Surge"}],"to":"Battlefield"}},"targets":[{"what":"AnyTarget"}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":3}}]}}"#;
const ZM1_TYRANT_OF_VALAKUT_TEXT: &str =
    "When this creature enters, if its surge cost was paid, it deals 3 damage to any target.";
const ZM1_ANTI_VENOM_HORRIFYING_HEALER: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This",{"WasCast":{}}],"to":"Battlefield"}},"targets":[{"what":{"Object":[{"Type":"Creature"},{"OwnedBy":"You"},{"In":"Graveyard"}]}}],"effects":[{"Move":{"what":{"Target":0},"to":{"Battlefield":{}}}}]}}"#;
const ZM1_ANTI_VENOM_HORRIFYING_HEALER_TEXT: &str = "When ~ enters, if he was cast, return target creature card from your graveyard to the battlefield.";
const ZM1_PHAGE_THE_UNTOUCHABLE: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":[{"AnyOf":[{"Not":{"WasCast":{"by":"You","from":"Hand"}}},{"Not":{"OwnedBy":"You"}}]},"This"],"to":"Battlefield"}},"effects":[{"LoseGame":{}}]}}"#;
const ZM1_PHAGE_THE_UNTOUCHABLE_TEXT: &str =
    "When ~ enters, if you didn't cast it from your hand, you lose the game.";
const ZM1_PRESTON_THE_VANISHER: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":[{"Type":"Creature"},"Other",{"Not":"Token"},{"Not":{"WasCast":{}}},{"ControlledBy":"You"}],"to":"Battlefield"}},"effects":[{"CreateToken":{"token":{"CopyOf":{"of":"Triggering","except":[{"SetPT":{"power":0,"toughness":1}},{"SetColors":["White"]},{"SetCreatureTypes":["Illusion"]}]}}}}]}}"#;
const ZM1_PRESTON_THE_VANISHER_TEXT: &str = "Whenever another nontoken creature you control enters, if it wasn't cast, create a token that's a copy of that creature, except it's a 0/1 white Illusion.";
const ZM1_IDYLLIC_GRANGE: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This","Untapped"],"to":"Battlefield"}},"targets":[{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"You"}]}}],"effects":[{"PutCounters":{"on":{"Target":0},"counter":"+1/+1"}}]}}"#;
const ZM1_IDYLLIC_GRANGE_TEXT: &str =
    "When this land enters untapped, put a +1/+1 counter on target creature you control.";
const ZM1_PHYREXIAN_DRAGON_ENGINE: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This",{"OwnedBy":"You"}],"from":"Graveyard","to":"Battlefield"}},"effects":[{"Pay":{"cost":[{"Discard":{"count":{"Count":[{"In":"Hand"},{"OwnedBy":"You"}]}}}],"paid":[{"Draw":{"count":3}}]}}]}}"#;
const ZM1_PHYREXIAN_DRAGON_ENGINE_TEXT: &str = "When this creature enters from your graveyard, you may discard your hand. If you do, draw three cards.";
const ZM1_ALONG_THE_CROOKED_WAY: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":[{"Type":"Creature"},{"OwnedBy":"You"}],"from":"Graveyard"}},"effects":[{"Amass":{"subtype":"Goblin","count":1}}]}}"#;
const ZM1_ALONG_THE_CROOKED_WAY_TEXT: &str =
    "Whenever a creature card leaves your graveyard, amass Goblins 1.";
const ZM1_CREEPING_CHILL: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"from":"Library","to":"Graveyard"}},"from":"Graveyard","effects":[{"May":{"effects":[{"Exile":{"what":"This"}}]}},{"If":{"condition":"Performed","then":[{"DealDamage":{"to":"Opponents","amount":3}},{"GainLife":{"amount":3}}]}}]}}"#;
const ZM1_CREEPING_CHILL_TEXT: &str = "When ~ is put into your graveyard from your library, you may exile it. If you do, ~ deals 3 damage to each opponent and you gain 3 life.";
const ZM1_PEDANTIC_LEARNING: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":[{"Type":"Land"},{"Not":"Token"},{"ControlledBy":"You"}],"from":"Library","to":"Graveyard"}},"effects":[{"Pay":{"cost":"{1}","paid":[{"Draw":{}}]}}]}}"#;
const ZM1_PEDANTIC_LEARNING_TEXT: &str = "Whenever a land card is put into your graveyard from your library, you may pay {1}. If you do, draw a card.";
const ZM1_JUSTICE_VANCE_ASTROVIK: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["Other",{"Not":{"Type":"Land"}},{"ControlledBy":"You"}],"from":"Battlefield","to":"Hand"}},"effects":[{"PutCounters":{"on":"This","counter":"+1/+1"}}]}}"#;
const ZM1_JUSTICE_VANCE_ASTROVIK_TEXT: &str = "Whenever another nonland permanent you control is returned to its owner's hand, put a +1/+1 counter on ~.";
const ZM1_AZORIUS_AETHERMAGE: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":[{"OwnedBy":"You"}],"from":"Battlefield","to":"Hand"}},"effects":[{"Pay":{"cost":"{1}","paid":[{"Draw":{}}]}}]}}"#;
const ZM1_AZORIUS_AETHERMAGE_TEXT: &str =
    "Whenever a permanent is returned to your hand, you may pay {1}. If you do, draw a card.";
const ZM1_TAMESHI_REALITY_ARCHITECT: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":[{"Not":{"Type":"Creature"}}],"from":"Battlefield","to":"Hand"}},"limit":"OncePerTurn","effects":[{"Draw":{}}]}}"#;
const ZM1_TAMESHI_REALITY_ARCHITECT_TEXT: &str = "Whenever one or more noncreature permanents are returned to hand, draw a card. This ability triggers only once each turn.";
const ZM1_IMPERIAL_COSMOGRAPHER: &str = r#"{"Triggered":{"when":{"AnyOf":[{"ZoneChange":{"what":[{"Type":"Creature"},"Other",{"ControlledBy":"You"}],"from":"Battlefield","to":"Hand"}},{"ZoneChange":{"what":[{"Type":"Creature"},"Other",{"ControlledBy":"You"}],"from":"Battlefield","to":"Library"}},{"ZoneChange":{"what":[{"Type":"Creature"},"Other",{"ControlledBy":"You"}],"from":"Battlefield","to":"Exile"}},{"ZoneChange":{"what":[{"Type":"Creature"},"Other",{"ControlledBy":"You"}],"from":"Battlefield","to":"Command"}},{"ZoneChange":{"what":[{"Type":"Creature"},"Other",{"ControlledBy":"You"}],"from":"Battlefield","to":"Outside"}}]},"effects":[{"PutCounters":{"on":"This","counter":"+1/+1","count":2}}]}}"#;
const ZM1_IMPERIAL_COSMOGRAPHER_TEXT: &str = "Whenever another creature you control leaves the battlefield without dying, put two +1/+1 counters on this creature.";
const ZM1_DOUR_PORT_MAGE: &str = r#"{"Triggered":{"when":{"Batch":{"AnyOf":[{"ZoneChange":{"what":[{"Type":"Creature"},"Other",{"ControlledBy":"You"}],"from":"Battlefield","to":"Hand"}},{"ZoneChange":{"what":[{"Type":"Creature"},"Other",{"ControlledBy":"You"}],"from":"Battlefield","to":"Exile"}},{"ZoneChange":{"what":[{"Type":"Creature"},"Other",{"ControlledBy":"You"}],"from":"Battlefield","to":"Library"}},{"ZoneChange":{"what":[{"Type":"Creature"},"Other",{"ControlledBy":"You"}],"from":"Battlefield","to":"Command"}},{"ZoneChange":{"what":[{"Type":"Creature"},"Other",{"ControlledBy":"You"}],"from":"Battlefield","to":"Outside"}}]}},"effects":[{"Draw":{}}]}}"#;
const ZM1_BATCH_FOR_EACH_ZONE: &str = r#"{"Triggered":{"when":{"AnyOf":[{"Batch":{"ZoneChange":{"what":[{"Type":"Creature"},"Other",{"ControlledBy":"You"}],"from":"Battlefield","to":"Hand"}}},{"Batch":{"ZoneChange":{"what":[{"Type":"Creature"},"Other",{"ControlledBy":"You"}],"from":"Battlefield","to":"Exile"}}},{"Batch":{"ZoneChange":{"what":[{"Type":"Creature"},"Other",{"ControlledBy":"You"}],"from":"Battlefield","to":"Library"}}},{"Batch":{"ZoneChange":{"what":[{"Type":"Creature"},"Other",{"ControlledBy":"You"}],"from":"Battlefield","to":"Command"}}},{"Batch":{"ZoneChange":{"what":[{"Type":"Creature"},"Other",{"ControlledBy":"You"}],"from":"Battlefield","to":"Outside"}}}]},"effects":[{"Draw":{}}]}}"#;
const ZM1_DOUR_PORT_MAGE_TEXT: &str = "Whenever one or more other creatures you control leave the battlefield without dying, draw a card.";
const ZM1_TAEKO_THE_PATIENT_AVALANCHE: &str = r#"{"Triggered":{"when":{"AnyOf":[{"ZoneChange":{"what":[{"Type":"Creature"},"Other",{"ControlledBy":"You"}],"from":"Battlefield","to":"Hand"}},{"ZoneChange":{"what":[{"Type":"Creature"},"Other",{"ControlledBy":"You"}],"from":"Battlefield","to":"Library"}},{"ZoneChange":{"what":[{"Type":"Creature"},"Other",{"ControlledBy":"You"}],"from":"Battlefield","to":"Exile"}},{"ZoneChange":{"what":[{"Type":"Creature"},"Other",{"ControlledBy":"You"}],"from":"Battlefield","to":"Command"}},{"ZoneChange":{"what":[{"Type":"Creature"},"Other",{"ControlledBy":"You"}],"from":"Battlefield","to":"Outside"}}]},"effects":[{"Scry":{}},{"PutCounters":{"on":"This","counter":"+1/+1"}}]}}"#;
const ZM1_TAEKO_THE_PATIENT_AVALANCHE_TEXT: &str = "Whenever another creature you control leaves the battlefield, if it didn't die, scry 1 and put a +1/+1 counter on ~.";
const ZM1_GUILDSWORN_PROWLER: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This",{"Not":"Blocking"}],"from":"Battlefield","to":"Graveyard"}},"effects":[{"Draw":{}}]}}"#;
const ZM1_GUILDSWORN_PROWLER_TEXT: &str =
    "When this creature dies, if it wasn't blocking, draw a card.";
const ZM1_ROCKET_POWERED_GOBLIN_GLIDER: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This",{"WasCast":{"from":"Graveyard"}},{"OwnedBy":"You"}],"to":"Battlefield"}},"targets":[{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"You"}]}}],"effects":[{"Attach":{"what":"This","to":{"Target":0}}}]}}"#;
const ZM1_ROCKET_POWERED_GOBLIN_GLIDER_TEXT: &str = "When this Equipment enters, if it was cast from your graveyard, attach it to target creature you control.";
const ZM1_ROOST_OF_DRAKES: &str = r#"{"Triggered":{"when":{"SpellCast":{"what":[{"ControlledBy":"You"},"Kicked"]}},"effects":[{"CreateToken":{"token":{"Custom":{"name":"Drake","colors":["Blue"],"types":["Creature"],"subtypes":["Drake"],"power":2,"toughness":2,"abilities":[{"Keyword":"Flying"}]}}}}]}}"#;
const ZM1_ROOST_OF_DRAKES_TEXT: &str =
    "Whenever you cast a kicked spell, create a 2/2 blue Drake creature token with flying.";
const ZM1_SAINT_TRAFT_AND_REM_KAROLUS: &str = r#"{"Triggered":{"when":{"SpellCast":{"what":[{"HasKeyword":"Convoke"}],"by":"You"}},"effects":[{"Untap":{"what":"This"}}]}}"#;
const ZM1_SAINT_TRAFT_AND_REM_KAROLUS_TEXT: &str =
    "Whenever you cast a spell that has convoke, untap ~.";
const ZM1_DEVOTED_GRAFKEEPER_DEPARTED_SOULKEEPER: &str = r#"{"Triggered":{"when":{"SpellCast":{"what":[{"WasCast":{"by":"You","from":"Graveyard"}},{"OwnedBy":"You"}],"by":"You"}},"targets":[{"what":{"Object":[{"Type":"Creature"},{"Not":{"ControlledBy":"You"}}]}}],"effects":[{"Tap":{"what":{"Target":0}}}]}}"#;
const ZM1_DEVOTED_GRAFKEEPER_DEPARTED_SOULKEEPER_TEXT: &str =
    "Whenever you cast a spell from your graveyard, tap target creature you don't control.";
const ZM1_MASTERMIND_PLUM: &str = r#"{"Triggered":{"when":{"SpellCast":{"what":["Spell",{"SpentFrom":{"from":{"subtypes":["Treasure"]},"least":1}}],"by":"You"}},"effects":[{"Draw":{}},{"LoseLife":{"amount":1}}]}}"#;
const ZM1_MASTERMIND_PLUM_TEXT: &str = "Whenever you cast a spell, if mana from a Treasure was spent to cast it, you draw a card and you lose 1 life.";
const ZM1_INGA_AND_ESIKA: &str = r#"{"Triggered":{"when":{"SpellCast":{"what":[{"Type":"Creature"},"Spell",{"SpentFrom":{"from":{"types":["Creature"]},"least":3}}],"by":"You"}},"effects":[{"Draw":{}}]}}"#;
const ZM1_INGA_AND_ESIKA_TEXT: &str = "Whenever you cast a creature spell, if three or more mana from creatures was spent to cast it, draw a card.";
const ZM1_LEYLINE_OF_RESONANCE: &str = r#"{"Triggered":{"when":{"SpellCast":{"what":[{"AnyOf":[{"Type":"Instant"},{"Type":"Sorcery"}]},{"R114TargetsOnlyOne":[{"Type":"Creature"},{"ControlledBy":"You"},{"In":"Battlefield"}]}],"by":"You"}},"effects":[{"CopySpell":{"what":"Triggering","new_targets":true}}]}}"#;
const ZM1_LEYLINE_OF_RESONANCE_TEXT: &str = "Whenever you cast an instant or sorcery spell that targets only a single creature you control, copy that spell. You may choose new targets for the copy.";
const ZM1_REFLECTIVE_GOLEM: &str = r#"{"Triggered":{"when":{"SpellCast":{"what":[{"AnyOf":[{"Type":"Instant"},{"Type":"Sorcery"}]},{"R114TargetsOnlyOne":["This"]}],"by":"You"}},"effects":[{"Pay":{"cost":"{2}","paid":[{"CopySpell":{"what":"Triggering","new_targets":true}}]}}]}}"#;
const ZM1_REFLECTIVE_GOLEM_TEXT: &str = "Whenever you cast an instant or sorcery spell that targets only this creature, you may pay {2}. If you do, copy that spell. You may choose new targets for the copy.";
const ZM1_TILLER_OF_FLESH: &str = r#"{"Triggered":{"when":{"SpellCast":{"what":[{"Targeting":[{"In":"Battlefield"}]}],"by":"You"}},"effects":[{"Incubate":{"count":2}}]}}"#;
const ZM1_TILLER_OF_FLESH_TEXT: &str =
    "Whenever you cast a spell that targets one or more permanents, incubate 2.";
const ZM1_PYROMANCER_ASCENSION: &str = r#"{"Triggered":{"when":{"SpellCast":{"what":[{"AnyOf":[{"Type":"Instant"},{"Type":"Sorcery"}]},{"SharesName":{"Each":[{"In":"Graveyard"},{"OwnedBy":"You"}]}}],"by":"You"}},"effects":[{"May":{"effects":[{"PutCounters":{"on":"This","counter":{"Other":"quest"}}}]}}]}}"#;
const ZM1_PYROMANCER_ASCENSION_TEXT: &str = "Whenever you cast an instant or sorcery spell that has the same name as a card in your graveyard, you may put a quest counter on this enchantment.";
const ZM1_CIRCLE_OF_CONFINEMENT: &str = r#"{"Triggered":{"when":{"SpellCast":{"what":[{"Subtype":"Vampire"},{"SharesName":{"Each":[{"In":"Exile"},{"ExiledWith":"This"}]}}],"by":"Opponents"}},"effects":[{"GainLife":{"amount":2}}]}}"#;
const ZM1_CIRCLE_OF_CONFINEMENT_TEXT: &str = "Whenever an opponent casts a Vampire spell with the same name as a card exiled with this enchantment, you gain 2 life.";
const ZM1_ANCIENT_CORNUCOPIA: &str = r#"{"Triggered":{"when":{"SpellCast":{"what":[{"Not":"Colorless"}],"by":"You"}},"limit":"OncePerTurnDone","effects":[{"May":{"effects":[{"GainLife":{"amount":{"Stat":{"of":"Triggering","stat":"Colors"}}}}]}}]}}"#;
const ZM1_ANCIENT_CORNUCOPIA_TEXT: &str = "Whenever you cast a spell that's one or more colors, you may gain 1 life for each of that spell's colors. Do this only once each turn.";
const ZM1_SHARAE_OF_NUMBING_DEPTHS: &str = r#"{"Triggered":{"when":{"Caused":{"inner":{"Tapped":{"what":[{"Type":"Creature"},{"ControlledBy":"Opponents"}]}},"by":"You"}},"limit":"OncePerTurn","effects":[{"Draw":{}}]}}"#;
const ZM1_SHARAE_OF_NUMBING_DEPTHS_TEXT: &str = "Whenever you tap one or more untapped creatures your opponents control, draw a card. This ability triggers only once each turn.";
const ZM1_ICEWROUGHT_SENTRY: &str = r#"{"Triggered":{"when":{"Caused":{"inner":{"Tapped":{"what":[{"Type":"Creature"},{"ControlledBy":"Opponents"}]}},"by":"You"}},"effects":[{"Continuous":{"affected":"This","mods":[{"ModifyPT":{"power":2,"toughness":1}}],"duration":"UntilEndOfTurn"}}]}}"#;
const ZM1_ICEWROUGHT_SENTRY_TEXT: &str = "Whenever you tap an untapped creature an opponent controls, this creature gets +2/+1 until end of turn.";
const ZM1_KNIGHT_OF_WUNDAGORE: &str = r#"{"Triggered":{"when":{"Caused":{"inner":{"CountersPut":{"what":[{"Type":"Creature"},"Other"],"counter":"+1/+1"}},"by":"You"}},"limit":"OncePerTurn","effects":[{"PutCounters":{"on":"This","counter":"+1/+1"}}]}}"#;
const ZM1_KNIGHT_OF_WUNDAGORE_TEXT: &str = "Whenever you put a +1/+1 counter on another creature, put a +1/+1 counter on this creature. This ability triggers only once each turn.";
const ZM1_THE_GREAT_GOBLIN: &str = r#"{"Triggered":{"when":{"Caused":{"inner":{"Batch":{"CountersPut":{"what":[{"AnyOf":[{"Subtype":"Goblin"},{"Subtype":"Orc"},{"Subtype":"Army"}]},{"ControlledBy":"You"},{"In":"Battlefield"}],"each":true}}},"by":"You"}},"targets":[{"what":"Opponent"}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":2}}]}}"#;
const ZM1_THE_GREAT_GOBLIN_TEXT: &str = "Whenever you put one or more counters on a Goblin, Orc, or Army you control, ~ deals 2 damage to target opponent.";
const ZM1_INVISIBLE_WOMAN_SUE_STORM: &str = r#"{"Triggered":{"when":{"Caused":{"inner":{"Batch":{"CountersPut":{"what":[{"Subtype":"Hero"},"Other",{"ControlledBy":"You"}],"counter":"+1/+1"}}},"by":"You"}},"effects":[{"May":{"effects":[{"CreateToken":{"token":{"Custom":{"name":"Wall","types":["Creature"],"subtypes":["Wall"],"power":0,"toughness":4,"abilities":[{"Keyword":"Defender"}]}}}}]}}]}}"#;
const ZM1_INVISIBLE_WOMAN_SUE_STORM_TEXT: &str = "Whenever you put one or more +1/+1 counters on one or more other Heroes you control, you may create a 0/4 colorless Wall creature token with defender.";
const ZM1_GROWING_DREAD: &str = r#"{"Triggered":{"when":{"Caused":{"inner":{"TurnedFaceUp":{"what":[]}},"by":"You"}},"effects":[{"PutCounters":{"on":"Triggering","counter":"+1/+1"}}]}}"#;
const ZM1_GROWING_DREAD_TEXT: &str =
    "Whenever you turn a permanent face up, put a +1/+1 counter on it.";
const ZM1_BARAL_CHIEF_OF_COMPLIANCE: &str = r#"{"Triggered":{"when":{"Caused":{"inner":{"Did":{"action":"Countered"}},"by":"You"}},"effects":[{"Pay":{"cost":[{"Draw":1}],"paid":[{"Discard":{}}]}}]}}"#;
const ZM1_BARAL_CHIEF_OF_COMPLIANCE_TEXT: &str = "Whenever a spell or ability you control counters a spell, you may draw a card. If you do, discard a card.";
const ZM1_PSYCHOGENIC_PROBE: &str = r#"{"Triggered":{"when":{"Caused":{"inner":{"Did":{"action":"Shuffled"}}}},"effects":[{"DealDamage":{"to":"TriggeringPlayer","amount":2}}]}}"#;
const ZM1_PSYCHOGENIC_PROBE_TEXT: &str = "Whenever a spell or ability causes a player to shuffle their library, this artifact deals 2 damage to that player.";
const ZM1_SPIRITUAL_FOCUS: &str = r#"{"Triggered":{"when":{"Caused":{"inner":{"Discarded":{"by":"You"}},"by":"Opponents"}},"effects":[{"GainLife":{"amount":2}},{"May":{"effects":[{"Draw":{}}]}}]}}"#;
const ZM1_SPIRITUAL_FOCUS_TEXT: &str = "Whenever a spell or ability an opponent controls causes you to discard a card, you gain 2 life and you may draw a card.";
const ZM1_WATCHER_FOR_TOMORROW: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"from":"Battlefield"}},"effects":[{"Move":{"what":{"Each":[{"ExiledWith":"This"},{"In":"Exile"}]},"to":"Hand"}}]}}"#;
const ZM1_WATCHER_FOR_TOMORROW_TEXT: &str =
    "When this creature leaves the battlefield, put the exiled card into its owner's hand.";
const ZM1_PROWLING_GEISTCATCHER: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"from":"Battlefield"}},"effects":[{"Move":{"what":{"Each":[{"ExiledWith":"This"},{"In":"Exile"}]},"to":{"Battlefield":{"under":"You"}}}}]}}"#;
const ZM1_PROWLING_GEISTCATCHER_TEXT: &str = "When this creature leaves the battlefield, return each card exiled with it to the battlefield under your control.";
const ZM1_TROVE_WARDEN: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"from":"Battlefield","to":"Graveyard"}},"effects":[{"Move":{"what":{"Each":[{"ExiledWith":"This"},{"AnyOf":[{"Type":"Artifact"},{"Type":"Battle"},{"Type":"Creature"},{"Type":"Enchantment"},{"Type":"Land"},{"Type":"Planeswalker"}]},{"In":"Exile"}]},"to":{"Battlefield":{}}}}]}}"#;
const ZM1_TROVE_WARDEN_TEXT: &str = "When this creature dies, put each permanent card exiled with it onto the battlefield under the control of that card's owner.";
const ZM1_PARALLAX_WAVE: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"from":"Battlefield"}},"effects":[{"Move":{"what":{"Each":[{"ExiledWith":"This"},{"In":"Exile"}]},"to":{"Battlefield":{}}}}]}}"#;
const ZM1_PARALLAX_WAVE_TEXT: &str = "When this enchantment leaves the battlefield, each player returns to the battlefield all cards they own exiled with it.";
const ZM1_HELVAULT: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"from":"Battlefield","to":"Graveyard"}},"effects":[{"Move":{"what":{"Each":[{"ExiledWith":"This"},{"In":"Exile"}]},"to":{"Battlefield":{}}}}]}}"#;
const ZM1_HELVAULT_TEXT: &str = "When ~ is put into a graveyard from the battlefield, return all cards exiled with it to the battlefield under their owners' control.";
const ZM1_UNDERWORLD_SENTINEL: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"from":"Battlefield","to":"Graveyard"}},"effects":[{"Move":{"what":{"Each":[{"ExiledWith":"This"},{"In":"Exile"}]},"to":{"Battlefield":{"under":"You"}}}}]}}"#;
const ZM1_UNDERWORLD_SENTINEL_TEXT: &str =
    "When this creature dies, put all cards exiled with it onto the battlefield.";
const ZM1_ENDLESS_SANDS: &str = r#"{"Activated":{"cost":[{"Mana":"{4}"},"Tap","SacrificeSelf"],"effects":[{"Move":{"what":{"Each":[{"Type":"Creature"},{"ExiledWith":"This"},{"In":"Exile"}]},"to":{"Battlefield":{}}}}]}}"#;
const ZM1_ENDLESS_SANDS_TEXT: &str = "{4}, {T}, Sacrifice this land: Return each creature card exiled with this land to the battlefield under its owner's control.";
const ZM1_KYREN_ARCHIVE: &str = r#"{"Activated":{"cost":[{"Mana":"{5}"},{"Discard":{"count":{"Count":[{"In":"Hand"},{"OwnedBy":"You"}]}}},"SacrificeSelf"],"effects":[{"Move":{"what":{"Each":[{"ExiledWith":"This"},{"In":"Exile"}]},"to":"Hand"}}]}}"#;
const ZM1_KYREN_ARCHIVE_TEXT: &str = "{5}, Discard your hand, Sacrifice this artifact: Put all cards exiled with this artifact into their owner's hand.";
const ZM1_CONNECTING_THE_DOTS: &str = r#"{"Activated":{"cost":[{"Mana":"{1}{R}"},{"Discard":{"count":{"Count":[{"In":"Hand"},{"OwnedBy":"You"}]}}},"SacrificeSelf"],"effects":[{"Move":{"what":{"Each":[{"ExiledWith":"This"},{"In":"Exile"}]},"to":"Hand"}}]}}"#;
const ZM1_CONNECTING_THE_DOTS_TEXT: &str = "{1}{R}, Discard your hand, Sacrifice this enchantment: Put all cards exiled with this enchantment into their owners' hands.";
const ZM1_VINCENT_VALENTINE_GALIAN_BEAST: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"from":"Battlefield","to":"Graveyard"}},"effects":[{"Move":{"what":"This","to":{"Battlefield":{"tapped":true,"under":"You"}}}}]}}"#;
const ZM1_VINCENT_VALENTINE_GALIAN_BEAST_TEXT: &str =
    "When ~ dies, return it to the battlefield tapped.";
const ZM1_HARVEST_HAND_SCROUNGED_SCYTHE: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"from":"Battlefield","to":"Graveyard"}},"effects":[{"Move":{"what":"This","to":{"Battlefield":{"under":"You","transformed":true}}}}]}}"#;
const ZM1_HARVEST_HAND_SCROUNGED_SCYTHE_TEXT: &str =
    "When this creature dies, return it to the battlefield transformed under your control.";
const ZM1_STARTLED_AWAKE_PERSISTENT_NIGHTMARE: &str = r#"{"Activated":{"cost":"{3}{U}{U}","timing":"Sorcery","from":"Graveyard","effects":[{"Move":{"what":"This","to":{"Battlefield":{"transformed":true}}}}]}}"#;
const ZM1_STARTLED_AWAKE_PERSISTENT_NIGHTMARE_TEXT: &str = "{3}{U}{U}: Put this card from your graveyard onto the battlefield transformed. Activate only as a sorcery.";
const ZM1_THE_MIGHTY_THOR_JANE_FOSTER: &str = r#"{"Triggered":{"when":{"Attacks":{"what":["This"]}},"targets":[{"what":{"Object":[{"AnyOf":[{"Type":"Artifact"},{"Type":"Creature"}]},{"Not":"Token"}]},"bounds":{"min":0,"max":1}}],"effects":[{"Exile":{"what":{"Target":0},"as":"exiled"}},{"Move":{"what":{"Bound":"exiled"},"to":{"Battlefield":{"tapped":true}}}}]}}"#;
const ZM1_THE_MIGHTY_THOR_JANE_FOSTER_TEXT: &str = "Whenever ~ attacks, exile up to one target nontoken artifact or creature, then return that card to the battlefield tapped under its owner's control.";
const ZM1_GANDALF_SHADOWS_FOE: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"targets":[{"what":{"Object":[{"Type":"Land"},{"ControlledBy":"You"}]},"bounds":{"min":0,"max":3}}],"effects":[{"Exile":{"what":{"Target":0},"as":"exiled"}},{"Move":{"what":{"Bound":"exiled"},"to":{"Battlefield":{"tapped":true}}}}]}}"#;
const ZM1_GANDALF_SHADOWS_FOE_TEXT: &str = "When ~ enters, exile up to three target lands you control, then return them to the battlefield tapped under their owner's control.";
const ZM1_LILYSPLASH_MENTOR: &str = r#"{"Activated":{"cost":"{1}{U}{G}","timing":"Sorcery","targets":[{"what":{"Object":[{"Type":"Creature"},"Other",{"ControlledBy":"You"}]}}],"effects":[{"Exile":{"what":{"Target":0},"as":"exiled"}},{"Move":{"what":{"Bound":"exiled"},"to":{"Battlefield":{"counters":[["+1/+1",1]]}}}}]}}"#;
const ZM1_LILYSPLASH_MENTOR_TEXT: &str = "{1}{G}{U}: Exile another target creature you control, then return it to the battlefield under its owner's control with a +1/+1 counter on it. Activate only as a sorcery.";
const ZM1_PLANAR_INCISION: &str = r#"{"Spell":{"targets":[{"what":{"Object":[{"AnyOf":[{"Type":"Artifact"},{"Type":"Creature"}]}]}}],"effects":[{"Exile":{"what":{"Target":0},"as":"exiled"}},{"Move":{"what":{"Bound":"exiled"},"to":{"Battlefield":{"counters":[["+1/+1",1]]}}}}]}}"#;
const ZM1_PLANAR_INCISION_TEXT: &str = "Exile target artifact or creature, then return it to the battlefield under its owner's control with a +1/+1 counter on it.";
const ZM1_THOUSAND_FACED_SHADOW: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This","Attacking"],"from":"Hand","to":"Battlefield"}},"targets":[{"what":{"Object":[{"Type":"Creature"},"Other","Attacking"]}}],"effects":[{"CreateToken":{"token":{"CopyOf":{"of":{"Target":0}}},"tapped":true,"attacking":true}}]}}"#;
const ZM1_THOUSAND_FACED_SHADOW_TEXT: &str = "When this creature enters from your hand, if it's attacking, create a token that's a copy of another target attacking creature. The token enters tapped and attacking.";
const ZM1_SOWING_MYCOSPAWN: &str = r#"{"Triggered":{"when":{"SpellCast":{"what":["This","Kicked"]}},"targets":[{"what":{"Object":[{"Type":"Land"}]}}],"effects":[{"Exile":{"what":{"Target":0}}}]}}"#;
const ZM1_SOWING_MYCOSPAWN_TEXT: &str =
    "When you cast this spell, if it was kicked, exile target land.";
const ZM1_DRAGONLORD_KOLAGHAN: &str = r#"{"Triggered":{"when":{"SpellCast":{"what":["Spell",{"AnyOf":[{"Type":"Creature"},{"Type":"Planeswalker"}]},{"SharesName":{"Each":[{"In":"Graveyard"},{"OwnedBy":{"ControllerOf":"Candidate"}}]}}],"by":"Opponents"}},"effects":[{"LoseLife":{"who":"Triggering","amount":10}}]}}"#;
const ZM1_DRAGONLORD_KOLAGHAN_TEXT: &str = "Whenever an opponent casts a creature or planeswalker spell with the same name as a card in their graveyard, that player loses 10 life.";
const ZM1_NARCOMOEBA: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"from":"Library","to":"Graveyard"}},"effects":[{"May":{"effects":[{"Move":{"what":"This","to":{"Battlefield":{}}}}]}}]}}"#;
const ZM1_NARCOMOEBA_TEXT: &str = "When this card is put into your graveyard from your library, you may put it onto the battlefield.";

#[rstest]
#[case::isnt_a_token(ZM1_SPHINX_OF_FALSE_CONCLUSIONS, ZM1_SPHINX_OF_FALSE_CONCLUSIONS_TEXT)]
#[case::had_counters(ZM1_IRON_APPRENTICE, ZM1_IRON_APPRENTICE_TEXT)]
#[case::this_or_another_with_a_counter(ZM1_BASRIS_LIEUTENANT, ZM1_BASRIS_LIEUTENANT_TEXT)]
#[case::no_time_counters(ZM1_CHRONOZOA, ZM1_CHRONOZOA_TEXT)]
#[case::power_or_greater(ZM1_DEATHKNELL_BERSERKER, ZM1_DEATHKNELL_BERSERKER_TEXT)]
#[case::equipped_creature_was_a_human(ZM1_SLAYERS_PLATE, ZM1_SLAYERS_PLATE_TEXT)]
#[case::enchanted_permanent_was_historic(ZM1_CURATORS_WARD, ZM1_CURATORS_WARD_TEXT)]
#[case::his_sneak_cost(ZM1_LEONARDO_LEADER_IN_BLUE, ZM1_LEONARDO_LEADER_IN_BLUE_TEXT)]
#[case::surge_cost(ZM1_TYRANT_OF_VALAKUT, ZM1_TYRANT_OF_VALAKUT_TEXT)]
#[case::he_was_cast(
    ZM1_ANTI_VENOM_HORRIFYING_HEALER,
    ZM1_ANTI_VENOM_HORRIFYING_HEALER_TEXT
)]
#[case::didnt_cast_it_from_your_hand(ZM1_PHAGE_THE_UNTOUCHABLE, ZM1_PHAGE_THE_UNTOUCHABLE_TEXT)]
#[case::another_wasnt_cast(ZM1_PRESTON_THE_VANISHER, ZM1_PRESTON_THE_VANISHER_TEXT)]
#[case::enters_untapped(ZM1_IDYLLIC_GRANGE, ZM1_IDYLLIC_GRANGE_TEXT)]
#[case::enters_from_your_graveyard(ZM1_PHYREXIAN_DRAGON_ENGINE, ZM1_PHYREXIAN_DRAGON_ENGINE_TEXT)]
#[case::leaves_your_graveyard(ZM1_ALONG_THE_CROOKED_WAY, ZM1_ALONG_THE_CROOKED_WAY_TEXT)]
#[case::milled_itself(ZM1_CREEPING_CHILL, ZM1_CREEPING_CHILL_TEXT)]
#[case::land_card_milled(ZM1_PEDANTIC_LEARNING, ZM1_PEDANTIC_LEARNING_TEXT)]
#[case::returned_to_its_owners_hand(ZM1_JUSTICE_VANCE_ASTROVIK, ZM1_JUSTICE_VANCE_ASTROVIK_TEXT)]
#[case::returned_to_your_hand(ZM1_AZORIUS_AETHERMAGE, ZM1_AZORIUS_AETHERMAGE_TEXT)]
#[case::one_or_more_returned_once_a_turn(
    ZM1_TAMESHI_REALITY_ARCHITECT,
    ZM1_TAMESHI_REALITY_ARCHITECT_TEXT
)]
#[case::without_dying(ZM1_IMPERIAL_COSMOGRAPHER, ZM1_IMPERIAL_COSMOGRAPHER_TEXT)]
#[case::one_or_more_without_dying(ZM1_DOUR_PORT_MAGE, ZM1_DOUR_PORT_MAGE_TEXT)]
#[case::if_it_didnt_die(ZM1_TAEKO_THE_PATIENT_AVALANCHE, ZM1_TAEKO_THE_PATIENT_AVALANCHE_TEXT)]
#[case::wasnt_blocking(ZM1_GUILDSWORN_PROWLER, ZM1_GUILDSWORN_PROWLER_TEXT)]
#[case::cast_from_your_graveyard(
    ZM1_ROCKET_POWERED_GOBLIN_GLIDER,
    ZM1_ROCKET_POWERED_GOBLIN_GLIDER_TEXT
)]
fn zm1_events_read_back(#[case] json: &str, #[case] clause: &str) {
    assert!(
        zm1_written(json, clause),
        "{clause}\n{:#?}",
        written_variants(&ability(json))
    );
}

#[test]
fn a_batch_for_each_zone_is_not_one_or_more_objects_leaving_together() {
    assert!(!zm1_written(
        ZM1_BATCH_FOR_EACH_ZONE,
        ZM1_DOUR_PORT_MAGE_TEXT
    ));
}

#[rstest]
#[case::kicked_spell(ZM1_ROOST_OF_DRAKES, ZM1_ROOST_OF_DRAKES_TEXT)]
#[case::has_convoke(ZM1_SAINT_TRAFT_AND_REM_KAROLUS, ZM1_SAINT_TRAFT_AND_REM_KAROLUS_TEXT)]
#[case::from_your_graveyard(
    ZM1_DEVOTED_GRAFKEEPER_DEPARTED_SOULKEEPER,
    ZM1_DEVOTED_GRAFKEEPER_DEPARTED_SOULKEEPER_TEXT
)]
#[case::treasure_mana(ZM1_MASTERMIND_PLUM, ZM1_MASTERMIND_PLUM_TEXT)]
#[case::mana_from_creatures(ZM1_INGA_AND_ESIKA, ZM1_INGA_AND_ESIKA_TEXT)]
#[case::targets_only_a_single(ZM1_LEYLINE_OF_RESONANCE, ZM1_LEYLINE_OF_RESONANCE_TEXT)]
#[case::targets_only_this(ZM1_REFLECTIVE_GOLEM, ZM1_REFLECTIVE_GOLEM_TEXT)]
#[case::targets_permanents(ZM1_TILLER_OF_FLESH, ZM1_TILLER_OF_FLESH_TEXT)]
#[case::same_name_in_your_graveyard(ZM1_PYROMANCER_ASCENSION, ZM1_PYROMANCER_ASCENSION_TEXT)]
#[case::same_name_exiled_with(ZM1_CIRCLE_OF_CONFINEMENT, ZM1_CIRCLE_OF_CONFINEMENT_TEXT)]
#[case::one_or_more_colors(ZM1_ANCIENT_CORNUCOPIA, ZM1_ANCIENT_CORNUCOPIA_TEXT)]
#[case::tap_one_or_more_once_a_turn(
    ZM1_SHARAE_OF_NUMBING_DEPTHS,
    ZM1_SHARAE_OF_NUMBING_DEPTHS_TEXT
)]
#[case::tap_an_untapped(ZM1_ICEWROUGHT_SENTRY, ZM1_ICEWROUGHT_SENTRY_TEXT)]
#[case::put_a_counter(ZM1_KNIGHT_OF_WUNDAGORE, ZM1_KNIGHT_OF_WUNDAGORE_TEXT)]
#[case::counters_on_each(ZM1_THE_GREAT_GOBLIN, ZM1_THE_GREAT_GOBLIN_TEXT)]
#[case::counters_on_one_or_more(ZM1_INVISIBLE_WOMAN_SUE_STORM, ZM1_INVISIBLE_WOMAN_SUE_STORM_TEXT)]
#[case::turn_face_up(ZM1_GROWING_DREAD, ZM1_GROWING_DREAD_TEXT)]
#[case::counters_a_spell(ZM1_BARAL_CHIEF_OF_COMPLIANCE, ZM1_BARAL_CHIEF_OF_COMPLIANCE_TEXT)]
#[case::causes_a_shuffle(ZM1_PSYCHOGENIC_PROBE, ZM1_PSYCHOGENIC_PROBE_TEXT)]
#[case::causes_you_to_discard(ZM1_SPIRITUAL_FOCUS, ZM1_SPIRITUAL_FOCUS_TEXT)]
fn zm1_casts_and_causes_read_back(#[case] json: &str, #[case] clause: &str) {
    assert!(
        zm1_written(json, clause),
        "{clause}\n{:#?}",
        written_variants(&ability(json))
    );
}

#[rstest]
#[case::the_exiled_card_to_hand(ZM1_WATCHER_FOR_TOMORROW, ZM1_WATCHER_FOR_TOMORROW_TEXT)]
#[case::each_card_under_your_control(ZM1_PROWLING_GEISTCATCHER, ZM1_PROWLING_GEISTCATCHER_TEXT)]
#[case::that_cards_owner(ZM1_TROVE_WARDEN, ZM1_TROVE_WARDEN_TEXT)]
#[case::each_player_returns(ZM1_PARALLAX_WAVE, ZM1_PARALLAX_WAVE_TEXT)]
#[case::all_under_their_owners_control(ZM1_HELVAULT, ZM1_HELVAULT_TEXT)]
#[case::put_onto_the_battlefield(ZM1_UNDERWORLD_SENTINEL, ZM1_UNDERWORLD_SENTINEL_TEXT)]
#[case::each_creature_card(ZM1_ENDLESS_SANDS, ZM1_ENDLESS_SANDS_TEXT)]
#[case::their_owners_hand(ZM1_KYREN_ARCHIVE, ZM1_KYREN_ARCHIVE_TEXT)]
#[case::their_owners_hands(ZM1_CONNECTING_THE_DOTS, ZM1_CONNECTING_THE_DOTS_TEXT)]
#[case::itself_tapped(
    ZM1_VINCENT_VALENTINE_GALIAN_BEAST,
    ZM1_VINCENT_VALENTINE_GALIAN_BEAST_TEXT
)]
#[case::itself_transformed(
    ZM1_HARVEST_HAND_SCROUNGED_SCYTHE,
    ZM1_HARVEST_HAND_SCROUNGED_SCYTHE_TEXT
)]
#[case::from_your_graveyard_transformed(
    ZM1_STARTLED_AWAKE_PERSISTENT_NIGHTMARE,
    ZM1_STARTLED_AWAKE_PERSISTENT_NIGHTMARE_TEXT
)]
#[case::flicker_tapped(ZM1_THE_MIGHTY_THOR_JANE_FOSTER, ZM1_THE_MIGHTY_THOR_JANE_FOSTER_TEXT)]
#[case::flicker_them_tapped(ZM1_GANDALF_SHADOWS_FOE, ZM1_GANDALF_SHADOWS_FOE_TEXT)]
#[case::flicker_it_with_a_counter(ZM1_LILYSPLASH_MENTOR, ZM1_LILYSPLASH_MENTOR_TEXT)]
#[case::flicker_spell_with_a_counter(ZM1_PLANAR_INCISION, ZM1_PLANAR_INCISION_TEXT)]
fn zm1_moves_read_back(#[case] json: &str, #[case] clause: &str) {
    assert!(
        zm1_written(json, clause),
        "{clause}\n{:#?}",
        written_variants(&ability(json))
    );
}

#[rstest]
#[case::a_token(&ZM1_SPHINX_OF_FALSE_CONCLUSIONS.replace(r#"{"Not":"Token"}"#, r#""Token""#), ZM1_SPHINX_OF_FALSE_CONCLUSIONS_TEXT)]
#[case::attacking_may_end(ZM1_THOUSAND_FACED_SHADOW, ZM1_THOUSAND_FACED_SHADOW_TEXT)]
#[case::milled_on_the_battlefield(&ZM1_CREEPING_CHILL.replace(r#""from":"Graveyard","#, ""), ZM1_CREEPING_CHILL_TEXT)]
#[case::milled_from_the_battlefield(ZM1_NARCOMOEBA, ZM1_NARCOMOEBA_TEXT)]
#[case::not_into_the_command_zone(
    &ZM1_IMPERIAL_COSMOGRAPHER.replace(r#",{"ZoneChange":{"what":[{"Type":"Creature"},"Other",{"ControlledBy":"You"}],"from":"Battlefield","to":"Command"}}"#, ""),
    ZM1_IMPERIAL_COSMOGRAPHER_TEXT
)]
#[case::not_out_of_the_game(
    &ZM1_IMPERIAL_COSMOGRAPHER.replace(r#",{"ZoneChange":{"what":[{"Type":"Creature"},"Other",{"ControlledBy":"You"}],"from":"Battlefield","to":"Outside"}}"#, ""),
    ZM1_IMPERIAL_COSMOGRAPHER_TEXT
)]
#[case::returned_each_time(&ZM1_TAMESHI_REALITY_ARCHITECT.replace(r#""limit":"OncePerTurn","#, ""), ZM1_TAMESHI_REALITY_ARCHITECT_TEXT)]
#[case::prowl_cost(&ZM1_LEONARDO_LEADER_IN_BLUE.replace(r#""Sneak""#, r#""Prowl""#), ZM1_LEONARDO_LEADER_IN_BLUE_TEXT)]
#[case::any_spell(&ZM1_ROOST_OF_DRAKES.replace(r#","Kicked""#, ""), ZM1_ROOST_OF_DRAKES_TEXT)]
#[case::an_opponent_taps(&ZM1_ICEWROUGHT_SENTRY.replace(r#""by":"You""#, r#""by":"Opponents""#), ZM1_ICEWROUGHT_SENTRY_TEXT)]
#[case::an_opponents_graveyard(&ZM1_PYROMANCER_ASCENSION.replace(r#"{"OwnedBy":"You"}"#, r#"{"OwnedBy":"Opponents"}"#), ZM1_PYROMANCER_ASCENSION_TEXT)]
#[case::their_graveyard_without_a_spell(ZM1_DRAGONLORD_KOLAGHAN, ZM1_DRAGONLORD_KOLAGHAN_TEXT)]
#[case::own_cast_on_the_battlefield(ZM1_SOWING_MYCOSPAWN, ZM1_SOWING_MYCOSPAWN_TEXT)]
#[case::under_the_owners_control(&ZM1_PROWLING_GEISTCATCHER.replace(r#"{"Battlefield":{"under":"You"}}"#, r#"{"Battlefield":{}}"#), ZM1_PROWLING_GEISTCATCHER_TEXT)]
#[case::into_a_graveyard(&ZM1_WATCHER_FOR_TOMORROW.replace(r#""to":"Hand""#, r#""to":"Graveyard""#), ZM1_WATCHER_FOR_TOMORROW_TEXT)]
#[case::flicker_untapped(&ZM1_THE_MIGHTY_THOR_JANE_FOSTER.replace(r#"{"tapped":true}"#, "{}"), ZM1_THE_MIGHTY_THOR_JANE_FOSTER_TEXT)]
#[case::not_transformed(&ZM1_HARVEST_HAND_SCROUNGED_SCYTHE.replace(r#","transformed":true"#, ""), ZM1_HARVEST_HAND_SCROUNGED_SCYTHE_TEXT)]
#[case::a_graveyard_not_yours(&ZM1_PHYREXIAN_DRAGON_ENGINE.replace(r#",{"OwnedBy":"You"}"#, ""), ZM1_PHYREXIAN_DRAGON_ENGINE_TEXT)]
#[case::many_cards_as_that_card(
    &ZM1_GANDALF_SHADOWS_FOE.replace(r#""max":3"#, r#""max":2"#),
    "When ~ enters, exile up to two target lands you control, then return that card to the battlefield tapped under its owner's control."
)]
fn zm1_other_rules_never_read_back(#[case] json: &str, #[case] clause: &str) {
    assert!(
        !zm1_written(json, clause),
        "{clause}\n{:#?}",
        written_variants(&ability(json))
    );
}

const ZM1_TOLUZ_CLEVER_CONDUCTOR: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"from":"Battlefield","to":"Graveyard"}},"effects":[{"Move":{"what":{"Each":[{"ExiledWith":"This"},{"In":"Exile"}]},"to":"Hand"}}]}}"#;
const ZM1_THE_EXILED_CARDS_BACK: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"from":"Battlefield"}},"effects":[{"Move":{"what":{"Each":[{"ExiledWith":"This"},{"In":"Exile"}]},"to":{"Battlefield":{}}}}]}}"#;
const ZM1_THREE_TREE_SCRIBE: &str = r#"{"Triggered":{"when":{"AnyOf":[{"ZoneChange":{"what":[{"Type":"Creature"},{"ControlledBy":"You"}],"from":"Battlefield","to":"Hand"}},{"ZoneChange":{"what":[{"Type":"Creature"},{"ControlledBy":"You"}],"from":"Battlefield","to":"Library"}},{"ZoneChange":{"what":[{"Type":"Creature"},{"ControlledBy":"You"}],"from":"Battlefield","to":"Exile"}},{"ZoneChange":{"what":[{"Type":"Creature"},{"ControlledBy":"You"}],"from":"Battlefield","to":"Command"}},{"ZoneChange":{"what":[{"Type":"Creature"},{"ControlledBy":"You"}],"from":"Battlefield","to":"Outside"}}]},"targets":[{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"You"}]}}],"effects":[{"PutCounters":{"on":{"Target":0},"counter":"+1/+1"}}]}}"#;

#[rstest]
#[case::the_cards_into_their_owners_hand(
    ZM1_TOLUZ_CLEVER_CONDUCTOR,
    "When ~ dies, put the cards exiled with it into their owner's hand."
)]
#[case::this_or_another_without_dying(
    ZM1_THREE_TREE_SCRIBE,
    "Whenever this creature or another creature you control leaves the battlefield without dying, put a +1/+1 counter on target creature you control."
)]
#[case::the_exiled_cards_to_hand(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"from":"Battlefield","to":"Graveyard"}},"effects":[{"Move":{"what":{"Each":[{"ExiledWith":"This"},{"In":"Exile"}]},"to":"Hand"}}]}}"#,
    "When this enchantment is put into a graveyard from the battlefield, return the exiled cards to their owner's hand."
)]
#[case::the_exiled_cards_put_back(
    ZM1_THE_EXILED_CARDS_BACK,
    "When this creature leaves the battlefield, put the exiled cards onto the battlefield under their owners' control."
)]
fn zm1_whole_drafts_read_back(#[case] json: &str, #[case] clause: &str) {
    assert!(
        zm1_written(json, clause),
        "{clause}\n{:#?}",
        written_variants(&ability(json))
    );
}
