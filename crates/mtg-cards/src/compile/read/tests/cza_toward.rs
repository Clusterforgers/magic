//! Goal: what the `cza` writers say (two objects of one verb, the names an event gives, a choice of two zones, who takes
//! control and what happened this way) is written toward the printed clause; another player, object, zone, number, time or
//! order in the clause or in the data is refused, and so is a clause with one word less.
use rstest::rstest;

use super::*;

/// A part of a text and what stands there in a near miss.
type Swaps<'a> = &'a [(&'a str, &'a str)];

#[rstest]
#[case::the_blocker(
    r#"{"Triggered":{"when":{"Blocks":{"what":[{"Type":"Creature"}]}},"effects":[{"LoseLife":{"who":{"ControllerOf":"Dealer"},"amount":1}}]}}"#,
    "Whenever a creature blocks, that creature's controller loses 1 life.",
    &[
        ("creature's controller", "creature's owner"),
        ("loses 1", "loses 2"),
        ("creature blocks", "creature attacks"),
    ],
    &[
        (r#""ControllerOf""#, r#""OwnerOf""#),
        (r#""Dealer""#, r#""Against""#),
    ],
)]
#[case::one_for_each_counter(
    r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep"}},"effects":[{"Sacrifice":{"who":"Triggering","filter":[],"count":{"Counters":{"on":"This","counter":{"Other":"soot"}}}}}]}}"#,
    "At the beginning of each player's upkeep, that player sacrifices a permanent of their choice for each soot counter on this artifact.",
    &[
        ("that player sacrifices", "you sacrifice"),
        ("a permanent", "a creature"),
        ("for each soot", "for each charge"),
        ("of their choice", "of your choice"),
        (" for each soot counter on this artifact", ""),
    ],
    &[
        (r#""who":"Triggering""#, r#""who":"You""#),
        (r#""Other":"soot""#, r#""Other":"time""#),
    ],
)]
#[case::two_sacrifices_for_each(
    r#"{"Spell":{"targets":[{"what":"Opponent"}],"effects":[{"CreateToken":{"token":{"Custom":{"name":"Elemental","colors":["Black","Red"],"types":["Creature"],"subtypes":["Elemental"],"power":5,"toughness":5}}}},{"Sacrifice":{"who":{"Target":0},"filter":[{"Type":"Creature"}],"count":{"Count":[{"Type":"Creature"},{"Color":"Black"},{"ControlledBy":"You"}]}}},{"Sacrifice":{"who":{"Target":0},"filter":[{"Type":"Land"}],"count":{"Count":[{"Type":"Creature"},{"Color":"Red"},{"ControlledBy":"You"}]}}}]}}"#,
    "Create a 5/5 black and red Elemental creature token. Target opponent sacrifices a creature of their choice for each black creature you control, then sacrifices a land of their choice for each red creature you control.",
    &[
        ("a land of their choice", "a creature of their choice"),
        ("each red creature you", "each black creature you"),
        ("each black creature you control", "each black creature they control"),
    ],
    &[
        (r#""Type":"Land""#, r#""Type":"Artifact""#),
        (r#""Color":"Red"},{"ControlledBy":"You"}"#, r#""Color":"Red"},{"ControlledBy":{"Target":0}}"#),
    ],
)]
#[case::each_player_returns(
    r#"{"Spell":{"effects":[{"Move":{"what":{"Each":[{"Type":"Creature"},{"In":"Graveyard"}]},"to":"Hand"}}]}}"#,
    "Each player returns all creature cards from their graveyard to their hand.",
    &[
        ("Each player", "Each opponent"),
        ("their hand", "the battlefield"),
        ("their graveyard", "your graveyard"),
        ("all creature", "a creature"),
    ],
    &[
        (r#""to":"Hand""#, r#""to":{"Battlefield":{}}"#),
        (r#"{"In":"Graveyard"}"#, r#"{"In":"Graveyard"},{"OwnedBy":"You"}"#),
        (r#"{"In":"Graveyard"}"#, r#"{"In":"Exile"}"#),
    ],
)]
#[case::at_end_of_combat_ahead(
    r#"{"Triggered":{"when":{"AnyOf":[{"Attacks":{"what":["This"]}},{"Blocks":{"what":["This"]}}]},"effects":[{"DelayedTrigger":{"when":{"StepBegins":{"step":"EndCombat"}},"effects":[{"Sacrifice":{"filter":[{"Is":"This"}]}},{"DealDamage":{"to":"You","amount":5}}]}}]}}"#,
    "When this creature attacks or blocks, at end of combat, sacrifice it and it deals 5 damage to you.",
    &[
        ("at end of combat, ", ""),
        ("end of combat", "end of turn"),
        ("attacks or blocks", "attacks"),
        ("5 damage to you", "5 damage to any target"),
        ("sacrifice it", "destroy it"),
    ],
    &[
        (r#""step":"EndCombat""#, r#""step":"End""#),
        (r#""amount":5"#, r#""amount":4"#),
    ],
)]
#[case::at_end_of_combat_between(
    r#"{"Triggered":{"when":{"Attacks":{"what":["This"]}},"effects":[{"Bind":{"what":"This","as":"event"}},{"DelayedTrigger":{"when":{"StepBegins":{"step":"EndCombat"}},"effects":[{"Exile":{"what":{"Bound":"event"},"as":"exiled2"}},{"Move":{"what":{"Bound":"exiled2"},"to":{"Battlefield":{"under":"You","transformed":true}}}}]}}]}}"#,
    "When this Vehicle attacks, exile it at end of combat, then return it to the battlefield transformed under your control.",
    &[
        (" at end of combat", ""),
        ("transformed ", ""),
        ("your control", "its owner's control"),
        ("then return", "then you may return"),
    ],
    &[
        (r#""transformed":true"#, r#" "transformed":false"#),
        (r#""step":"EndCombat""#, r#""step":"End""#),
    ],
)]
#[case::that_number_plus_one(
    r#"{"Static":{"affected":"This","mods":[{"SetPT":{"power":{"Count":[{"OwnedBy":"You"},{"In":"Exile"}]},"toughness":{"Sum":[{"Count":[{"OwnedBy":"You"},{"In":"Exile"}]},1]}}}],"defining":true}}"#,
    "~'s power is equal to the number of cards you own in exile and its toughness is equal to that number plus 1.",
    &[
        ("plus 1", "plus 2"),
        ("cards you own", "cards your opponents own"),
        (" and its toughness is equal to that number plus 1", ""),
        ("in exile", "in your graveyard"),
    ],
    &[
        (r#"{"In":"Exile"}]},1]"#, r#"{"In":"Exile"}]},2]"#),
        (r#""defining":true"#, r#""defining":false"#),
    ],
)]
#[case::one_side(
    r#"{"Static":{"affected":"This","mods":[{"SetPT":{"power":{"Count":[{"Type":"Land"},"Tapped",{"ControlledBy":"Chosen"}]},"toughness":3}}],"defining":true}}"#,
    "~'s power is equal to the number of tapped lands the chosen player controls.",
    &[
        ("power is", "toughness is"),
        ("tapped lands", "lands"),
        ("the chosen player controls", "you control"),
        ("power is", "power and toughness are each"),
    ],
    &[
        (r#""Tapped","#, ""),
        (r#""ControlledBy":"Chosen""#, r#""ControlledBy":"Opponents""#),
    ],
)]
#[case::a_rule_while_it_is_so(
    r#"{"Rule":{"rule":{"Combat":{"who":{"Each":["This",{"HasAttached":[{"Subtype":"Aura"}]}]},"quirk":"AttackDespiteDefender"}}}}"#,
    "As long as this creature is enchanted, it can attack as though it didn't have defender.",
    &[
        ("As long as this creature is enchanted, it", "It"),
        ("is enchanted", "is equipped"),
        ("defender", "flying"),
        ("it can attack", "it can block"),
    ],
    &[
        (r#""Subtype":"Aura""#, r#""Subtype":"Equipment""#),
        (r#""AttackDespiteDefender""#, r#""AssignsByToughness""#),
    ],
)]
#[case::a_card_onto_the_library(
    r#"{"Activated":{"cost":[{"ToLibrary":{"from":"Hand","filter":[]}}],"effects":[{"Choose":{"from":{"Each":[{"AnyOf":[{"In":"Battlefield"},{"In":"Stack"},{"In":"Command"}]},{"AnyOf":[{"Color":"Black"},{"Color":"Red"}]}]},"as":"source"}},{"Shield":{"when":{"Damage":{"source":[{"Is":{"Bound":"source"}}]}},"by":"PreventNext","duration":"UntilEndOfTurn"}}]}}"#,
    "Put a card from your hand on top of your library: The next time a black or red source of your choice would deal damage this turn, prevent that damage.",
    &[
        ("from your hand", "from your graveyard"),
        ("on top of", "on the bottom of"),
        ("a card", "two cards"),
        ("black or red", "black"),
    ],
    &[
        (r#""from":"Hand""#, r#""from":"Graveyard""#),
        (r#""by":"PreventNext""#, r#""by":"Prevent""#),
    ],
)]
#[case::cards_to_the_bottom(
    r#"{"Activated":{"cost":[{"ToLibrary":{"from":"Graveyard","filter":[],"count":3,"bottom":true}}],"condition":{"Compare":{"left":{"Count":[{"In":"Graveyard"},{"OwnedBy":"You"}]},"op":"Ge","right":7}},"limit":"OncePerTurn","effects":[{"Continuous":{"affected":"This","mods":[{"ModifyPT":{"power":3,"toughness":3}}],"duration":"UntilEndOfTurn"}}]}}"#,
    "Put three cards from your graveyard on the bottom of your library: This creature gets +3/+3 until end of turn. Activate only once each turn and only if there are seven or more cards in your graveyard.",
    &[
        ("three cards", "two cards"),
        ("on the bottom", "on top"),
        ("only once each turn and only", "only"),
    ],
    &[
        (r#""count":3"#, r#""count":4"#),
        (r#","bottom":true"#, ""),
    ],
)]
#[case::an_exiled_card_back(
    r#"{"Activated":{"cost":[{"ExiledToGraveyard":{"filter":[{"ExiledWith":"This"}]}}],"effects":[{"Continuous":{"affected":"This","mods":[{"ModifyPT":{"power":2,"toughness":2}}],"duration":"UntilEndOfTurn"}}]}}"#,
    "Put a card exiled with this creature into its owner's graveyard: This creature gets +2/+2 until end of turn.",
    &[
        ("exiled with this creature", "exiled"),
        ("its owner's graveyard", "your graveyard"),
        ("a card", "two cards"),
    ],
    &[
        (r#""ExiledWith":"This""#, r#""ExiledWith":"Attached""#),
    ],
)]
#[case::exiled_itself(
    r#"{"Triggered":{"when":{"AnyOf":[{"ZoneChange":{"what":["This",{"OwnedBy":"You"}],"from":"Graveyard","to":"Battlefield"}},{"ZoneChange":{"what":["This",{"WasCast":{"by":"You","from":"Graveyard"}},{"OwnedBy":"You"}],"to":"Battlefield"}}]},"effects":[{"Exile":{"what":"This","as":"exiled"}},{"If":{"condition":{"CountOf":{"subject":{"Bound":"exiled"},"selector":["This"],"op":"Ge","right":1}},"then":[{"CreateToken":{"token":{"Custom":{"name":"Demon","colors":["Black"],"types":["Creature"],"subtypes":["Demon"],"power":5,"toughness":5,"abilities":[{"Keyword":"Flying"}]}}}}]}}]}}"#,
    "When this creature enters, if it entered from your graveyard or you cast it from your graveyard, exile it. If you do, create a 5/5 black Demon creature token with flying.",
    &[
        ("If you do", "If you don't"),
        ("your graveyard or", "a graveyard or"),
        ("If you do, create", "Create"),
    ],
    &[
        (r#""selector":["This"],"op":"Ge","right":1"#, r#""selector":["This"],"op":"Eq","right":0"#),
        (r#""selector":["This"]"#, r#""selector":["Token"]"#),
    ],
)]
#[case::you_did_search(
    r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep","whose":"You"}},"effects":[{"May":{"effects":[{"Search":{"filter":[{"Type":"Land"},{"Supertype":"Basic"}],"reveal":true,"as":"found"}},{"Move":{"what":{"Bound":"found"},"to":"Hand"}},{"Shuffle":{}},{"Rule":{"rule":{"Cant":{"who":"You","action":{"SkipStep":"Draw"}}},"duration":"UntilEndOfTurn"}}]}}]}}"#,
    "At the beginning of your upkeep, you may search your library for a basic land card, reveal that card, put it into your hand, then shuffle. If you do, you skip your draw step this turn.",
    &[
        ("If you do, you", "You"),
        ("If you do", "If you don't"),
        ("draw step", "untap step"),
        ("you may search", "search"),
    ],
    &[
        (r#""SkipStep":"Draw""#, r#""SkipStep":"Untap""#),
        (r#""duration":"UntilEndOfTurn""#, r#""duration":"UntilYourNextTurn""#),
    ],
)]
#[case::you_did_choose(
    r#"{"Triggered":{"when":{"StepBegins":{"step":"BeginCombat","whose":"You"}},"effects":[{"CreateToken":{"token":{"Custom":{"name":"Phyrexian Myr","colors":["Blue"],"types":["Artifact","Creature"],"subtypes":["Phyrexian","Myr"],"power":2,"toughness":1}}}},{"May":{"effects":[{"Choose":{"from":{"Each":["Token",{"ControlledBy":"You"}]},"as":"chosen"}},{"BecomeCopy":{"what":{"Each":["Token",{"ControlledBy":"You"},{"Not":{"Is":{"Bound":"chosen"}}}]},"of":{"Bound":"chosen"},"duration":"Forever"}}]}}]}}"#,
    "At the beginning of combat on your turn, create a 2/1 blue Phyrexian Myr artifact creature token. Then you may choose a token you control. If you do, each other token you control becomes a copy of that token.",
    &[
        ("If you do", "If you don't"),
        ("each other token", "each token"),
        ("copy of that token", "copy of ~"),
    ],
    &[
        (r#""duration":"Forever""#, r#""duration":"UntilEndOfTurn""#),
        (r#",{"Not":{"Is":{"Bound":"chosen"}}}"#, ""),
    ],
)]
#[case::the_next_time_prevented(
    r#"{"Spell":{"effects":[{"Choose":{"from":{"Each":[{"AnyOf":[{"In":"Battlefield"},{"In":"Stack"},{"In":"Command"}]}]},"as":"source"}},{"Shield":{"when":{"Damage":{"to":"You","source":[{"Is":{"Bound":"source"}}]}},"by":{"PreventNextAnd":[{"DealDamage":{"to":{"ControllerOf":{"Bound":"source"}},"amount":"Triggering"}}]},"duration":"UntilEndOfTurn"}}]}}"#,
    "The next time a source of your choice would deal damage to you this turn, prevent that damage. If damage is prevented this way, ~ deals that much damage to that source's controller.",
    &[
        ("The next time", "Each time"),
        ("this turn", ""),
        ("to you this turn", "to any target this turn"),
        ("that source's controller", "any target"),
        ("that much", "twice that much"),
        ("If damage", "If no damage"),
        ("~ deals", "that source deals"),
    ],
    &[
        (r#""PreventNextAnd""#, r#""InsteadNext""#),
        (r#"{"ControllerOf":{"Bound":"source"}}"#, r#""You""#),
        (r#""amount":"Triggering""#, r#""amount":3"#),
        (r#""to":"You","source""#, r#""to":"Opponents","source""#),
    ],
)]
#[case::the_next_time_and_cards(
    r#"{"Spell":{"effects":[{"Choose":{"from":{"Each":[{"AnyOf":[{"In":"Battlefield"},{"In":"Stack"},{"In":"Command"}]}]},"as":"source"}},{"Shield":{"when":{"Damage":{"to":"You","source":[{"Is":{"Bound":"source"}}]}},"by":{"PreventNextAnd":[{"Reflexive":{"effects":[{"DealDamage":{"source":"This","to":{"ControllerOf":{"Bound":"source"}},"amount":"Triggering"}},{"Draw":{"count":"Triggering"}}]}}]},"duration":"UntilEndOfTurn"}}]}}"#,
    "The next time a source of your choice would deal damage to you this turn, prevent that damage. When damage is prevented this way, ~ deals that much damage to that source's controller and you draw that many cards.",
    &[
        ("When damage is prevented", "If damage is prevented"),
        ("and you draw", "and that player draws"),
        ("that many cards", "a card"),
        (" and you draw that many cards", ""),
    ],
    &[
        (r#""count":"Triggering""#, r#""count":2"#),
        (r#"{"Draw":{"count""#, r#"{"Draw":{"who":"Opponents","count""#),
    ],
)]
#[case::the_next_time_instead(
    r#"{"Spell":{"effects":[{"Choose":{"from":{"Each":[{"AnyOf":[{"In":"Battlefield"},{"In":"Stack"},{"In":"Command"}]}]},"as":"source"}},{"Shield":{"when":{"Damage":{"to":"You","source":[{"Is":{"Bound":"source"}}]}},"by":{"InsteadNext":[{"DealDamage":{"source":{"Bound":"source"},"to":"You","amount":"Triggering"}},{"DealDamage":{"to":{"ControllerOf":{"Bound":"source"}},"amount":"Triggering"}}]},"duration":"UntilEndOfTurn"}}]}}"#,
    "The next time a source of your choice would deal damage to you this turn, instead that source deals that much damage to you and ~ deals that much damage to that source's controller.",
    &[
        ("instead that source", "that source"),
        ("much damage to you and", "much damage to any target and"),
        ("controller", "owner"),
    ],
    &[
        (r#""InsteadNext""#, r#""PreventNextAnd""#),
        (r#""source":{"Bound":"source"},"to":"You""#, r#""to":"You""#),
    ],
)]
#[case::the_next_time_turned_back(
    r#"{"Spell":{"effects":[{"Choose":{"from":{"Each":[{"AnyOf":[{"In":"Battlefield"},{"In":"Stack"},{"In":"Command"}]}]},"as":"source"}},{"Shield":{"when":{"Damage":{"source":[{"Is":{"Bound":"source"}}]}},"by":{"InsteadNext":[{"DealDamage":{"source":"Dealer","to":{"ControllerOf":"Dealer"},"amount":"Triggering"}}]},"duration":"UntilEndOfTurn"}}]}}"#,
    "The next time a source of your choice would deal damage this turn, that damage is dealt to that source's controller instead.",
    &[
        ("source's controller", "source's owner"),
        (" instead", ""),
        ("this turn", "this combat"),
    ],
    &[
        (r#""ControllerOf""#, r#""OwnerOf""#),
        (r#""amount":"Triggering""#, r#""amount":1"#),
    ],
)]
#[case::the_next_time_by_a_kind(
    r#"{"Activated":{"cost":"{1}","effects":[{"Shield":{"when":{"Damage":{"to":"You","source":[{"AnyOf":[{"Type":"Instant"},{"Type":"Sorcery"}]}]}},"by":{"InsteadNext":[{"DealDamage":{"source":"Dealer","to":{"ControllerOf":"Dealer"},"amount":"Triggering"}}]},"duration":"UntilEndOfTurn"}}]}}"#,
    "{1}: The next time an instant or sorcery spell would deal damage to you this turn, that spell deals that damage to its controller instead.",
    &[
        ("instant or sorcery", "instant"),
        ("to its controller", "to its owner"),
        ("damage to you", "damage to any target"),
        (" instead", ""),
    ],
    &[
        (r#""Type":"Sorcery""#, r#""Type":"Creature""#),
        (r#""to":"You","source""#, r#""source""#),
    ],
)]
#[case::the_next_time_destroyed(
    r#"{"Activated":{"cost":[{"Mana":"{B}"},"SacrificeSelf"],"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Shield":{"when":{"Damage":{"to":{"Target":0}}},"by":{"InsteadNext":[{"Destroy":{"what":{"Target":0}}}]},"duration":"UntilEndOfTurn"}}]}}"#,
    "{B}, Sacrifice this creature: The next time damage would be dealt to target creature this turn, destroy that creature instead.",
    &[
        ("target creature", "any target"),
        ("destroy that", "exile that"),
        (" instead", ""),
        ("The next time", "Whenever"),
    ],
    &[
        (r#""InsteadNext""#, r#""PreventNextAnd""#),
        (r#"{"Destroy":{"what":{"Target":0}}}"#, r#"{"Destroy":{"what":"This"}}"#),
    ],
)]
#[case::exhaust_with_a_time(
    r#"{"Activated":{"cost":"{5}{B}","timing":"Sorcery","limit":"OncePerGame","targets":[{"what":{"Object":[{"AnyOf":[{"Type":"Creature"},{"Type":"Planeswalker"}]},{"OwnedBy":"You"},{"In":"Graveyard"}]}}],"effects":[{"Move":{"what":{"Target":0},"to":{"Battlefield":{}}}},{"PutCounters":{"on":"This","counter":"+1/+1"}}]}}"#,
    "Exhaust — {5}{B}: Return target creature or planeswalker card from your graveyard to the battlefield. Put a +1/+1 counter on ~. Activate only as a sorcery.",
    &[
        (" Activate only as a sorcery.", ""),
        ("as a sorcery", "during your turn"),
    ],
    &[
        (r#""limit":"OncePerGame","#, ""),
        (r#""timing":"Sorcery","#, ""),
    ],
)]
#[case::any_creature_card_put_there(
    r#"{"Replacement":{"when":{"Enters":{"what":["This"]}},"by":{"AsCopy":{"of":[{"Type":"Creature"},{"ArrivedFrom":"Battlefield"},{"In":"Graveyard"}],"except":[{"AddSubtype":"Phyrexian"}]}}}}"#,
    "You may have this creature enter as a copy of any creature card in a graveyard that was put there from the battlefield this turn, except it's a Phyrexian in addition to its other types.",
    &[
        ("the battlefield this turn", "a library this turn"),
        (" this turn", ""),
        ("any creature card", "any card"),
        ("Phyrexian", "Zombie"),
        ("You may have this creature enter", "This creature enters"),
    ],
    &[
        (r#""Battlefield""#, r#""Library""#),
        (r#""Creature""#, r#""Artifact""#),
    ],
)]
#[case::put_there_from_a_library(
    r#"{"Triggered":{"when":{"StepBegins":{"step":"End","whose":"You"}},"targets":[{"what":{"Object":[{"AnyOf":[{"Type":"Artifact"},{"Type":"Creature"}]},{"OwnedBy":"Opponents"},{"ArrivedFrom":"Library"},{"In":"Graveyard"}]}}],"effects":[{"Move":{"what":{"Target":0},"to":{"Battlefield":{"under":"You"}}}}]}}"#,
    "At the beginning of your end step, choose target artifact or creature card in an opponent's graveyard that was put there from their library this turn. Put it onto the battlefield under your control.",
    &[
        ("from their library", "from the battlefield"),
        ("their library", "your library"),
        (" this turn", ""),
        ("under your control", "under its owner's control"),
    ],
    &[
        (r#""ArrivedFrom":"Library""#, r#""ArrivedFrom":"Battlefield""#),
        (r#""OwnedBy":"Opponents""#, r#""OwnedBy":"You""#),
    ],
)]
#[case::chooses_a_listed_word(
    r#"{"Replacement":{"when":{"Enters":{"what":["This"]}},"by":{"ChooseWord":["Elemental","Elf","Faerie","Giant","Goblin","Kithkin","Merfolk","Treefolk"]}}}"#,
    "As this artifact enters, choose Elemental, Elf, Faerie, Giant, Goblin, Kithkin, Merfolk, or Treefolk.",
    &[
        ("Elemental, Elf", "Elf, Elemental"),
        (", or Treefolk", ", and Treefolk"),
        ("Merfolk, ", ""),
        ("As this artifact enters", "When this artifact enters"),
    ],
    &[
        (r#""Goblin","#, ""),
        (r#""Elf""#, r#""Dwarf""#),
    ],
)]
#[case::a_number_equal_to_mana_spent(
    r#"{"Triggered":{"when":{"SpellCast":{"what":[{"Not":{"Type":"Creature"}}],"by":"You"}},"effects":[{"Counter":{"what":"Triggering"}},{"CreateToken":{"token":{"Custom":{"name":"Merfolk","colors":["Blue"],"types":["Creature"],"subtypes":["Merfolk"],"power":1,"toughness":1}},"count":{"Stat":{"of":"Triggering","stat":"ManaSpent"}}}}]}}"#,
    "Whenever you cast a noncreature spell, counter that spell. Create a number of 1/1 blue Merfolk creature tokens equal to the amount of mana spent to cast that spell.",
    &[
        ("equal to the amount of mana spent", "equal to twice the amount of mana spent"),
        ("1/1", "1/2"),
        ("a number of", "two"),
        ("noncreature spell", "creature spell"),
    ],
    &[
        (r#""ManaSpent""#, r#""ManaValue""#),
        (r#""power":1"#, r#""power":2"#),
        (r#""Blue""#, r#""Red""#),
    ],
)]
#[case::a_number_of_counters_among(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"targets":[{"what":"Player"}],"effects":[{"CreateToken":{"token":{"Custom":{"name":"Saproling","colors":["Green"],"types":["Creature"],"subtypes":["Saproling"],"power":1,"toughness":1}},"count":{"AnyCounters":{"Each":[{"Type":"Creature"},{"ControlledBy":{"Target":0}}]}}}}]}}"#,
    "When ~ enters, create a number of 1/1 green Saproling creature tokens equal to the number of counters among creatures target player controls.",
    &[
        ("counters among creatures", "creatures"),
        ("target player controls", "you control"),
        ("Saproling", "Elf"),
    ],
    &[
        (r#""Type":"Creature"},{"ControlledBy""#, r#""Type":"Artifact"},{"ControlledBy""#),
        (r#""Green""#, r#""White""#),
    ],
)]
#[case::destroyed_the_next_time(
    r#"{"Activated":{"cost":[{"Mana":"{B}"},"SacrificeSelf"],"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Shield":{"when":{"Damage":{"to":{"Target":0}}},"by":{"InsteadNext":[{"Destroy":{"what":{"Target":0}}}]},"duration":"UntilEndOfTurn"}}]}}"#,
    "{B}, Sacrifice this creature: The next time damage would be dealt to target creature this turn, destroy that creature instead.",
    &[
        ("The next time damage", "If damage"),
        ("target creature this turn", "target creature"),
        ("destroy that creature instead", "destroy that creature"),
        ("destroy that", "exile that"),
    ],
    &[
        (r#""UntilEndOfTurn""#, r#""UntilYourNextTurn""#),
        (r#""Type":"Creature""#, r#""Type":"Artifact""#),
    ],
)]
#[case::the_creature_that_entered(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":[{"AnyOf":["This",{"Not":{"AnyOf":[{"Not":{"Subtype":"Cat"}},{"Not":"Other"},{"Not":{"ControlledBy":"You"}}]}}]}],"to":"Battlefield"}},"targets":[{"what":{"Object":[{"Subtype":"Equipment"},{"ControlledBy":"You"}]},"bounds":{"min":0,"max":1}}],"effects":[{"Attach":{"what":{"Target":0},"to":"Triggering"}}]}}"#,
    "Whenever ~ or another Cat you control enters, attach up to one target Equipment you control to that creature.",
    &[
        ("another Cat", "another creature"),
        ("Equipment you control to", "Equipment to"),
        ("to that creature", "to ~"),
        ("up to one target", "target"),
    ],
    &[
        (r#""to":"Triggering""#, r#""to":"This""#),
        (r#""Cat""#, r#""Dog""#),
    ],
)]
#[case::the_one_targeted(
    r#"{"Triggered":{"when":{"BecomesTarget":{"what":[{"Type":"Creature"},{"ControlledBy":"You"},{"In":"Battlefield"}],"by":[{"AnyOf":[{"Type":"Instant"},{"Type":"Sorcery"}]}]}},"effects":[{"Continuous":{"affected":"TriggeringFirst","mods":[{"ModifyPT":{"power":3,"toughness":3}}],"duration":"UntilEndOfTurn"}}]}}"#,
    "Whenever a creature you control becomes the target of an instant or sorcery spell, that creature gets +3/+3 until end of turn.",
    &[
        ("+3/+3", "+2/+2"),
        ("instant or sorcery spell", "instant spell"),
        ("that creature gets", "this creature gets"),
        (" until end of turn", ""),
    ],
    &[
        (r#""TriggeringFirst""#, r#""This""#),
        (r#""Sorcery""#, r#""Creature""#),
    ],
)]
#[case::who_made_you_discard(
    r#"{"Triggered":{"when":{"Caused":{"inner":{"Discarded":{"what":["This"],"by":"You"}},"by":"Opponents"}},"from":"Graveyard","effects":[{"LoseLife":{"who":"R115Causer","amount":5}}]}}"#,
    "When a spell or ability an opponent controls causes you to discard this card, that player loses 5 life.",
    &[
        ("that player", "you"),
        ("an opponent controls", "you control"),
        ("5 life", "4 life"),
    ],
    &[
        (r#""R115Causer""#, r#""You""#),
        (r#""by":"Opponents""#, r#""by":"EachPlayer""#),
    ],
)]
#[case::dealt_by_a_single_source(
    r#"{"Triggered":{"when":{"DealsDamage":{"source":[],"to":"Opponents"}},"if":{"AtTrigger":{"Compare":{"left":"Triggering","op":"Ge","right":3}}},"effects":[{"Discard":{"who":"Triggering"}}]}}"#,
    "Whenever an opponent is dealt 3 or more damage by a single source, that player discards a card.",
    &[
        ("3 or more", "2 or more"),
        ("an opponent", "a player"),
        ("that player", "each opponent"),
    ],
    &[
        (r#""right":3"#, r#""right":4"#),
        (r#""who":"Triggering""#, r#""who":"Opponents""#),
    ],
)]
#[case::each_other_player(
    r#"{"Triggered":{"when":{"Nth":{"event":{"SpellCast":{"what":[{"Compare":{"stat":"Colors","op":"Ge","to":2}}]}},"nth":1}},"effects":[{"Draw":{"who":{"PlayersWhere":{"who":"EachPlayer","test":{"Not":{"Among":"TriggeringPlayer"}}}}}}]}}"#,
    "Whenever a player casts their first multicolored spell each turn, each other player draws a card.",
    &[
        ("each other player", "each player"),
        ("each other player", "each opponent"),
        ("their first", "their second"),
        ("draws a card", "draws two cards"),
    ],
    &[
        (r#""Among":"TriggeringPlayer""#, r#""Among":"You""#),
        (r#""nth":1"#, r#""nth":2"#),
    ],
)]
#[case::attacking_player(
    r#"{"Triggered":{"when":{"Batch":{"DealsDamage":{"source":[],"to":"This","combat":true}}},"effects":[{"GainLife":{"amount":"Triggering"}},{"LoseLife":{"who":"ActivePlayer","amount":"Triggering"}}]}}"#,
    "Whenever this creature is dealt combat damage, you gain that much life and attacking player loses that much life.",
    &[
        ("attacking player", "defending player"),
        ("dealt combat damage", "dealt damage"),
        ("you gain that much", "you lose that much"),
    ],
    &[
        (r#""ActivePlayer""#, r#""Defending""#),
        (r#""combat":true"#, r#""combat":false"#),
    ],
)]
#[case::a_creature_and_their_graveyard(
    r#"{"Spell":{"targets":[{"what":"Opponent"}],"effects":[{"Choose":{"who":{"Target":0},"from":{"Each":[{"Type":"Creature"},{"ControlledBy":{"Target":0}}]},"as":"picked"}},{"Exile":{"what":{"Bound":"picked"}}},{"Exile":{"what":{"Each":[{"In":"Graveyard"},{"OwnedBy":{"Target":0}}]}}}]}}"#,
    "Target opponent exiles a creature they control and their graveyard.",
    &[
        ("and their graveyard", "and your graveyard"),
        ("and their graveyard", "or their graveyard"),
        (" and their graveyard", ""),
        ("a creature they control", "a permanent they control"),
    ],
    &[
        (r#""In":"Graveyard""#, r#""In":"Hand""#),
        (r#"{"OwnedBy":{"Target":0}}"#, r#"{"OwnedBy":"You"}"#),
    ],
)]
#[case::it_and_the_card(
    r#"{"Activated":{"cost":[{"Mana":"{R}{R}"},"Tap"],"targets":[{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"You"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":["CantBeBlocked"],"duration":"UntilEndOfTurn"}},{"DelayedTrigger":{"when":{"StepBegins":{"step":"EndCombat"}},"effects":[{"Together":{"effects":[{"Destroy":{"what":{"Target":0}}},{"Destroy":{"what":"This"}}]}}]}}]}}"#,
    "{R}{R}, {T}: Target creature you control can't be blocked this turn. Destroy it and this creature at end of combat.",
    &[
        ("and this creature", ""),
        ("end of combat", "end of turn"),
        ("Destroy it", "Exile it"),
    ],
    &[
        (r#"{"Destroy":{"what":"This"}}"#, r#"{"Exile":{"what":"This"}}"#),
        (r#""EndCombat""#, r#""End""#),
    ],
)]
#[case::exiled_with_a_counter(
    r#"{"Triggered":{"when":{"StepBegins":{"step":"End","whose":"You"}},"targets":[{"what":{"Object":[{"Supertype":"Legendary"},{"Type":"Creature"},{"In":"Graveyard"}]},"bounds":{"min":0,"max":1}}],"effects":[{"Exile":{"what":{"Target":0},"as":"exiled"}},{"PutCounters":{"on":{"Bound":"exiled"},"counter":{"Other":"memory"}}}]}}"#,
    "At the beginning of your end step, exile up to one target legendary creature card from a graveyard with a memory counter on it.",
    &[
        ("a memory counter", "two memory counters"),
        (" with a memory counter on it", ""),
        ("from a graveyard", "from your graveyard"),
        ("up to one target", "target"),
    ],
    &[
        (r#""memory""#, r#""time""#),
        (r#"{"Bound":"exiled"}"#, r#""This""#),
    ],
)]
#[case::an_additional_counter(
    r#"{"Triggered":{"when":{"DealsDamage":{"source":[{"Type":"Creature"},{"ControlledBy":"You"},{"HasKeywordNamed":"Toxic"}],"to":"EachPlayer","combat":true}},"effects":[{"PutCounters":{"on":"Triggering","counter":"poison"}}]}}"#,
    "Whenever a creature you control with toxic deals combat damage to a player, that player gets an additional poison counter.",
    &[
        ("an additional poison", "two additional poison"),
        ("that player gets", "you get"),
        ("poison counter", "energy counter"),
        ("with toxic", "with infect"),
    ],
    &[
        (r#""on":"Triggering""#, r#""on":"You""#),
    ],
)]
#[case::remove_every_counter(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"You"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"AddKeyword":"Hexproof"}],"duration":"UntilEndOfTurn"}},{"RemoveCounters":{"from":{"Target":0},"counter":"-1/-1","count":{"Counters":{"on":{"Target":0},"counter":"-1/-1"}}}}]}}"#,
    "Target creature you control gains hexproof until end of turn. Remove all -1/-1 counters from it.",
    &[
        ("Remove all", "Remove two"),
        ("-1/-1 counters", "+1/+1 counters"),
        ("from it", "from this creature"),
    ],
    &[
        (r#""count":{"Counters":{"on":{"Target":0},"counter":"-1/-1"}}"#, r#""count":1"#),
    ],
)]
#[case::remove_them(
    r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep","whose":"You"}},"effects":[{"PutCounters":{"on":"This","counter":{"Other":"tide"}}},{"If":{"condition":{"Compare":{"left":{"Counters":{"on":"This","counter":{"Other":"tide"}}},"op":"Ge","right":4}},"then":[{"RemoveCounters":{"from":"This","counter":{"Other":"tide"},"count":{"Counters":{"on":"This","counter":{"Other":"tide"}}}}}]}}]}}"#,
    "At the beginning of your upkeep, put a tide counter on ~. Then if there are four or more tide counters on ~, remove them.",
    &[
        ("remove them", "remove it"),
        ("four or more", "three or more"),
        ("tide counters on ~, remove", "tide counters on ~, double"),
    ],
    &[
        (r#""Ge","right":4"#, r#""Ge","right":5"#),
        (r#""count":{"Counters":{"on":"This","counter":{"Other":"tide"}}}"#, r#""count":4"#),
    ],
)]
#[case::abilities_silenced(
    r#"{"Activated":{"cost":[{"Mana":"{1}"},"Tap"],"condition":{"Compare":{"left":{"Counters":{"on":"This","counter":{"Other":"brick"}}},"op":"Ge","right":3}},"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":["CantAttack","CantBlock"],"duration":"UntilYourNextTurn"}},{"Rule":{"rule":{"Cant":{"who":"EachPlayer","action":{"ActivateKind":{"kind":"Every","sources":[{"Is":{"Target":0}}]}}}},"duration":"UntilYourNextTurn"}}]}}"#,
    "{1}, {T}: Until your next turn, target creature can't attack or block and its activated abilities can't be activated. Activate only if there are three or more brick counters on this artifact.",
    &[
        ("its activated abilities can't", "its triggered abilities can't"),
        (" and its activated abilities can't be activated", ""),
        ("three or more brick", "two or more brick"),
    ],
    &[
        (r#""kind":"Every""#, r#""kind":"Loyalty""#),
        (r#""UntilYourNextTurn"}}]}}"#, r#""Forever"}}]}}"#),
    ],
)]
#[case::otherwise_after_if_you_do(
    r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep","whose":"You"}},"effects":[{"Choose":{"from":{"Each":[{"Type":"Creature"},"Other",{"ControlledBy":"You"}]},"as":"picked"}},{"Move":{"what":{"Bound":"picked"},"to":"Hand","as":"moved2"}},{"If":{"condition":{"Compare":{"left":{"Bound":"moved2~moved"},"op":"Ge","right":1}},"then":[{"PutCounters":{"on":"This","counter":"+1/+1"}}]}},{"If":{"condition":{"Compare":{"left":{"Bound":"moved2~moved"},"op":"Le","right":0}},"then":[{"May":{"effects":[{"Move":{"what":"This","to":"Hand"}}]}}]}}]}}"#,
    "At the beginning of your upkeep, return another creature you control to its owner's hand. If you do, put a +1/+1 counter on this creature. Otherwise, you may return this creature to its owner's hand.",
    &[
        ("Otherwise, you may", "If you do, you may"),
        ("another creature", "a creature"),
        ("you may return this", "return this"),
    ],
    &[
        (r#""op":"Le","right":0"#, r#""op":"Le","right":1"#),
        (r#""op":"Ge","right":1"#, r#""op":"Ge","right":2"#),
    ],
)]
#[case::unless_it_is_so(
    r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep","whose":"You"}},"effects":[{"If":{"condition":{"Compare":{"left":{"LowestLife":"Opponents"},"op":"Ge","right":11}},"then":[{"LoseLife":{"amount":1}}]}}]}}"#,
    "At the beginning of your upkeep, you lose 1 life unless an opponent has 10 or less life.",
    &[
        ("10 or less", "9 or less"),
        ("an opponent has", "you have"),
        ("or less", "or more"),
        ("unless", "if"),
    ],
    &[
        (r#""right":11"#, r#""right":10"#),
        (r#""LowestLife""#, r#""HighestLife""#),
    ],
)]
#[case::one_of_two_zones(
    r#"{"Spell":{"effects":[{"Search":{"filter":[{"Type":"Creature"}],"reveal":true,"as":"found"}},{"ChooseValue":{"kind":{"Options":["Hand","Graveyard"]},"as":"way2"}},{"If":{"condition":{"ChosenWord":{"name":"way2","word":"Graveyard"}},"then":[{"Move":{"what":{"Bound":"found"},"to":"Graveyard"}}],"otherwise":[{"Move":{"what":{"Bound":"found"},"to":"Hand"}}]}},{"Shuffle":{}}]}}"#,
    "Search your library for a creature card, reveal it, put it into your hand or graveyard, then shuffle.",
    &[
        ("hand or graveyard", "hand and graveyard"),
        ("hand or graveyard", "graveyard"),
        (", reveal it", ""),
        ("a creature card", "a land card"),
    ],
    &[
        (r#"{"Move":{"what":{"Bound":"found"},"to":"Hand"}}"#, r#"{"Move":{"what":{"Bound":"found"},"to":"Command"}}"#),
        (r#""word":"Graveyard""#, r#""word":"Hand""#),
    ],
)]
#[case::battlefield_or_hand(
    r#"{"Triggered":{"when":{"Did":{"action":"Mutated","what":["This"]}},"effects":[{"ExileUntil":{"filter":[{"Not":{"Type":"Land"}},{"AnyOf":[{"Type":"Artifact"},{"Type":"Battle"},{"Type":"Creature"},{"Type":"Enchantment"},{"Type":"Land"},{"Type":"Planeswalker"}]}],"as":"found_exiled","exiled_as":"revealed2"}},{"ChooseValue":{"kind":{"Options":["Battlefield","Hand"]},"as":"way3"}},{"If":{"condition":{"ChosenWord":{"name":"way3","word":"Hand"}},"then":[{"Move":{"what":{"Bound":"found_exiled"},"to":"Hand"}}],"otherwise":[{"Move":{"what":{"Bound":"found_exiled"},"to":{"Battlefield":{}}}}]}}]}}"#,
    "Whenever this creature mutates, exile cards from the top of your library until you exile a nonland permanent card. Put that card onto the battlefield or into your hand.",
    &[
        ("or into your hand", "or into your graveyard"),
        ("a nonland permanent card", "a permanent card"),
        ("onto the battlefield or", "onto the battlefield tapped or"),
    ],
    &[
        (r#"{"Battlefield":{}}"#, r#"{"Battlefield":{"tapped":true}}"#),
    ],
)]
#[case::they_take_control(
    r#"{"Activated":{"cost":[{"Mana":"{2}"},"Tap"],"targets":[{"what":"Opponent"},{"what":{"Object":["Other",{"ControlledBy":"You"}]}}],"effects":[{"Continuous":{"affected":{"Target":1},"mods":[{"SetController":{"Target":0}}],"duration":"Forever"}},{"If":{"condition":{"CountOf":{"subject":{"Target":1},"selector":[{"ControlledBy":{"Target":0}}],"op":"Ge","right":1}},"then":[{"Draw":{}}]}}]}}"#,
    "{2}, {T}: Target opponent gains control of another target permanent you control. If they do, you draw a card.",
    &[
        ("Target opponent gains", "You gain"),
        ("another target permanent", "target permanent"),
        ("If they do", "If you do"),
        ("If they do", "If they don't"),
    ],
    &[
        (r#""duration":"Forever""#, r#""duration":"UntilEndOfTurn""#),
        (r#""selector":[{"ControlledBy":{"Target":0}}]"#, r#""selector":[]"#),
    ],
)]
#[case::control_is_lost(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"Opponents"}]}}],"effects":[{"Untap":{"what":{"Target":0}}},{"Continuous":{"affected":{"Target":0},"mods":[{"SetController":"You"}],"duration":"UntilEndOfTurn"}},{"Continuous":{"affected":{"Target":0},"mods":[{"AddKeyword":"Haste"}],"duration":"UntilEndOfTurn"}},{"DelayedTrigger":{"when":{"Did":{"action":"ChangedController","what":[{"Is":{"Target":0}}]}},"effects":[{"Tap":{"what":{"Target":0}}}]}}]}}"#,
    "Untap target creature an opponent controls and gain control of it until end of turn. That creature gains haste until end of turn. When you lose control of the creature, tap it.",
    &[
        ("When you lose control", "When you gain control"),
        ("tap it", "untap it"),
        (" until end of turn. That", ". That"),
        ("That creature gains", "This creature gains"),
    ],
    &[
        (r#""ChangedController""#, r#""Mutated""#),
        (r#"{"Tap":{"what":{"Target":0}}}"#, r#"{"Tap":{"what":"This"}}"#),
    ],
)]
#[case::hurt_this_way(
    r#"{"Activated":{"cost":[{"Mana":"{3}"},"Tap","SacrificeSelf"],"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":3}},{"Bind":{"what":{"Each":[{"Subtype":"Werewolf"},"DamagedThisWay"]},"as":"hurt"}},{"Destroy":{"what":{"Bound":"hurt"}}}]}}"#,
    "{3}, {T}, Sacrifice this artifact: It deals 3 damage to target creature. If a Werewolf is dealt damage this way, destroy it.",
    &[
        ("a Werewolf is", "a Vampire is"),
        ("dealt damage this way", "dealt damage this turn"),
        ("destroy it", "exile it"),
    ],
    &[
        (r#""Subtype":"Werewolf""#, r#""Subtype":"Wolf""#),
        (r#","DamagedThisWay""#, ""),
        (r#""DamagedThisWay""#, r#"{"DamagedBy":"This"}"#),
        (r#"{"Bound":"hurt"}"#, r#"{"Target":0}"#),
    ],
)]
#[case::who_controls_most(
    r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep","whose":"You"}},"if":{"Compare":{"left":{"Players":{"PlayersWhere":{"who":"EachPlayer","test":{"Compare":{"left":{"Count":[{"Type":"Creature"},{"ControlledBy":"You"}]},"op":"Gt","right":{"Largest":{"who":"OtherPlayers","of":[{"Type":"Creature"}]}}}}}}},"op":"Ge","right":1}},"effects":[{"Continuous":{"affected":"This","mods":[{"SetController":{"PlayersWhere":{"who":"EachPlayer","test":{"Compare":{"left":{"Count":[{"Type":"Creature"},{"ControlledBy":"You"}]},"op":"Gt","right":{"Largest":{"who":"OtherPlayers","of":[{"Type":"Creature"}]}}}}}}}],"duration":"Forever"}}]}}"#,
    "At the beginning of your upkeep, if a player controls more creatures than each other player, the player who controls the most creatures gains control of this creature.",
    &[
        ("the player who controls the most creatures", "that player's opponent"),
        ("the most creatures gains", "the fewest creatures gains"),
        ("the most creatures gains", "the most artifacts gains"),
        ("more creatures than each", "more creatures than any"),
    ],
    &[
        (r#""SetController":{"PlayersWhere":{"who":"EachPlayer""#, r#""SetController":{"PlayersWhere":{"who":"Opponents""#),
        (r#""duration":"Forever""#, r#""duration":"UntilEndOfTurn""#),
    ],
)]
#[case::the_chosen_cards(
    r#"{"Spell":{"targets":[{"what":"Opponent"}],"effects":[{"Reveal":{"what":{"Each":[{"In":"Hand"},{"OwnedBy":{"Target":0}}]}}},{"Choose":{"from":{"Each":[{"AnyOf":[{"Type":"Artifact"},{"Type":"Creature"}]},{"In":"Hand"},{"OwnedBy":{"Target":0}}]},"as":"fromhand"}},{"Choose":{"from":{"Each":[{"AnyOf":[{"Type":"Artifact"},{"Type":"Creature"}]},{"In":"Graveyard"},{"OwnedBy":{"Target":0}}]},"as":"fromgrave"}},{"Exile":{"what":{"Bound":"fromhand"}}},{"Exile":{"what":{"Bound":"fromgrave"}}}]}}"#,
    "Target opponent reveals their hand. You choose an artifact or creature card from it, then choose an artifact or creature card from their graveyard. Exile the chosen cards.",
    &[
        ("the chosen cards", "the chosen card"),
        ("then choose", "then discard"),
        ("their graveyard", "your graveyard"),
        ("Exile the", "Destroy the"),
    ],
    &[
        (r#"{"Exile":{"what":{"Bound":"fromgrave"}}}"#, r#"{"Exile":{"what":{"Bound":"fromhand"}}}"#),
    ],
)]
#[case::other_than_the_chosen(
    r#"{"Activated":{"cost":[{"Mana":"{U}"},"Tap"],"timing":"Sorcery","targets":[{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"You"}]}}],"effects":[{"BecomeCopy":{"what":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"},{"Not":{"Is":{"Target":0}}}]},"of":{"Target":0},"except":[{"RemoveSupertype":"Legendary"}],"duration":"UntilEndOfTurn"}}]}}"#,
    "{U}, {T}: Choose target creature you control. Each creature you control other than the chosen creature becomes a copy of that creature until end of turn, except it isn't legendary. Activate only as a sorcery.",
    &[
        ("other than the chosen creature ", ""),
        ("Each creature you control", "Each creature"),
        ("isn't legendary", "is legendary"),
    ],
    &[
        (r#"{"Not":{"Is":{"Target":0}}}"#, r#""Other""#),
    ],
)]
#[case::one_damage_to_two(
    r#"{"Spell":{"effects":[{"Together":{"effects":[{"DealDamage":{"to":{"Each":[{"Type":"Creature"},{"Color":"White"}]},"amount":2}},{"DealDamage":{"to":{"PlayersWhere":{"who":"EachPlayer","test":{"Compare":{"left":{"Count":[{"Type":"Creature"},{"Color":"White"},{"ControlledBy":"You"}]},"op":"Ge","right":1}}}},"amount":2}}]}}]}}"#,
    "~ deals 2 damage to each white creature and each player who controls a white creature.",
    &[
        ("and each player", "or each player"),
        ("who controls a white creature", "who controls a black creature"),
        ("each player who", "each opponent who"),
        ("2 damage", "3 damage"),
    ],
    &[
        (r#""Color":"White"},{"ControlledBy":"You"}"#, r#""Color":"White"},{"ControlledBy":"Opponents"}"#),
        (r#""right":1"#, r#""right":2"#),
    ],
)]
#[case::and_skip_a_step(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"from":"Battlefield","to":"Graveyard"}},"effects":[{"Bind":{"what":{"Arrived":{"of":"This","zone":"Graveyard"}},"as":"card"}},{"DelayedTrigger":{"when":{"StepBegins":{"step":"End"}},"effects":[{"Move":{"what":{"Bound":"card"},"to":{"Battlefield":{}}}}]}},{"Rule":{"rule":{"Cant":{"who":"You","action":{"SkipStep":"Draw"}}},"duration":"UntilSkipped"}}]}}"#,
    "When this creature dies, return it to the battlefield under its owner's control at the beginning of the next end step and you skip your next draw step.",
    &[
        ("and you skip", "and skip"),
        ("your next draw step", "your next untap step"),
        (" and you skip your next draw step", ""),
    ],
    &[
        (r#""SkipStep":"Draw""#, r#""SkipStep":"Untap""#),
        (r#""who":"You""#, r#""who":"Opponents""#),
    ],
)]
#[case::of_their_choice(
    r#"{"Triggered":{"when":{"DealsDamage":{"source":[],"to":"This"}},"effects":[{"Sacrifice":{"who":{"ControllerOf":"Dealer"},"filter":[],"count":"Triggering"}}]}}"#,
    "Whenever a source deals damage to this creature, that source's controller sacrifices that many permanents of their choice.",
    &[
        ("of their choice", "of your choice"),
        ("that many permanents", "that many creatures"),
        ("source's controller", "source's owner"),
    ],
    &[
        (r#""ControllerOf""#, r#""OwnerOf""#),
        (r#""count":"Triggering""#, r#""count":2"#),
    ],
)]
#[case::two_of_their_choice(
    r#"{"Spell":{"targets":[{"what":"Player"}],"effects":[{"Sacrifice":{"who":{"Target":0},"filter":[{"Type":"Artifact"}]}},{"Sacrifice":{"who":{"Target":0},"filter":[{"Type":"Land"}]}},{"DealDamage":{"to":{"Target":0},"amount":2}}]}}"#,
    "Target player sacrifices an artifact and a land of their choice. ~ deals 2 damage to that player.",
    &[
        ("an artifact and a land", "an artifact or a land"),
        ("of their choice", "of your choice"),
        ("to that player", "to you"),
    ],
    &[
        (r#""Type":"Land""#, r#""Type":"Creature""#),
    ],
)]
#[case::ability_of_a_source(
    r#"{"Activated":{"cost":[{"Mana":"{G}"},"Tap"],"targets":[{"what":{"Object":[{"AnyOf":[{"Ability":"Activated"},{"Ability":"Triggered"}]},{"ControlledBy":"You"},{"FromSource":[{"Type":"Enchantment"}]}]}}],"effects":[{"CopyAbility":{"what":{"Target":0},"new_targets":true}}]}}"#,
    "{G}, {T}: Copy target activated or triggered ability you control from an enchantment source. You may choose new targets for the copy.",
    &[
        ("activated or triggered ability", "activated ability"),
        ("an enchantment source", "an artifact source"),
        (" from an enchantment source", ""),
        ("you control from", "you don't control from"),
        ("the copy", "the copies"),
    ],
    &[
        (r#"{"Ability":"Triggered"}"#, r#""Spell""#),
        (r#"{"ControlledBy":"You"}"#, r#"{"ControlledBy":"Opponents"}"#),
    ],
)]
#[case::another_source(
    r#"{"Activated":{"cost":[{"Mana":"{1}"},"Tap"],"targets":[{"what":{"Object":[{"AnyOf":[{"Ability":"Activated"},{"Ability":"Triggered"}]},{"ControlledBy":"You"},{"FromSource":["Other",{"Supertype":"Legendary"},{"Not":"Commander"}]}]}}],"effects":[{"CopyAbility":{"what":{"Target":0},"new_targets":true}}]}}"#,
    "{1}, {T}: Copy target activated or triggered ability you control from another legendary source that's not a commander. You may choose new targets for the copy.",
    &[
        ("another legendary", "a legendary"),
        (" that's not a commander", ""),
        ("legendary source", "basic source"),
    ],
    &[
        (r#""Other","#, ""),
        (r#"{"Not":"Commander"}"#, r#""Commander""#),
    ],
)]
#[case::noncreature_source(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"AnyOf":[{"Ability":"Activated"},{"Ability":"Triggered"}]},{"FromSource":[{"Not":{"Type":"Creature"}}]}]}}],"effects":[{"Counter":{"what":{"Target":0}}}]}}"#,
    "Counter target activated or triggered ability from a noncreature source.",
    &[
        ("noncreature source", "creature source"),
        ("activated or triggered", "triggered"),
    ],
    &[
        (r#"{"Not":{"Type":"Creature"}}"#, r#"{"Not":{"Type":"Artifact"}}"#),
    ],
)]
#[case::three_zones_by_one_name(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Enchantment"}]}}],"effects":[{"Exile":{"what":{"Target":0}}},{"Exile":{"what":{"Each":[{"SharesName":{"Target":0}},{"In":"Graveyard"},{"OwnedBy":{"ControllerOf":{"Target":0}}}]}}},{"Choose":{"from":{"Each":[{"SharesName":{"Target":0}},{"In":"Hand"},{"OwnedBy":{"ControllerOf":{"Target":0}}}]},"count":{"min":0,"max":{"Count":[{"In":"Hand"},{"OwnedBy":{"ControllerOf":{"Target":0}}}]}},"as":"picked2"}},{"Exile":{"what":{"Bound":"picked2"}}},{"Search":{"of":{"ControllerOf":{"Target":0}},"filter":[{"SharesName":{"Target":0}}],"count":{"min":0,"max":{"Count":[{"In":"Library"},{"OwnedBy":{"ControllerOf":{"Target":0}}}]}},"as":"found3"}},{"Exile":{"what":{"Bound":"found3"}}},{"Shuffle":{"who":{"ControllerOf":{"Target":0}}}}]}}"#,
    "Exile target enchantment. Search its controller's graveyard, hand, and library for all cards with the same name as that enchantment and exile them. Then that player shuffles.",
    &[
        ("graveyard, hand, and library", "graveyard and library"),
        ("graveyard, hand, and library", "graveyard, hand, or library"),
        ("all cards", "any number of cards"),
        ("all cards", "up to four cards"),
        ("its controller's", "its owner's"),
        ("exile them", "destroy them"),
        (" Then that player shuffles.", ""),
    ],
    &[
        (r#"{"In":"Hand"}"#, r#"{"In":"Library"}"#),
        (r#""min":0"#, r#""min":1"#),
        (r#"{"SharesName":{"Target":0}},{"In":"Graveyard"}"#, r#"{"In":"Graveyard"}"#),
        (r#""filter":[{"SharesName":{"Target":0}}]"#, r#""filter":[]"#),
    ],
)]
#[case::three_zones_by_a_chosen_name(
    r#"{"Spell":{"targets":[{"what":"Player"}],"effects":[{"ChooseValue":{"kind":{"CardName":[{"Not":{"Type":"Land"}}]},"as":"name"}},{"Exile":{"what":{"Each":[{"ChosenAs":"name"},{"In":"Graveyard"},{"OwnedBy":{"Target":0}}]}}},{"Choose":{"from":{"Each":[{"ChosenAs":"name"},{"In":"Hand"},{"OwnedBy":{"Target":0}}]},"count":{"min":0,"max":{"Count":[{"In":"Hand"},{"OwnedBy":{"Target":0}}]}},"as":"picked2"}},{"Exile":{"what":{"Bound":"picked2"}}},{"Search":{"of":{"Target":0},"filter":[{"ChosenAs":"name"}],"count":{"min":0,"max":{"Count":[{"In":"Library"},{"OwnedBy":{"Target":0}}]}},"as":"found3"}},{"Exile":{"what":{"Bound":"found3"}}},{"Shuffle":{"who":{"Target":0}}}]}}"#,
    "Choose a nonland card name. Search target player's graveyard, hand, and library for all cards with that name and exile them. Then that player shuffles.",
    &[
        ("nonland card name", "card name"),
        ("target player's", "target opponent's"),
        ("all cards", "any number of cards"),
        ("with that name", "with the same name as that card"),
    ],
    &[
        (r#""filter":[{"ChosenAs":"name"}]"#, r#""filter":[{"Type":"Land"}]"#),
        (r#""of":{"Target":0}"#, r#""of":"You""#),
    ],
)]
#[case::an_opponent_at_random(
    r#"{"Triggered":{"when":{"StepBegins":{"step":"BeginCombat","whose":"You"}},"effects":[{"ChooseAtRandom":{"from":"Opponents","as":"opponent"}},{"Rule":{"rule":{"MustAttackPlayers":{"who":"This","players":{"Bound":"opponent"}}},"duration":"UntilEndOfCombat"}}]}}"#,
    "At the beginning of combat on your turn, choose an opponent at random. This creature attacks that player this combat if able.",
    &[
        (" at random", ""),
        ("an opponent at random", "a player at random"),
        ("this combat", "this turn"),
        ("attacks that player", "blocks that player"),
        (" if able", ""),
    ],
    &[
        (r#""ChooseAtRandom""#, r#""Choose""#),
        (r#""players":{"Bound":"opponent"}"#, r#""players":"Opponents""#),
        (r#""who":"This""#, r#""who":"Attached""#),
    ],
)]
#[case::unattach_all(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Unattach":{"what":{"Each":[{"AttachedTo":{"Target":0}},{"Subtype":"Equipment"}]}}}]}}"#,
    "Unattach all Equipment from target creature.",
    &[
        ("all Equipment", "all Auras"),
        ("all Equipment", "an Equipment"),
        ("target creature", "target permanent"),
    ],
    &[
        (r#""Subtype":"Equipment""#, r#""Subtype":"Aura""#),
    ],
)]
#[case::unattach_the_giver(
    r#"{"Static":{"affected":"Attached","mods":[{"GrantAbility":{"Activated":{"cost":["Tap","Unattach"],"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Tap":{"what":{"Target":0}}}]}}}]}}"#,
    "Equipped creature has \"{T}, Unattach ~: Tap target creature.\"",
    &[
        (", Unattach ~", ""),
        ("Unattach ~", "Sacrifice ~"),
        ("Tap target", "Untap target"),
    ],
    &[
        (r#""Tap","Unattach""#, r#""Tap","SacrificeSelf""#),
    ],
)]
#[case::a_number_of_counters(
    r#"{"Triggered":{"when":{"StepBegins":{"step":"End","whose":"You"}},"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"PutCounters":{"on":{"Target":0},"counter":"+1/+1","count":{"Counters":{"on":"You","counter":{"Other":"experience"}}}}}]}}"#,
    "At the beginning of your end step, put a number of +1/+1 counters on target creature equal to the number of experience counters you have.",
    &[
        ("experience counters", "energy counters"),
        ("target creature", "each creature"),
        ("you have", "an opponent has"),
        ("a number of +1/+1", "a number of -1/-1"),
    ],
    &[
        (r#""experience""#, r#""rad""#),
        (r#"{"Counters":{"on":"You""#, r#"{"Counters":{"on":"This""#),
    ],
)]
#[case::the_damage_dealt(
    r#"{"Triggered":{"when":{"Batch":{"DealsDamage":{"source":[{"Type":"Creature"},{"ControlledBy":"You"},{"Compare":{"stat":"BasePower","op":"Eq","to":0}}],"to":"EachPlayer","combat":true}}},"effects":[{"CreateToken":{"token":{"Custom":{"name":"Fractal","colors":["Green","Blue"],"types":["Creature"],"subtypes":["Fractal"],"power":0,"toughness":0}},"as":"token"}},{"PutCounters":{"on":{"Bound":"token"},"counter":"+1/+1","count":"Triggering"}}]}}"#,
    "Whenever one or more creatures you control with base power 0 deal combat damage to a player, create a 0/0 green and blue Fractal creature token. Put a number of +1/+1 counters on it equal to the damage dealt.",
    &[
        ("the damage dealt", "its power"),
        ("Put a number", "Put twice a number"),
        ("base power 0", "power 0"),
    ],
    &[
        (r#""count":"Triggering""#, r#""count":2"#),
    ],
)]
#[case::earthbend_x(
    r#"{"Triggered":{"when":{"Attacks":{"what":["This"]}},"targets":[{"what":{"Object":[{"Type":"Land"},{"ControlledBy":"You"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"AddType":"Creature"},{"SetPT":{"power":0,"toughness":0}},{"AddKeyword":"Haste"}],"duration":"Forever"}},{"PutCounters":{"on":{"Target":0},"counter":"+1/+1","count":{"Count":[{"Type":"Creature"},{"ControlledBy":"You"},{"Compare":{"stat":"Power","op":"Ge","to":4}}]}}},{"DelayedTrigger":{"when":{"AnyOf":[{"ZoneChange":{"what":[{"Is":{"Target":0}}],"from":"Battlefield","to":"Graveyard"}},{"ZoneChange":{"what":[{"Is":{"Target":0}}],"from":"Battlefield","to":"Exile"}}]},"effects":[{"Move":{"what":"Triggering","to":{"Battlefield":{"tapped":true,"under":"You"}}}}]}},{"Performed":{"action":"Earthbent"}}]}}"#,
    "Whenever ~ attacks, earthbend X, where X is the number of creatures you control with power 4 or greater.",
    &[
        ("earthbend X", "earthbend 2"),
        ("power 4 or greater", "power 4 or less"),
        ("creatures you control", "lands you control"),
        ("attacks", "blocks"),
    ],
    &[
        (r#""Haste""#, r#""Trample""#),
        (r#""under":"You""#, r#""under":"Opponents""#),
        (r#""Is":{"Target":0}"#, r#""Is":"This""#),
        (r#"{"Type":"Land"},{"ControlledBy":"You"}"#, r#"{"Type":"Land"}"#),
        (r#""tapped":true"#, r#""tapped":false"#),
    ],
)]
#[case::twice_that_much_instead(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"DealDamage":{"source":{"Target":0},"to":{"Target":0},"amount":{"When":{"condition":{"Compare":{"left":{"CountOf":{"of":{"Target":0},"filter":[{"Type":"Creature"},{"HasKeyword":"Flying"}]}},"op":"Ge","right":1}},"then":{"Times":{"by":2,"of":{"Stat":{"of":{"Target":0},"stat":"Power"}}}},"otherwise":{"Stat":{"of":{"Target":0},"stat":"Power"}}}}}}]}}"#,
    "Target creature deals damage to itself equal to its power. If that creature has flying, it deals twice that much damage to itself instead.",
    &[
        ("twice that much", "three times that much"),
        (" instead", ""),
        ("to itself instead", "to you instead"),
        ("has flying", "has reach"),
        ("equal to its power", "equal to its toughness"),
    ],
    &[
        (r#""by":2"#, r#""by":3"#),
        (r#""Flying""#, r#""Reach""#),
    ],
)]
#[case::more_damage_instead(
    r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep","whose":"You"}},"if":{"Compare":{"left":{"Count":[{"ControlledBy":"You"},{"AnyOf":[{"Color":"White"},{"Color":"Blue"}]}]},"op":"Ge","right":1}},"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":{"When":{"condition":{"Compare":{"left":{"Sum":[{"When":{"condition":{"Compare":{"left":{"Count":[{"Color":"White"},{"ControlledBy":"You"}]},"op":"Gt","right":1}},"then":1,"otherwise":{"Count":[{"Color":"White"},{"ControlledBy":"You"}]}}},{"When":{"condition":{"Compare":{"left":{"Count":[{"Color":"Blue"},{"ControlledBy":"You"}]},"op":"Gt","right":1}},"then":1,"otherwise":{"Count":[{"Color":"Blue"},{"ControlledBy":"You"}]}}}]},"op":"Eq","right":2}},"then":3,"otherwise":1}}}}]}}"#,
    "At the beginning of your upkeep, if you control a white or blue permanent, this enchantment deals 1 damage to target creature. If you control a white permanent and a blue permanent, this enchantment deals 3 damage instead.",
    &[
        ("3 damage instead", "4 damage instead"),
        (" instead", ""),
        ("a white permanent and", "a white permanent or"),
        ("deals 3 damage", "deals 3 damage to you"),
    ],
    &[
        (r#""then":3"#, r#""then":2"#),
        (r#""right":2}"#, r#""right":1}"#),
    ],
)]
#[case::if_x_is(
    r#"{"Triggered":{"when":{"GroupAttacks":{"what":[{"Type":"Creature"},{"ControlledBy":"You"}]}},"targets":[{"what":{"Object":[{"Type":"Creature"},"Attacking"]}}],"effects":[{"PutCounters":{"on":{"Target":0},"counter":"+1/+1","count":{"Tallied":{"who":"You","what":"Sacrificed"}}}},{"If":{"condition":{"Compare":{"left":{"Tallied":{"who":"You","what":"Sacrificed"}},"op":"Ge","right":3}},"then":[{"Continuous":{"affected":{"Target":0},"mods":[{"AddKeyword":"Lifelink"}],"duration":"UntilEndOfTurn"}}]}}]}}"#,
    "Whenever you attack, put X +1/+1 counters on target attacking creature, where X is the number of permanents you've sacrificed this turn. If X is three or more, that creature gains lifelink until end of turn.",
    &[
        ("X is three", "X is four"),
        ("or more, that", "or less, that"),
        ("If X", "If it"),
    ],
    &[
        (r#""right":3"#, r#""right":2"#),
        (r#"{"left":{"Tallied":{"who":"You","what":"Sacrificed"}}"#, r#"{"left":{"Tallied":{"who":"Opponents","what":"Sacrificed"}}"#),
    ],
)]
#[case::as_it_was(
    r#"{"Activated":{"cost":[{"Mana":"{B}{B}{B}"},"Tap"],"targets":[{"what":{"Object":[{"Type":"Land"}]}}],"effects":[{"Destroy":{"what":{"Target":0}}},{"If":{"condition":{"CountOf":{"subject":{"Target":0},"selector":[{"Type":"Land"},{"Not":{"Supertype":"Basic"}}],"op":"Eq","right":1}},"then":[{"Untap":{"what":"This"}}]}}]}}"#,
    "{B}{B}{B}, {T}: Destroy target land. If that land was nonbasic, untap this creature.",
    &[
        ("nonbasic", "basic"),
        ("that land was", "that land wasn't"),
        ("that land was", "this land was"),
        ("untap this", "tap this"),
    ],
    &[
        (r#"{"Not":{"Supertype":"Basic"}}"#, r#"{"Supertype":"Basic"}"#),
        (r#""op":"Eq","right":1"#, r#""op":"Eq","right":0"#),
    ],
)]
#[case::exile_it_and_then(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"from":"Battlefield","to":"Graveyard"}},"effects":[{"Pay":{"cost":[{"ExileFromGraveyard":{"filter":[{"Is":{"Arrived":{"of":"This","zone":"Graveyard"}}}],"any_player":true}}],"paid":[{"Move":{"what":{"Each":[{"Type":"Creature"},{"OwnedBy":"You"},{"In":"Graveyard"}]},"to":{"Library":{"place":"Shuffled"}}}}]}}]}}"#,
    "When this creature dies, you may exile it. If you do, shuffle all creature cards from your graveyard into your library.",
    &[
        ("you may exile it", "exile it"),
        ("all creature cards", "all cards"),
        ("your graveyard into", "each graveyard into"),
        ("If you do", "When you do"),
        ("into your library", "into your hand"),
    ],
    &[
        (r#"{"OwnedBy":"You"}"#, r#"{"OwnedBy":"Opponents"}"#),
        (r#""place":"Shuffled""#, r#""place":"Bottom""#),
    ],
)]
fn near_misses_are_refused(
    #[case] data: &str,
    #[case] clause: &str,
    #[case] words: Swaps<'_>,
    #[case] rules: Swaps<'_>,
) {
    let whole = ability(data);
    assert!(clx_says(&whole, clause), "refused: {clause}");
    for (from, to) in words {
        assert!(clause.contains(from), "{from} is not in: {clause}");
        let near = clause.replacen(from, to, 1);
        assert!(!clx_says(&whole, &near), "accepted: {near}");
    }
    for (from, to) in rules {
        assert!(data.contains(from), "{from} is not in: {data}");
        let near = data.replacen(from, to, 1);
        assert!(!clx_says(&ability(&near), clause), "accepted: {near}");
    }
}

/// Two triggers of one sentence: "blocks or becomes blocked by" is each of them in turn, with the same steps.
#[rstest]
#[case::enchantments(
    r#"{"Destroy":{"what":{"Each":[{"Subtype":"Aura"},{"AttachedTo":{"Each":[{"Is":"OTHER"}]}}]}}}"#,
    "destroy all Auras attached to that creature."
)]
#[case::both_phase_out(r#"{"PhaseOut":{"what":"OTHER"}}"#, "that creature phases out.")]
#[case::destroyed(r#"{"Destroy":{"what":"OTHER"}}"#, "destroy that creature.")]
fn two_triggers_are_one_sentence(#[case] step: &str, #[case] words: &str) {
    let trigger = |what: &str, by: &str, other: &str| {
        let effect = step.replace("OTHER", other);
        let data = format!(
            r#"{{"Triggered":{{"when":{{"BecomesBlocked":{{"what":[{what}],"by":[{by}]}}}},"effects":[{effect}]}}}}"#
        );
        serde_json::from_str::<Ability>(&data).unwrap()
    };
    let (creature, this) = (r#"{"Type":"Creature"}"#, r#""This""#);
    let blocks = trigger(creature, this, "Triggering");
    let blocked = trigger(this, creature, "Dealer");
    let clause = format!("Whenever ~ blocks or becomes blocked by a creature, {words}");
    assert!(cza_pair_says(&blocks, &blocked, &clause));
    assert!(cza_pair_says(&blocked, &blocks, &clause));
    // The same trigger twice, the wrong creature, another word of the sentence, and one event only.
    let wrong = trigger(this, creature, "Triggering");
    let artifact = trigger(this, r#"{"Type":"Artifact"}"#, "Dealer");
    assert!(!cza_pair_says(&blocks, &blocks, &clause));
    assert!(!cza_pair_says(&blocks, &wrong, &clause));
    assert!(!cza_pair_says(&blocks, &artifact, &clause));
    for (from, to) in [
        (
            "blocks or becomes blocked by",
            "blocks and becomes blocked by",
        ),
        ("blocks or becomes blocked by", "blocks"),
        ("a creature,", "one or more creatures,"),
        ("that creature", "this creature"),
    ] {
        let near = clause.replacen(from, to, 1);
        assert!(!cza_pair_says(&blocks, &blocked, &near), "{near}");
    }
}
