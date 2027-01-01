//! Goal: the events, conditions, qualities and steps the `clz` writers say are written toward the printed clause; another
//! player, object, zone, number, time or order in the clause or in the data is refused, and so is a clause with one word
//! less.
use rstest::rstest;

use super::*;

/// A part of a text and what stands there in a near miss.
type Swaps<'a> = &'a [(&'a str, &'a str)];

#[rstest]
#[case::dies_or_is_exiled(
    r#"{"Triggered":{"when":{"AnyOf":[{"ZoneChange":{"what":[{"Type":"Creature"},{"HasCounter":{"Other":"coin"}}],"from":"Battlefield","to":"Graveyard"}},{"ZoneChange":{"what":[{"Type":"Creature"},{"HasCounter":{"Other":"coin"}}],"from":"Battlefield","to":"Exile"}}]},"effects":[{"Move":{"what":"Triggering","to":{"Battlefield":{"under":"You"}}}}]}}"#,
    "Whenever a creature with a coin counter on it dies or is put into exile, return that card to the battlefield under your control.",
    &[
        ("a coin counter", "a time counter"),
        ("or is put into exile", "or is put into its owner's hand"),
        ("dies or is put", "dies and is put"),
        ("under your control", "under its owner's control"),
    ],
    &[
        (r#""to":"Exile""#, r#""to":"Hand""#),
        (r#""coin""#, r#""time""#),
        (r#""under":"You""#, r#""under":"Opponents""#),
    ],
)]
#[case::works_from_the_graveyard(
    r#"{"Triggered":{"when":{"DealsDamage":{"source":[{"AnyOf":[{"Subtype":"Goblin"},{"Subtype":"Rogue"}]},{"ControlledBy":"You"}],"to":"EachPlayer","combat":true}},"if":{"Compare":{"left":{"Count":["This",{"In":"Graveyard"}]},"op":"Ge","right":1}},"from":"Graveyard","effects":[{"May":{"effects":[{"Move":{"what":"This","to":"Hand"}}]}}]}}"#,
    "Whenever a Goblin or Rogue you control deals combat damage to a player, if ~ is in your graveyard, you may return ~ to your hand.",
    &[
        ("if ~ is in your graveyard", "if ~ is in your hand"),
        (", if ~ is in your graveyard,", ","),
        ("to a player", "to an opponent"),
        ("combat damage", "damage"),
    ],
    &[
        (r#""In":"Graveyard""#, r#""In":"Exile""#),
        (r#""combat":true"#, r#""combat":false"#),
        (r#""right":1"#, r#""right":2"#),
    ],
)]
#[case::enters_and_attacks_saddled(
    r#"{"Triggered":{"when":{"AnyOf":[{"ZoneChange":{"what":["This"],"to":"Battlefield"}},{"Attacks":{"what":["This",{"HasKeyword":"Saddled"}]}}]},"effects":[{"CreateToken":{"token":{"Custom":{"name":"Elephant","colors":["Green"],"types":["Creature"],"subtypes":["Elephant"],"power":3,"toughness":3}}}}]}}"#,
    "When ~ enters and whenever it attacks while saddled, create a 3/3 green Elephant creature token.",
    &[
        ("while saddled", "while tapped"),
        (" while saddled", ""),
        ("enters and whenever", "dies and whenever"),
    ],
    &[
        (r#",{"HasKeyword":"Saddled"}"#, ""),
        (r#""Attacks""#, r#""Blocks""#),
    ],
)]
#[case::power_over_base_power(
    r#"{"Triggered":{"when":{"StepBegins":{"step":"End","whose":"You"}},"if":{"Compare":{"left":{"Count":[{"Type":"Creature"},{"ControlledBy":"You"},{"Test":{"left":{"Stat":{"of":"Candidate","stat":"Power"}},"op":"Gt","right":{"Stat":{"of":"Candidate","stat":"BasePower"}}}}]},"op":"Ge","right":1}},"effects":[{"CreateToken":{"token":{"Custom":{"name":"Soldier","colors":["White"],"types":["Creature"],"subtypes":["Soldier"],"power":1,"toughness":1}}}}]}}"#,
    "At the beginning of your end step, if you control a creature with power greater than its base power, create a 1/1 white Soldier creature token.",
    &[
        ("greater than its base", "less than its base"),
        ("its base power", "its toughness"),
        ("you control", "an opponent controls"),
    ],
    &[
        (r#""op":"Gt""#, r#""op":"Ge""#),
        (r#""BasePower""#, r#""Toughness""#),
        (r#""whose":"You""#, r#""whose":"Opponents""#),
    ],
)]
#[case::dies_and_is_discarded(
    r#"{"Triggered":{"when":{"AnyOf":[{"ZoneChange":{"what":["This"],"from":"Battlefield","to":"Graveyard"}},{"Discarded":{"what":["This"]}}]},"effects":[{"CreateToken":{"token":{"Named":"food"}}}]}}"#,
    "When ~ dies and when you discard ~, create a Food token.",
    &[
        ("you discard", "you mill"),
        ("dies and", "enters and"),
        ("create a", "create two"),
    ],
    &[
        (r#""Discarded""#, r#""Sacrificed""#),
    ],
)]
#[case::an_enchanted_creature(
    r#"{"Triggered":{"when":{"BecomesBlocked":{"what":[{"Type":"Creature"},{"HasAttached":[{"Subtype":"Aura"}]},{"ControlledBy":"You"}]}},"effects":[{"Continuous":{"affected":"Triggering","mods":[{"ModifyPT":{"power":{"Count":[{"Type":"Creature"},{"Blocks":"Triggering"}]},"toughness":{"Count":[{"Type":"Creature"},{"Blocks":"Triggering"}]}}}],"duration":"UntilEndOfTurn"}}]}}"#,
    "Whenever a creature you control that's enchanted becomes blocked, it gets +1/+1 until end of turn for each creature blocking it.",
    &[
        ("that's enchanted", "that's equipped"),
        ("becomes blocked", "blocks"),
        ("for each creature blocking it", "for each creature blocked by it"),
    ],
    &[
        (r#""Subtype":"Aura""#, r#""Subtype":"Equipment""#),
        (r#""ControlledBy":"You""#, r#""ControlledBy":"Opponents""#),
    ],
)]
#[case::the_chosen_player(
    r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep","whose":"Chosen"}},"effects":[{"DealDamage":{"to":"Chosen","amount":{"Sum":[{"Count":[{"OwnedBy":"Chosen"},{"In":"Hand"}]},-4]}}}]}}"#,
    "At the beginning of the chosen player's upkeep, ~ deals X damage to that player, where X is the number of cards in their hand minus 4.",
    &[
        ("the chosen player's", "each player's"),
        ("minus 4", "minus 3"),
        ("minus 4", "plus 4"),
        ("in their hand", "in your hand"),
    ],
    &[
        ("-4", "-3"),
        (r#""whose":"Chosen""#, r#""whose":"You""#),
        (r#""OwnedBy":"Chosen""#, r#""OwnedBy":"You""#),
    ],
)]
#[case::the_ring_bearer(
    r#"{"Triggered":{"when":{"RingTempts":{"who":"You","bearer":[{"Type":"Creature"},{"ControlledBy":"You"}]}},"effects":[{"Pay":{"cost":[{"PayLife":2}],"paid":[{"Draw":{}}]}}]}}"#,
    "Whenever you choose a creature as your Ring-bearer, you may pay 2 life. If you do, draw a card.",
    &[
        ("you choose", "an opponent chooses"),
        ("2 life", "3 life"),
        ("your Ring-bearer", "your commander"),
    ],
    &[
        (r#""who":"You","bearer""#, r#""who":"Opponents","bearer""#),
    ],
)]
#[case::the_chosen_color(
    r#"{"Triggered":{"when":{"DealsDamage":{"source":["ChosenColor"],"to":"You"}},"targets":[{"what":"Player"}],"effects":[{"Pay":{"cost":"{1}","paid":[{"LoseLife":{"who":{"Target":0},"amount":1}},{"GainLife":{"amount":1}}]}}]}}"#,
    "Whenever a source of the chosen color deals damage to you, you may pay {1}. If you do, target player loses 1 life and you gain 1 life.",
    &[
        ("the chosen color", "the chosen type"),
        ("to you,", "to an opponent,"),
        ("a source", "a source you control"),
    ],
    &[
        (r#""ChosenColor""#, r#""ChosenSubtype""#),
        (r#""to":"You""#, r#""to":"Opponents""#),
    ],
)]
#[case::while_suspended(
    r#"{"Triggered":{"when":{"SpellCast":{"by":"Opponents"}},"if":{"Compare":{"left":{"Count":["This","Suspended",{"In":"Exile"}]},"op":"Ge","right":1}},"from":"Exile","effects":[{"RemoveCounters":{"from":"This","counter":{"Other":"time"}}}]}}"#,
    "Whenever an opponent casts a spell, if ~ is suspended, remove a time counter from it.",
    &[
        ("is suspended", "is exiled"),
        ("an opponent casts", "you cast"),
        (", if ~ is suspended,", ","),
    ],
    &[
        (r#""Suspended","#, ""),
        (r#""by":"Opponents""#, r#""by":"You""#),
    ],
)]
#[case::so_much_damage(
    r#"{"Triggered":{"when":{"DealsDamage":{"source":["This"],"to":"Opponents"}},"if":{"AtTrigger":{"Compare":{"left":"Triggering","op":"Ge","right":6}}},"targets":[{"what":{"Object":[{"Type":"Land"},{"ControlledBy":"Triggering"}]}}],"effects":[{"Destroy":{"what":{"Target":0}}}]}}"#,
    "Whenever ~ deals 6 or more damage to an opponent, destroy target land that player controls.",
    &[
        ("6 or more", "7 or more"),
        ("6 or more", "6 or less"),
        ("6 or more damage", "damage"),
        ("that player controls", "you control"),
    ],
    &[
        (r#""right":6"#, r#""right":5"#),
        (r#""op":"Ge""#, r#""op":"Gt""#),
        (r#""to":"Opponents""#, r#""to":"You""#),
    ],
)]
#[case::the_fourth_spell(
    r#"{"Triggered":{"when":{"SpellCast":{}},"if":{"AtTrigger":{"Compare":{"left":{"Tally":{"event":"SpellCast","who":"EachPlayer","filter":[]}},"op":"Eq","right":4}}},"effects":[{"Flip":{"what":"This"}}]}}"#,
    "Whenever the fourth spell of a turn is cast, flip ~.",
    &[
        ("fourth", "third"),
        ("of a turn", "of a game"),
        ("fourth spell", "fourth noncreature spell"),
    ],
    &[
        (r#""right":4"#, r#""right":3"#),
        (r#""op":"Eq""#, r#""op":"Ge""#),
        (r#""filter":[]"#, r#""filter":[{"Type":"Creature"}]"#),
    ],
)]
#[case::a_spell_or_a_land(
    r#"{"Triggered":{"when":{"AnyOf":[{"SpellCast":{"what":[{"WasCast":{"from":"Exile"}}],"by":"You"}},{"ZoneChange":{"what":[{"Type":"Land"},{"ControlledBy":"You"}],"from":"Exile","to":"Battlefield"}}]},"effects":[{"CreateToken":{"token":{"Custom":{"name":"Wolf","colors":["Green"],"types":["Creature"],"subtypes":["Wolf"],"power":2,"toughness":2}}}}]}}"#,
    "Whenever you cast a spell from exile or a land you control enters from exile, create a 2/2 green Wolf creature token.",
    &[
        ("a spell from exile", "a spell from your graveyard"),
        ("enters from exile", "enters"),
        ("a land you control", "a land an opponent controls"),
    ],
    &[
        (r#""WasCast":{"from":"Exile"}"#, r#""WasCast":{"from":"Graveyard"}"#),
        (r#""from":"Exile","to""#, r#""from":"Graveyard","to""#),
    ],
)]
#[case::this_or_another_so_big(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":[{"AnyOf":["This",{"Not":{"AnyOf":[{"Not":{"Type":"Creature"}},{"Not":"Other"},{"Not":{"Test":{"left":{"Stat":{"of":"Candidate","stat":"Power"}},"op":"Lt","right":{"Stat":{"of":"Candidate","stat":"Toughness"}}}}},{"Not":{"ControlledBy":"You"}}]}}]}],"to":"Battlefield"}},"effects":[{"LookAtTop":{"as":"top"}},{"If":{"condition":{"CountOf":{"subject":{"Bound":"top"},"selector":[{"Type":"Land"}],"op":"Ge","right":1}},"then":[{"May":{"effects":[{"Move":{"what":{"Bound":"top"},"to":{"Battlefield":{"tapped":true}}}}]}}],"otherwise":[{"Move":{"what":{"Bound":"top"},"to":"Hand"}}]}}]}}"#,
    "Whenever ~ or another creature you control with toughness greater than its power enters, look at the top card of your library. If it's a land card, you may put it onto the battlefield tapped. Otherwise, put it into your hand.",
    &[
        ("toughness greater than its power", "power greater than its toughness"),
        ("~ or another creature", "another creature"),
        ("another creature you control", "another creature"),
        ("onto the battlefield tapped", "onto the battlefield"),
    ],
    &[
        (r#""op":"Lt""#, r#""op":"Gt""#),
        (r#""tapped":true"#, r#""tapped":false"#),
    ],
)]
#[case::blocks_the_damaged(
    r#"{"Triggered":{"when":{"AnyOf":[{"BecomesBlocked":{"what":[{"Type":"Creature"},"DamagedThisTurn"],"by":["This"]}},{"BecomesBlocked":{"what":["This"],"by":[{"Type":"Creature"},"DamagedThisTurn"]}}]},"effects":[{"Continuous":{"affected":"This","mods":[{"ModifyPT":{"power":2,"toughness":0}},{"AddKeyword":"Trample"}],"duration":"UntilEndOfTurn"}}]}}"#,
    "Whenever ~ blocks or becomes blocked by a creature that has been dealt damage this turn, ~ gets +2/+0 and gains trample until end of turn.",
    &[
        ("that has been dealt damage this turn", "that dealt damage this turn"),
        ("blocks or becomes blocked by", "becomes blocked by"),
        ("+2/+0", "+0/+2"),
    ],
    &[
        (r#""DamagedThisTurn""#, r#""AttackedThisTurn""#),
        (r#""Trample""#, r#""Menace""#),
    ],
)]
#[case::more_than_each_other(
    r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep"}},"if":{"Compare":{"left":{"Count":[{"Type":"Land"},{"ControlledBy":"Triggering"}]},"op":"Gt","right":{"Largest":{"who":{"PlayersWhere":{"who":"EachPlayer","test":{"Not":{"Among":"Triggering"}}}},"of":[{"Type":"Land"}]}}}},"effects":[{"CreateToken":{"who":"Triggering","token":{"Custom":{"name":"Saproling","colors":["Green"],"types":["Creature"],"subtypes":["Saproling"],"power":1,"toughness":1}}}}]}}"#,
    "At the beginning of each player's upkeep, if that player controls more lands than each other player, the player creates a 1/1 green Saproling creature token.",
    &[
        ("more lands than", "as many lands as"),
        ("each other player", "each opponent of yours"),
        ("that player controls more", "you control more"),
        ("more lands", "more creatures"),
    ],
    &[
        (r#""op":"Gt""#, r#""op":"Ge""#),
    ],
)]
#[case::plays_a_card(
    r#"{"Triggered":{"when":{"AnyOf":[{"SpellCast":{"what":[{"WasCast":{"from":"Exile"}},{"Not":"Token"}],"by":"You"}},{"Did":{"action":"PlayedLand","what":[{"Type":"Land"},{"ControlledBy":"You"},{"ArrivedFrom":"Exile"}]}}]},"effects":[{"Continuous":{"affected":"This","mods":[{"AddKeyword":"Indestructible"}],"duration":"UntilEndOfTurn"}}]}}"#,
    "Whenever you play a card from exile, ~ gains indestructible until end of turn.",
    &[
        ("play a card", "cast a spell"),
        ("from exile", "from your graveyard"),
        ("you play", "an opponent plays"),
    ],
    &[
        (r#""WasCast":{"from":"Exile"}"#, r#""WasCast":{"from":"Graveyard"}"#),
        (r#""ArrivedFrom":"Exile""#, r#""ArrivedFrom":"Hand""#),
    ],
)]
#[case::attacks_with_another(
    r#"{"Triggered":{"when":{"GroupAttacks":{"what":["This"]}},"if":{"AtTrigger":{"Compare":{"left":{"Count":[{"Type":"Creature"},"Attacking","Other",{"ControlledBy":"You"},{"Supertype":"Legendary"}]},"op":"Ge","right":1}}},"effects":[{"Draw":{}}]}}"#,
    "Whenever you attack with ~ and another legendary creature, draw a card.",
    &[
        ("another legendary creature", "another creature"),
        ("and another", "or another"),
        ("you attack", "an opponent attacks"),
    ],
    &[
        (r#""Other","#, ""),
        (r#""Supertype":"Legendary""#, r#""Supertype":"Basic""#),
        (r#""right":1"#, r#""right":2"#),
    ],
)]
#[case::makes_or_gives_up(
    r#"{"Triggered":{"when":{"AnyOf":[{"Did":{"action":"TokenCreated","who":"You","what":["Token",{"ControlledBy":"You"}]}},{"Sacrificed":{"what":["Token",{"ControlledBy":"You"}]}}]},"effects":[{"LoseLife":{"who":"Opponents","amount":1}}]}}"#,
    "Whenever you create or sacrifice a token, each opponent loses 1 life.",
    &[
        ("create or sacrifice", "create"),
        ("a token", "a creature"),
        ("you create", "an opponent creates"),
    ],
    &[
        (r#""action":"TokenCreated","who":"You""#, r#""action":"TokenCreated","who":"Opponents""#),
    ],
)]
#[case::dies_in_combat(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"from":"Battlefield","to":"Graveyard"}},"if":{"AtTrigger":"InCombat"},"effects":[{"CreateToken":{"token":{"Custom":{"name":"Dog","colors":["Green"],"types":["Creature"],"subtypes":["Dog"],"power":1,"toughness":1}},"count":4}}]}}"#,
    "When ~ dies during combat, create four 1/1 green Dog creature tokens.",
    &[
        ("during combat", "during your turn"),
        (" during combat", ""),
        ("dies", "attacks"),
    ],
    &[
        (r#"{"AtTrigger":"InCombat"}"#, r#""InCombat""#),
        (r#""InCombat""#, r#""YourTurn""#),
    ],
)]
#[case::a_card_from_anywhere(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":[{"Not":"Token"},{"OwnedBy":"Opponents"}],"to":"Graveyard"}},"if":{"Compare":{"left":{"Count":["This","Suspended",{"In":"Exile"}]},"op":"Ge","right":1}},"from":"Exile","effects":[{"May":{"effects":[{"RemoveCounters":{"from":"This","counter":{"Other":"time"}}}]}}]}}"#,
    "Whenever a card is put into an opponent's graveyard from anywhere, if ~ is suspended, you may remove a time counter from ~.",
    &[
        ("from anywhere", "from the battlefield"),
        ("a card is", "a creature is"),
        ("an opponent's graveyard", "your graveyard"),
    ],
    &[
        (r#""to":"Graveyard""#, r#""to":"Exile""#),
        (r#""OwnedBy":"Opponents""#, r#""OwnedBy":"You""#),
    ],
)]
#[case::transforms_into(
    r#"{"Triggered":{"when":{"Did":{"action":"Transformed","what":[{"Subtype":"Phyrexian"},{"ControlledBy":"You"},{"In":"Battlefield"}]}},"effects":[{"PutCounters":{"on":"Triggering","counter":"+1/+1"}}]}}"#,
    "Whenever a permanent you control transforms into a Phyrexian, put a +1/+1 counter on it.",
    &[
        ("into a Phyrexian", "into a Zombie"),
        ("transforms into", "enters as"),
        ("you control", "an opponent controls"),
    ],
    &[
        (r#""Transformed""#, r#""TurnedFaceUp""#),
        (r#""ControlledBy":"You""#, r#""ControlledBy":"Opponents""#),
    ],
)]
#[case::exiled_from_the_graveyard(
    r#"{"Triggered":{"when":{"Batch":{"ZoneChange":{"what":[{"OwnedBy":"You"}],"from":"Graveyard","to":"Exile"}}},"effects":[{"PutCounters":{"on":"This","counter":"+1/+1","count":"Triggering"}}]}}"#,
    "Whenever one or more cards are put into exile from your graveyard, put that many +1/+1 counters on ~.",
    &[
        ("from your graveyard", "from your hand"),
        ("from your graveyard", "from a graveyard"),
        ("one or more cards are", "a card is"),
    ],
    &[
        (r#""from":"Graveyard""#, r#""from":"Hand""#),
        (r#""OwnedBy":"You""#, r#""OwnedBy":"Opponents""#),
    ],
)]
#[case::a_player_with_no_cards(
    r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep","whose":"You"}},"if":{"Compare":{"left":{"LowestHand":"Opponents"},"op":"Eq","right":0}},"from":"Graveyard","effects":[{"May":{"effects":[{"Move":{"what":"This","to":"Hand"}}]}}]}}"#,
    "At the beginning of your upkeep, if an opponent has no cards in hand, you may return ~ from your graveyard to your hand.",
    &[
        ("an opponent has", "you have"),
        ("no cards in hand", "one card in hand"),
        ("an opponent has", "each opponent has"),
    ],
    &[
        (r#""right":0"#, r#""right":1"#),
        (r#""LowestHand":"Opponents""#, r#""LowestHand":"EachPlayer""#),
    ],
)]
#[case::an_equipped_one(
    r#"{"Triggered":{"when":{"AnyOf":[{"Attacks":{"what":[{"Type":"Creature"},{"HasAttached":[{"Subtype":"Equipment"}]},{"ControlledBy":"You"},"Other"]}},{"ZoneChange":{"what":[{"Type":"Creature"},{"HasAttached":[{"Subtype":"Equipment"}]},{"ControlledBy":"You"},"Other"],"from":"Battlefield","to":"Graveyard"}}]},"effects":[{"May":{"effects":[{"Attach":{"what":{"Each":[{"Subtype":"Equipment"},{"AttachedTo":"Triggering"}]},"to":"This"}}]}}]}}"#,
    "Whenever an equipped creature you control other than ~ attacks or dies, you may attach all Equipment attached to that creature to ~.",
    &[
        ("an equipped", "an enchanted"),
        (" other than ~", ""),
        ("attacks or dies", "attacks"),
        ("to ~.", "to it."),
    ],
    &[
        (r#","Other"]}},{"ZoneChange""#, r#"]}},{"ZoneChange""#),
        (r#""AttachedTo":"Triggering""#, r#""AttachedTo":"This""#),
    ],
)]
#[case::the_last_counter(
    r#"{"Triggered":{"when":{"CountersRemoved":{"what":["This"],"counter":{"Other":"time"}}},"if":{"AtTrigger":{"Compare":{"left":{"Counters":{"on":"This","counter":{"Other":"time"}}},"op":"Eq","right":0}}},"from":"Exile","effects":[{"CreateToken":{"token":{"Custom":{"name":"Knight","colors":["Black"],"types":["Creature"],"subtypes":["Knight"],"power":2,"toughness":2,"abilities":[{"Keyword":{"Macro":{"name":"flanking","amount":0}}},{"Keyword":{"Protection":[{"Color":"White"}]}},{"Keyword":"Haste"}]}}}}]}}"#,
    "When the last time counter is removed from ~ while it's exiled, create a 2/2 black Knight creature token with flanking, protection from white, and haste.",
    &[
        ("the last time counter", "a time counter"),
        ("while it's exiled", "while it's in your graveyard"),
        ("the last time", "the last charge"),
    ],
    &[
        (r#""right":0"#, r#""right":1"#),
        (r#""from":"Exile""#, r#""from":"Graveyard""#),
    ],
)]
#[case::enters_or_is_targeted(
    r#"{"Triggered":{"when":{"AnyOf":[{"ZoneChange":{"what":["This"],"to":"Battlefield"}},{"BecomesTarget":{"what":["This"],"by":[{"AnyOf":["Spell",{"Ability":"Activated"},{"Ability":"Triggered"}]},{"ControlledBy":"Opponents"}]}}]},"effects":[{"GainLife":{"amount":3}}]}}"#,
    "When ~ enters or becomes the target of a spell or ability an opponent controls, you gain 3 life.",
    &[
        ("enters or becomes", "becomes"),
        ("an opponent controls", "you control"),
        ("a spell or ability", "a spell"),
    ],
    &[
        (r#""ControlledBy":"Opponents""#, r#""ControlledBy":"You""#),
    ],
)]
#[case::any_damage_so_much(
    r#"{"Triggered":{"when":{"Batch":{"DealsDamage":{"source":["This"]}}},"if":{"AtTrigger":{"Compare":{"left":"Triggering","op":"Ge","right":4}}},"effects":[{"ExileTop":{"as":"exiled"}},{"Rule":{"rule":{"MayCast":{"from":"Exile","only":{"Bound":"exiled"},"play":true}},"duration":"UntilEndOfYourNextTurn"}}]}}"#,
    "Whenever ~ deals 4 or more damage, exile the top card of your library. Until the end of your next turn, you may play that card.",
    &[
        ("4 or more damage", "4 or more damage to a player"),
        ("4 or more", "5 or more"),
    ],
    &[
        (r#""right":4"#, r#""right":3"#),
        (r#""source":["This"]"#, r#""source":[{"ControlledBy":"You"}]"#),
    ],
)]
#[case::another_source(
    r#"{"Triggered":{"when":{"DealsDamage":{"source":["Other",{"ControlledBy":"You"}],"to":"Opponents"}},"effects":[{"PutCounters":{"on":"This","counter":"charge"}}]}}"#,
    "Whenever a source you control other than ~ deals damage to an opponent, put a charge counter on ~.",
    &[
        (" other than ~", ""),
        ("a source you control", "a creature you control"),
        ("to an opponent", "to a player"),
    ],
    &[
        (r#""Other","#, ""),
        (r#""to":"Opponents""#, r#""to":"EachPlayer""#),
    ],
)]
#[case::attacks_with_so_much_power(
    r#"{"Triggered":{"when":{"GroupAttacks":{"what":[{"ControlledBy":"You"}]}},"if":{"AtTrigger":{"Compare":{"left":{"Total":{"of":[{"Type":"Creature"},"Attacking",{"ControlledBy":"You"}],"stat":"Power"}},"op":"Ge","right":6}}},"effects":[{"May":{"effects":[{"Choose":{"from":{"Each":["FaceDown",{"Type":"Creature"},{"ControlledBy":"You"}]},"as":"facedown"}},{"TurnFaceUp":{"what":{"Bound":"facedown"}}}]}}]}}"#,
    "Whenever you attack with creatures with total power 6 or greater, you may turn a face-down creature you control face up.",
    &[
        ("total power 6", "total toughness 6"),
        ("6 or greater", "7 or greater"),
        ("6 or greater", "6 or less"),
        ("face-down creature", "creature"),
    ],
    &[
        (r#""right":6"#, r#""right":5"#),
        (r#""FaceDown","#, ""),
        (r#""stat":"Power""#, r#""stat":"Toughness""#),
    ],
)]
#[case::damaged_by_the_equipped(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":[{"Type":"Creature"},{"DamagedBy":"Attached"}],"from":"Battlefield","to":"Graveyard"}},"effects":[{"Move":{"what":"Triggering","to":{"Battlefield":{"under":"You"}},"as":"moved"}},{"Attach":{"what":"This","to":{"Bound":"moved"}}}]}}"#,
    "Whenever a creature dealt damage by equipped creature this turn dies, return that card to the battlefield under your control. Attach ~ to that creature.",
    &[
        ("equipped creature", "enchanted player"),
        ("dealt damage by", "blocked by"),
        ("under your control", "under its owner's control"),
        ("to that creature", "to target creature"),
    ],
    &[
        (r#""DamagedBy":"Attached""#, r#""DamagedBy":"This""#),
    ],
)]
#[case::a_creature_so_big(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":[{"Type":"Creature"},{"Compare":{"stat":"Power","op":"Eq","to":1}},{"Compare":{"stat":"Toughness","op":"Eq","to":1}},{"ControlledBy":"You"}],"to":"Battlefield"}},"from":"Graveyard","effects":[{"May":{"effects":[{"Move":{"what":"This","to":{"Battlefield":{}},"as":"returned"}},{"Attach":{"what":{"Bound":"returned"},"to":"Triggering"}}]}}]}}"#,
    "Whenever a 1/1 creature you control enters, you may return ~ from your graveyard to the battlefield, then attach it to that creature.",
    &[
        ("1/1 creature", "1/2 creature"),
        ("a 1/1 creature", "a creature"),
        ("to that creature", "to ~"),
    ],
    &[
        (r#""op":"Eq","to":1}},{"Compare""#, r#""op":"Le","to":1}},{"Compare""#),
        (r#""stat":"Toughness","op":"Eq","to":1"#, r#""stat":"Toughness","op":"Eq","to":2"#),
    ],
)]
#[case::plays_what_it_exiled(
    r#"{"Triggered":{"when":{"AnyOf":[{"SpellCast":{"what":[{"ExiledWith":"This"}],"by":"You"}},{"Did":{"action":"PlayedLand","who":"You","what":[{"ExiledWith":"This"}]}}]},"effects":[{"Transform":{"what":"This"}}]}}"#,
    "When you play a card exiled with ~, transform ~.",
    &[
        ("exiled with ~", "from exile"),
        ("you play", "an opponent plays"),
        ("play a card", "cast a card"),
    ],
    &[
        (r#""ExiledWith":"This""#, r#""ExiledWith":"Attached""#),
    ],
)]
#[case::either_of_them(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]},"bounds":{"min":0,"max":2}}],"effects":[{"Tap":{"what":{"Target":0}}},{"Choose":{"from":{"Each":[{"Is":{"Target":0}}]},"as":"card"}},{"PutCounters":{"on":{"Bound":"card"},"counter":{"Other":"stun"}}}]}}"#,
    "Tap up to two target creatures. Put a stun counter on either of them.",
    &[
        ("either of them", "each of them"),
        ("stun", "shield"),
        ("either of them", "it"),
        ("Tap", "Untap"),
    ],
    &[
        (r#""max":2"#, r#""max":3"#),
        (r#""min":0,"max":2"#, r#""min":2,"max":2"#),
    ],
)]
#[case::back_on_top_or_not(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"effects":[{"LookAtTop":{"count":3,"as":"top"}},{"Choose":{"from":{"Each":[{"In":"Library"},{"Is":{"Bound":"top"}}]},"count":{"min":0,"max":1},"as":"kept","rest_as":"rest"}},{"Move":{"what":{"Bound":"kept"},"to":{"Library":{"place":"Top"}}}},{"Move":{"what":{"Bound":"rest"},"to":"Graveyard"}}]}}"#,
    "When ~ enters, look at the top three cards of your library. You may put one of those cards back on top of your library. Put the rest into your graveyard.",
    &[
        ("You may put", "Put"),
        ("one of those", "two of those"),
        ("back on top", "on the bottom"),
        ("into your graveyard", "into your hand"),
        ("top three", "top four"),
    ],
    &[
        (r#""place":"Top""#, r#""place":"Bottom""#),
        (r#""min":0,"#, r#""min":1,"#),
    ],
)]
#[case::returned_from_among_the_dead(
    r#"{"Spell":{"effects":[{"Destroy":{"what":{"Each":[{"Type":"Creature"}]},"as":"d"}},{"Choose":{"from":{"Each":[{"Type":"Creature"},{"Not":"Token"},{"Is":{"Bound":"d"}},{"In":"Graveyard"}]},"as":"p"}},{"Move":{"what":{"Bound":"p"},"to":{"Battlefield":{"under":"You"}}}}]}}"#,
    "Destroy all creatures, then return a creature card put into a graveyard this way to the battlefield under your control.",
    &[
        ("a graveyard this way", "your graveyard this way"),
        (" put into a graveyard this way", " from a graveyard"),
        ("a creature card", "a card"),
        ("under your control", "under its owner's control"),
        ("a creature card", "up to one creature card"),
    ],
    &[
        (r#"{"In":"Graveyard"}"#, r#"{"In":"Exile"}"#),
        (r#""under":"You""#, r#""under":"Opponents""#),
    ],
)]
#[case::the_greatest_of_theirs(
    r#"{"Spell":{"targets":[{"what":"Opponent"}],"effects":[{"Choose":{"from":{"Each":[{"Type":"Creature"},{"ControlledBy":{"Target":0}},{"GreatestAmong":{"stat":"Power","group":[{"Type":"Creature"},{"ControlledBy":{"Target":0}}]}}]},"as":"b"}},{"Exile":{"what":{"Bound":"b"}}}]}}"#,
    "Exile a creature with the greatest power among creatures target opponent controls.",
    &[
        ("greatest power", "greatest toughness"),
        ("greatest", "least"),
        ("target opponent controls", "you control"),
        ("target opponent", "target player"),
        ("Exile", "Destroy"),
        (" among creatures target opponent controls", ""),
        ("among creatures", "among permanents"),
    ],
    &[
        (r#""group":[{"Type":"Creature"},{"ControlledBy":{"Target":0}}]"#, r#""group":[{"Type":"Creature"}]"#),
        ("GreatestAmong", "LeastAmong"),
    ],
)]
#[case::a_name_from_three_zones(
    r#"{"Spell":{"targets":[{"what":"Opponent"}],"effects":[{"ChooseValue":{"kind":{"CardName":[]},"as":"name"}},{"Choose":{"from":{"Each":[{"AnyOf":[{"In":"Graveyard"},{"In":"Hand"},{"In":"Library"}]},{"OwnedBy":{"Target":0}},{"ChosenAs":"name"}]},"count":{"min":0,"max":4},"as":"f"}},{"Exile":{"what":{"Bound":"f"}}},{"Shuffle":{"who":{"Target":0}}}]}}"#,
    "Choose a card name. Search target opponent's graveyard, hand, and library for up to four cards with that name and exile them. Then that player shuffles.",
    &[
        ("up to four", "up to three"),
        ("up to four", "four"),
        ("graveyard, hand, and library", "hand and library"),
        ("with that name", "with different names"),
        ("exile them", "put them into their graveyard"),
        ("target opponent", "target player"),
        (" Then that player shuffles.", ""),
        ("that player shuffles", "you shuffle"),
    ],
    &[
        (r#""max":4"#, r#""max":5"#),
        (r#"{"In":"Hand"},"#, r#"{"In":"Exile"},"#),
        (r#""min":0"#, r#""min":1"#),
    ],
)]
#[case::fateseal(
    r#"{"Spell":{"effects":[{"Choose":{"from":"Opponents","as":"o"}},{"LookAtTop":{"who":{"Bound":"o"},"count":2,"as":"t"}},{"Choose":{"from":{"Bound":"t"},"count":{"min":0,"max":null},"as":"k","rest_as":"r"}},{"Move":{"what":{"Bound":"k"},"to":{"Library":{"place":"Bottom"}}}},{"Move":{"what":{"Bound":"r"},"to":{"Library":{"place":"Top","order":"Chosen"}}}},{"Draw":{}}]}}"#,
    "Fateseal 2. Draw a card.",
    &[
        ("Fateseal 2", "Fateseal 1"),
        ("Fateseal", "Scry"),
        (" Draw a card.", ""),
    ],
    &[
        (r#""from":"Opponents""#, r#""from":"EachPlayer""#),
        (r#""min":0"#, r#""min":1"#),
        (r#""place":"Bottom""#, r#""place":"Top""#),
    ],
)]
#[case::investigates(
    r#"{"Triggered":{"when":{"Batch":{"Discarded":{}}},"effects":[{"CreateToken":{"token":{"Named":"clue"}}},{"Performed":{"action":"Investigated"}}]}}"#,
    "Whenever one or more players discard one or more cards, investigate.",
    &[
        ("investigate", "investigate twice"),
        ("investigate", "that player investigates"),
        ("discard", "draw"),
        ("one or more players discard", "you discard"),
    ],
    &[
        (r#""clue""#, r#""food""#),
        (r#""Investigated""#, r#""Scried""#),
    ],
)]
#[case::only_once_each_turn(
    r#"{"Triggered":{"when":{"Batch":{"Discarded":{}}},"limit":"OncePerTurn","effects":[{"Draw":{}}]}}"#,
    "Whenever one or more players discard one or more cards, draw a card. This ability triggers only once each turn.",
    &[
        (" This ability triggers only once each turn.", ""),
        ("once each turn", "twice each turn"),
        ("This ability triggers", "Do this"),
        ("draw a card", "you may draw a card"),
    ],
    &[
        (r#""limit":"OncePerTurn","#, ""),
        (r#""OncePerTurn""#, r#""OncePerTurnDone""#),
    ],
)]
#[case::done_only_once_each_turn(
    r#"{"Triggered":{"when":{"SpellCast":{"what":[{"Not":{"Type":"Creature"}}],"by":"You"}},"limit":"OncePerTurnDone","effects":[{"May":{"effects":[{"Draw":{}}]}}]}}"#,
    "Whenever you cast a noncreature spell, you may draw a card. Do this only once each turn.",
    &[
        (" Do this only once each turn.", ""),
        ("Do this", "This ability triggers"),
        ("you may draw", "draw"),
        ("once each turn", "once each game"),
    ],
    &[
        (r#""limit":"OncePerTurnDone","#, ""),
        (r#""OncePerTurnDone""#, r#""OncePerTurn""#),
    ],
)]
#[case::the_creature_you_control(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"You"}]}},{"what":{"Object":[{"Type":"Creature"},{"Not":{"ControlledBy":"You"}}]}}],"effects":[{"PutCounters":{"on":{"Target":0},"counter":"+1/+1"}},{"Fight":{"what":{"Target":0},"with":{"Target":1}}},{"Continuous":{"affected":{"Target":0},"mods":[{"AddKeyword":"Indestructible"}],"duration":"UntilEndOfTurn"}}]}}"#,
    "Put a +1/+1 counter on target creature you control, then it fights target creature you don't control. The creature you control gains indestructible until end of turn.",
    &[
        ("The creature you control", "The creature you don't control"),
        ("The creature you control", "A creature you control"),
        ("The creature you control gains", "Creatures you control gain"),
        ("The creature you control", "The creature an opponent controls"),
    ],
    &[
        (r#""affected":{"Target":0}"#, r#""affected":{"Target":1}"#),
    ],
)]
#[case::an_ability_word_between(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Tap":{"what":{"Target":0}}},{"If":{"condition":{"Compare":{"left":{"Count":[{"Type":"Creature"},{"ControlledBy":"You"},{"Compare":{"stat":"Power","op":"Ge","to":4}}]},"op":"Ge","right":1}},"then":[{"Draw":{}}]}}]}}"#,
    "Tap target creature.\nFerocious — If you control a creature with power 4 or greater, draw a card.",
    &[
        ("Ferocious — If", "Ferocious —"),
        ("Ferocious — If you control a creature with power 4 or greater, draw", "Ferocious — Draw"),
        ("power 4", "power 5"),
        ("Ferocious", "Kicker"),
        ("you control", "an opponent controls"),
    ],
    &[
        (r#""to":4"#, r#""to":3"#),
    ],
)]
#[case::neither_of_two_kinds(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Artifact"},{"ControlledBy":"You"}]}}],"effects":[{"Untap":{"what":{"Target":0}}},{"If":{"condition":{"Matches":{"subject":{"Target":0},"selector":[{"Not":{"Type":"Creature"}},{"Not":{"Subtype":"Vehicle"}}]}},"then":[{"Draw":{}}]}}]}}"#,
    "Untap target artifact you control. If it isn't a creature or Vehicle, draw a card.",
    &[
        ("isn't", "is"),
        ("If it isn't a creature or Vehicle", "If it's a creature or Vehicle"),
        (" or Vehicle", ""),
        ("a creature or Vehicle", "a land or Vehicle"),
        ("or Vehicle", "and Vehicle"),
    ],
    &[
        (r#"{"Not":{"Type":"Creature"}}"#, r#"{"Type":"Creature"}"#),
        (r#",{"Not":{"Subtype":"Vehicle"}}"#, ""),
    ],
)]
#[case::neither_kind_by_its_adjectives(
    r#"{"Activated":{"cost":["Tap"],"effects":[{"LookAtTop":{"as":"top"}},{"Reveal":{"what":{"Bound":"top"}}},{"If":{"condition":{"CountOf":{"subject":{"Bound":"top"},"selector":[{"Not":{"Type":"Land"}},{"Not":{"Type":"Creature"}}],"op":"Ge","right":1}},"then":[{"GainLife":{"amount":2}}]}}]}}"#,
    "{T}: Reveal the top card of your library. If it's a noncreature, nonland card, you gain 2 life.",
    &[
        ("noncreature, nonland", "noncreature"),
        ("noncreature, nonland", "creature, nonland"),
        ("it's a", "it isn't a"),
    ],
    &[
        (r#"{"Not":{"Type":"Land"}},"#, ""),
        (r#"{"Not":{"Type":"Creature"}}"#, r#"{"Type":"Creature"}"#),
    ],
)]
#[case::for_each_returned(
    r#"{"Spell":{"effects":[{"Choose":{"from":{"Each":[{"Subtype":"Plains"},{"ControlledBy":"You"}]},"count":{"min":0,"max":{"Count":[{"Subtype":"Plains"},{"ControlledBy":"You"}]}},"as":"p"}},{"Move":{"what":{"Bound":"p"},"to":"Hand","as":"m"}},{"Continuous":{"affected":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]},"mods":[{"ModifyPT":{"power":{"Bound":"m~moved"},"toughness":{"Bound":"m~moved"}}}],"duration":"UntilEndOfTurn"}}]}}"#,
    "Return any number of Plains you control to their owner's hand. Creatures you control get +1/+1 until end of turn for each Plains returned this way.",
    &[
        ("Plains returned", "land returned"),
        ("returned this way", "destroyed this way"),
        ("for each Plains returned this way", "for each Plains you control"),
        ("+1/+1", "+1/+0"),
        ("any number of", "all"),
        ("Creatures you control", "Creatures"),
    ],
    &[
        (r#""to":"Hand""#, r#""to":"Graveyard""#),
        (r#""min":0"#, r#""min":1"#),
    ],
)]
#[case::for_each_of_one_kind_only(
    r#"{"Spell":{"effects":[{"Exile":{"what":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]},"as":"e"}},{"Draw":{"count":{"Bound":"e~moved"}}}]}}"#,
    "Exile all creatures you control. Draw a card for each creature exiled this way.",
    &[
        ("for each creature exiled", "for each artifact exiled"),
        ("exiled this way", "destroyed this way"),
        ("creature exiled this way", "creature you control"),
    ],
    &[
        (r#"{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]}"#, r#"{"Each":[{"AnyOf":[{"Type":"Creature"},{"Type":"Artifact"}]},{"ControlledBy":"You"}]}"#),
    ],
)]
#[case::that_attacking_player(
    r#"{"Triggered":{"when":{"GroupAttacks":{"what":[{"Type":"Creature"},{"AttackingPlayer":"Opponents"}]}},"effects":[{"CreateToken":{"who":{"ControllerOf":"Triggering"},"token":{"Named":"treasure"}}}]}}"#,
    "Whenever a player attacks one or more of your opponents, that attacking player creates a Treasure token.",
    &[
        ("that attacking player creates", "you create"),
        ("that attacking player", "defending player"),
        ("one or more of your opponents", "you"),
        ("Treasure", "Food"),
    ],
    &[
        (r#""AttackingPlayer":"Opponents""#, r#""AttackingPlayer":"You""#),
        (r#"{"ControllerOf":"Triggering"}"#, r#""You""#),
    ],
)]
#[case::one_and_all_of_its_name(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Exile":{"what":{"Each":[{"AnyOf":[{"Is":{"Target":0}},{"SharesName":{"Target":0}}]},{"Type":"Creature"}]}}}]}}"#,
    "Exile target creature and all other creatures with the same name as that creature.",
    &[
        ("all other creatures", "all other permanents"),
        ("all other", "all"),
        ("same name", "same mana value"),
        ("target creature and", "target permanent and"),
        ("creatures with", "creatures you control with"),
        ("Exile", "Destroy"),
    ],
    &[
        (r#"{"SharesName":{"Target":0}}"#, r#"{"SharesColor":{"Target":0}}"#),
        (r#""Object":[{"Type":"Creature"}]"#, r#""Object":[{"Not":{"Type":"Land"}}]"#),
    ],
)]
#[case::one_and_what_is_attached_to_it(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"},"Attacking"]}}],"effects":[{"Exile":{"what":{"Each":[{"AnyOf":[{"Is":{"Target":0}},{"Not":{"AnyOf":[{"Not":{"Subtype":"Equipment"}},{"Not":{"AttachedTo":{"Target":0}}}]}}]}]}}}]}}"#,
    "Exile target attacking creature and all Equipment attached to it.",
    &[
        ("Equipment", "Auras"),
        (" attached to it", ""),
        ("attacking", "blocking"),
        ("all Equipment attached to it", "all other Equipment"),
        ("attached to it", "you control"),
    ],
    &[
        (r#""Subtype":"Equipment""#, r#""Subtype":"Aura""#),
    ],
)]
#[case::one_and_each_of_its_colors(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Continuous":{"affected":{"Each":[{"AnyOf":[{"Is":{"Target":0}},{"SharesColor":{"Target":0}}]},{"Type":"Creature"}]},"mods":[{"ModifyPT":{"power":2,"toughness":0}}],"duration":"UntilEndOfTurn"}}]}}"#,
    "Target creature and each other creature that shares a color with it get +2/+0 until end of turn.",
    &[
        ("a color", "a creature type"),
        ("each other creature", "each creature"),
        ("each other", "all other"),
        (" that shares a color with it", ""),
        ("+2/+0", "+2/+2"),
    ],
    &[
        ("SharesColor", "SharesName"),
    ],
)]
#[case::two_of_different_players(
    r#"{"Spell":{"targets":[{"what":{"Together":{"what":{"Object":[{"Type":"Creature"}]},"rule":"DifferentControllers"}},"bounds":{"min":2,"max":2}}],"effects":[{"Move":{"what":{"Target":0},"to":"Hand"}}]}}"#,
    "Choose two target creatures controlled by different players. Return those creatures to their owners' hands.",
    &[
        ("different players", "the same player"),
        (" controlled by different players", ""),
        ("two target", "up to two target"),
        ("different players", "your opponents"),
        ("hands", "libraries"),
    ],
    &[
        (r#""DifferentControllers""#, r#""SameController""#),
        (r#""DifferentControllers""#, r#""DifferentNames""#),
    ],
)]
#[case::with_different_names(
    r#"{"Spell":{"targets":[{"what":{"Together":{"what":{"Object":[{"Type":"Creature"},{"In":"Graveyard"},{"OwnedBy":"You"}]},"rule":"DifferentNames"}},"bounds":{"min":0,"max":6}}],"effects":[{"Move":{"what":{"Target":0},"to":"Hand"}}]}}"#,
    "Return up to six target creature cards with different names from your graveyard to your hand.",
    &[
        ("different names", "different mana values"),
        (" with different names", ""),
        ("different names", "the same name"),
        ("your graveyard", "an opponent's graveyard"),
        ("creature cards", "cards"),
    ],
    &[
        (r#""DifferentNames""#, r#"{"TotalManaValueAtMost":6}"#),
    ],
)]
#[case::of_a_total_mana_value(
    r#"{"Spell":{"targets":[{"what":{"Together":{"what":{"Object":[{"Type":"Creature"},{"In":"Graveyard"},{"OwnedBy":"You"}]},"rule":{"TotalManaValueAtMost":3}}},"bounds":{"min":0,"max":2}}],"effects":[{"Move":{"what":{"Target":0},"to":"Hand"}}]}}"#,
    "Return up to two target creature cards with total mana value 3 or less from your graveyard to your hand.",
    &[
        ("total mana value", "mana value"),
        ("3 or less", "3 or greater"),
        ("3 or less", "4 or less"),
        ("total mana value", "total power"),
    ],
    &[
        (r#""TotalManaValueAtMost":3"#, r#""TotalManaValueAtMost":2"#),
    ],
)]
#[case::dealt_damage_to_you(
    r#"{"Spell":{"effects":[{"Destroy":{"what":{"Each":[{"Type":"Creature"},{"DidThisTurn":{"event":"Damaged","to":"You"}}]}}}]}}"#,
    "Destroy all creatures that dealt damage to you this turn.",
    &[
        ("dealt damage", "dealt combat damage"),
        ("to you", "to a player"),
        (" to you", ""),
        ("this turn", "this combat"),
        ("that dealt damage to you", "that were dealt damage"),
        ("this turn", "last turn"),
    ],
    &[
        (r#""to":"You""#, r#""to":"This""#),
        (r#""Damaged""#, r#""Attacked""#),
        (r#""to":"You""#, r#""to":"You","by":"You""#),
    ],
)]
#[case::attacked_or_blocked(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"},{"AnyOf":["AttackedThisTurn",{"DidThisTurn":{"event":"Blocked"}}]}]}}],"effects":[{"Exile":{"what":{"Target":0}}}]}}"#,
    "Exile target creature that attacked or blocked this turn.",
    &[
        ("attacked or blocked", "blocked"),
        ("attacked or blocked", "attacked"),
        ("or blocked", "and blocked"),
        ("this turn", "this combat"),
    ],
    &[
        (r#""event":"Blocked""#, r#""event":"Blocked","to":"This""#),
    ],
)]
#[case::two_kinds_of_two_colors(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"AnyOf":[{"Not":{"AnyOf":[{"Not":{"Type":"Creature"}},{"Not":{"Color":"Black"}}]}},{"Not":{"AnyOf":[{"Not":{"Type":"Creature"}},{"Not":{"Color":"Red"}}]}},{"Not":{"AnyOf":[{"Not":{"Type":"Planeswalker"}},{"Not":{"Color":"Black"}}]}},{"Not":{"AnyOf":[{"Not":{"Type":"Planeswalker"}},{"Not":{"Color":"Red"}}]}}]}]}}],"effects":[{"Exile":{"what":{"Target":0}}}]}}"#,
    "Exile target creature or planeswalker that's black or red.",
    &[
        ("black or red", "black"),
        ("black or red", "black or green"),
        ("creature or planeswalker", "creature"),
        ("that's black or red", "that isn't black or red"),
        ("creature or planeswalker", "creature or artifact"),
        ("black or red", "black and red"),
    ],
    &[
        (r#",{"Not":{"AnyOf":[{"Not":{"Type":"Planeswalker"}},{"Not":{"Color":"Red"}}]}}"#, ""),
    ],
)]
#[case::tokens_of_a_counted_size(
    r#"{"Spell":{"effects":[{"CreateToken":{"token":{"Sized":{"size":{"Count":[{"Subtype":"Forest"},{"ControlledBy":"You"}]},"token":{"name":"Horror","colors":["Black"],"types":["Creature"],"subtypes":["Horror"]}}},"as":"token"}}]}}"#,
    "Create an X/X black Horror creature token, where X is the number of Forests you control.",
    &[
        ("X/X", "X/1"),
        ("X/X", "1/1"),
        ("Forests", "Swamps"),
        ("an X/X", "two X/X"),
        ("black", "red"),
        (", where X is the number of Forests you control", ""),
        ("you control", "on the battlefield"),
    ],
    &[
        (r#""size":"#, r#""toughness":1,"size":"#),
    ],
)]
#[case::discovers_an_amount(
    r#"{"Spell":{"effects":[{"ExileUntil":{"filter":[{"Not":{"Type":"Land"}},{"Compare":{"stat":"ManaValue","op":"Le","to":{"Count":[{"Subtype":"Forest"},{"ControlledBy":"You"}]}}}],"as":"found","exiled_as":"exiled"}},{"CastFromZone":{"what":{"Bound":"found"},"free":true,"at_most":{"Count":[{"Subtype":"Forest"},{"ControlledBy":"You"}]},"otherwise":[{"Move":{"what":{"Bound":"found"},"to":"Hand"}}]}},{"Move":{"what":{"Bound":"exiled"},"to":{"Library":{"place":"Bottom","order":"Random"}}}},{"Performed":{"action":"Discovered","card":{"Bound":"found"},"value":{"Count":[{"Subtype":"Forest"},{"ControlledBy":"You"}]}}}]}}"#,
    "Discover X, where X is the number of Forests you control.",
    &[
        ("Discover X", "Discover 3"),
        ("Forests", "Islands"),
        (", where X is the number of Forests you control", ""),
        ("Discover", "Cascade"),
        ("Forests you control", "Forests"),
    ],
    &[
        (r#""at_most":{"Count":[{"Subtype":"Forest"}"#, r#""at_most":{"Count":[{"Subtype":"Island"}"#),
        (r#""op":"Le""#, r#""op":"Lt""#),
        (r#""otherwise":[{"Move":{"what":{"Bound":"found"},"to":"Hand"}}]"#, r#""otherwise":[]"#),
    ],
)]
#[case::each_deals_its_power(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"DealDamage":{"source":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]},"to":{"Target":0},"amount":1}}]}}"#,
    "Each creature you control deals 1 damage to target creature.",
    &[
        ("you control", "an opponent controls"),
        ("Each creature", "Each permanent"),
        ("1 damage", "2 damage"),
        ("Each creature you control", "~"),
        ("target creature", "any target"),
    ],
    &[
        (r#""amount":1"#, r#""amount":2"#),
    ],
)]
#[case::only_one_of_two_ways(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Move":{"what":{"Target":0},"to":"Hand"}},{"If":{"condition":{"Compare":{"left":{"Life":"You"},"op":"Le","right":5}},"then":[{"Draw":{}}]}}]}}"#,
    "Return target creature to its owner's hand. Draw a card if your life total is 5 or less.",
    &[
        ("5 or less", "5 or greater"),
        (" if your life total is 5 or less", ""),
        ("your life total", "an opponent's life total"),
        ("if your", "as long as your"),
        ("Draw a card", "Draw two cards"),
    ],
    &[
        (r#""op":"Le""#, r#""op":"Lt""#),
    ],
)]
#[case::exiled_when_it_would_leave(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"},{"OwnedBy":"You"},{"In":"Graveyard"}]}}],"effects":[{"Move":{"what":{"Target":0},"to":{"Battlefield":{}},"as":"m"}},{"Shield":{"when":{"ZoneChange":{"what":[{"Is":{"Bound":"m"}}],"from":"Battlefield"}},"by":{"MoveTo":"Exile"},"duration":"Forever"}}]}}"#,
    "Return target creature card from your graveyard to the battlefield. If that creature would leave the battlefield, exile it instead of putting it anywhere else.",
    &[
        ("leave the battlefield", "die"),
        ("exile it instead of putting it anywhere else", "exile it instead"),
        ("exile it", "return it to its owner's hand"),
        ("If that creature", "If a creature"),
        (" anywhere else", " into a graveyard"),
    ],
    &[
        (r#""from":"Battlefield"}},"by""#, r#""from":"Battlefield","to":"Graveyard"}},"by""#),
        (r#""duration":"Forever""#, r#""duration":"UntilEndOfTurn""#),
    ],
)]
#[case::exiled_when_one_would_die(
    r#"{"Spell":{"effects":[{"Continuous":{"affected":{"Each":[{"Type":"Creature"}]},"mods":[{"ModifyPT":{"power":-2,"toughness":-2}}],"duration":"UntilEndOfTurn"}},{"Shield":{"when":{"ZoneChange":{"what":[{"Type":"Creature"}],"from":"Battlefield","to":"Graveyard"}},"by":{"MoveTo":"Exile"},"duration":"UntilEndOfTurn"}}]}}"#,
    "All creatures get -2/-2 until end of turn. If a creature would die this turn, exile it instead.",
    &[
        ("a creature would", "a permanent would"),
        ("a creature would", "a creature you control would"),
        (" this turn", ""),
        ("exile it instead", "exile it"),
        ("would die", "would leave the battlefield"),
    ],
    &[
        (r#""duration":"UntilEndOfTurn"}}]"#, r#""duration":"Forever"}}]"#),
    ],
)]
#[case::nothing_reaches_the_graveyard(
    r#"{"Spell":{"effects":[{"Draw":{}},{"Shield":{"when":{"ZoneChange":{"what":[{"Not":"Token"},{"OwnedBy":"You"}],"to":"Graveyard"}},"by":{"MoveTo":"Exile"},"duration":"UntilEndOfTurn"}}]}}"#,
    "Draw a card. If a card would be put into your graveyard from anywhere this turn, exile that card instead.",
    &[
        ("your graveyard", "a graveyard"),
        ("your graveyard", "an opponent's graveyard"),
        ("from anywhere", "from the battlefield"),
        (" this turn", ""),
        ("a card would", "a creature card would"),
    ],
    &[
        (r#""OwnedBy":"You""#, r#""OwnedBy":"Opponents""#),
        (r#"{"Not":"Token"},"#, ""),
    ],
)]
#[case::enters_as_something_more(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"from":"Battlefield","to":"Graveyard"}},"effects":[{"Move":{"what":"Triggering","to":{"R6502BattlefieldAs":{"becomes":[{"AddSubtype":"Spirit"}],"under":"You"}}}}]}}"#,
    "When ~ dies, return it to the battlefield under your control. It's a Spirit in addition to its other types.",
    &[
        ("a Spirit", "a Zombie"),
        (" in addition to its other types", ""),
        ("under your control", "under its owner's control"),
        (" It's a Spirit in addition to its other types.", ""),
        ("the battlefield under", "the battlefield tapped under"),
    ],
    &[
        (r#""becomes":[{"AddSubtype":"Spirit"}]"#, r#""becomes":[{"AddSubtype":"Spirit"},{"AddKeyword":"Haste"}]"#),
    ],
)]
#[case::one_kept_the_other_buried(
    r#"{"Spell":{"effects":[{"Search":{"filter":[],"count":{"min":2,"max":2},"as":"card"}},{"Choose":{"from":{"Bound":"card"},"as":"kept","rest_as":"rest"}},{"Move":{"what":{"Bound":"kept"},"to":"Hand"}},{"Move":{"what":{"Bound":"rest"},"to":"Graveyard"}},{"Shuffle":{}}]}}"#,
    "Search your library for two cards. Put one into your hand and the other into your graveyard. Then shuffle.",
    &[
        ("two cards", "three cards"),
        ("the other into your graveyard", "the other on the bottom of your library"),
        ("Put one", "Put two"),
        (" Then shuffle.", ""),
        ("your hand and the other into your graveyard", "your graveyard and the other into your hand"),
    ],
    &[
        (r#""min":2,"max":2"#, r#""min":0,"max":2"#),
    ],
)]
#[case::some_exiled_the_rest_back(
    r#"{"Spell":{"effects":[{"LookAtTop":{"count":3,"as":"top"}},{"Choose":{"from":{"Bound":"top"},"count":{"min":0,"max":null},"as":"k","rest_as":"r"}},{"Exile":{"what":{"Bound":"k"}}},{"Move":{"what":{"Bound":"r"},"to":{"Library":{"place":"Top","order":"Chosen"}}}}]}}"#,
    "Look at the top three cards of your library. Exile any number of those cards, then put the rest back in any order.",
    &[
        ("any number of", "all"),
        ("any number of", "one of"),
        ("back in any order", "on the bottom in any order"),
        ("in any order", "in a random order"),
        ("top three", "top two"),
        ("put the rest back", "put them back"),
    ],
    &[
        (r#""place":"Top""#, r#""place":"Bottom""#),
        (r#""min":0"#, r#""min":1"#),
    ],
)]
#[case::stays_tapped_for_one_step(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]},"bounds":{"min":0,"max":2}}],"effects":[{"Tap":{"what":{"Target":0}}},{"Continuous":{"affected":{"Target":0},"mods":["DoesntUntap"],"duration":"NextUntapStep"}}]}}"#,
    "Tap up to two target creatures. Those creatures don't untap during their controllers' next untap steps.",
    &[
        ("next untap steps", "untap steps"),
        ("Those creatures", "All creatures"),
        ("their controllers'", "your"),
        ("don't untap", "can't attack"),
        ("Those creatures don't", "That creature doesn't"),
    ],
    &[
        (r#""NextUntapStep""#, r#""Forever""#),
    ],
)]
#[case::protection_from_the_chosen(
    r#"{"Spell":{"effects":[{"ChooseValue":{"kind":"Color","as":"c"}},{"Continuous":{"affected":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]},"mods":[{"AddKeyword":{"Protection":[{"ChosenAs":"c"}]}}],"duration":"UntilEndOfTurn"}}]}}"#,
    "Choose a color. Creatures you control gain protection from the chosen color until end of turn.",
    &[
        ("the chosen color", "all colors"),
        ("the chosen color", "the chosen player"),
        ("Creatures you control", "Creatures"),
        ("Choose a color", "Choose a creature type"),
        ("protection from the chosen color", "hexproof"),
    ],
    &[
        (r#"{"ChosenAs":"c"}"#, r#"{"ChosenAs":"d"}"#),
    ],
)]
#[case::those_creatures_also(
    r#"{"Spell":{"effects":[{"Continuous":{"affected":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]},"mods":[{"ModifyPT":{"power":2,"toughness":1}}],"duration":"UntilEndOfTurn"}},{"If":{"condition":"Kicked","then":[{"Continuous":{"affected":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]},"mods":[{"AddKeyword":"Trample"}],"duration":"UntilEndOfTurn"}}]}}]}}"#,
    "Creatures you control get +2/+1 until end of turn. If this spell was kicked, those creatures also gain trample until end of turn.",
    &[
        ("those creatures", "that creature"),
        ("trample", "haste"),
        ("was kicked", "wasn't kicked"),
        ("those creatures also gain", "creatures your opponents control gain"),
    ],
    &[
        (r#""mods":[{"AddKeyword":"Trample"}]"#, r#""mods":[{"AddKeyword":"Trample"},{"AddKeyword":"Haste"}]"#),
    ],
)]
#[case::itself_and_one_other(
    r#"{"Activated":{"cost":"{8}","targets":[{"what":{"Object":[{"Type":"Creature"},"Other"]},"bounds":{"min":0,"max":1}}],"effects":[{"Continuous":{"affected":{"Each":[{"AnyOf":["This",{"Is":{"Target":0}}]}]},"mods":[{"ModifyPT":{"power":3,"toughness":3}}],"duration":"UntilEndOfTurn"}}]}}"#,
    "{8}: ~ and up to one other target creature each get +3/+3 until end of turn.",
    &[
        ("up to one other", "one other"),
        ("~ and up", "Up"),
        ("other target creature", "other target permanent"),
        ("up to one other", "up to two other"),
        ("+3/+3", "+3/+0"),
    ],
    &[
        (r#""max":1"#, r#""max":2"#),
        (r#","Other""#, ""),
    ],
)]
#[case::each_with_the_kind_makes_one(
    r#"{"Spell":{"effects":[{"RepeatEach":{"over":"EachPlayer","as":"p","effects":[{"If":{"condition":{"Compare":{"left":{"Count":[{"Type":"Artifact"},{"ControlledBy":{"Bound":"p"}}]},"op":"Ge","right":1}},"then":[{"Draw":{"who":{"Bound":"p"}}}]}}]}}]}}"#,
    "Each player who controls an artifact draws a card.",
    &[
        ("an artifact", "an enchantment"),
        ("Each player", "Each opponent"),
        ("who controls", "who doesn't control"),
        ("an artifact", "two or more artifacts"),
        ("draws a card", "draws two cards"),
    ],
    &[
        (r#""over":"EachPlayer""#, r#""over":"Opponents""#),
        (r#""right":1"#, r#""right":2"#),
    ],
)]
#[case::here_or_there_by_its_value(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"},{"OwnedBy":"You"},{"In":"Graveyard"}]}}],"effects":[{"If":{"condition":{"CountOf":{"subject":{"Target":0},"selector":[{"Compare":{"stat":"ManaValue","op":"Le","to":2}}],"op":"Ge","right":1}},"then":[{"Move":{"what":{"Target":0},"to":{"Battlefield":{}}}}],"otherwise":[{"Move":{"what":{"Target":0},"to":"Hand"}}]}}]}}"#,
    "Choose target creature card in your graveyard. Return that card to the battlefield if its mana value is 2 or less. Otherwise, put it into your hand.",
    &[
        ("2 or less", "2 or greater"),
        ("Otherwise, put", "Then put"),
        ("mana value", "power"),
        ("into your hand", "on top of your library"),
        ("to the battlefield if", "to the battlefield tapped if"),
    ],
    &[
        (r#""op":"Le""#, r#""op":"Lt""#),
    ],
)]
#[case::traded_after_an_ability_word(
    r#"{"Spell":{"effects":[{"If":{"condition":{"Compare":{"left":{"Tallied":{"who":"You","what":"Attackers"}},"op":"Ge","right":1}},"then":[{"Draw":{"count":3}}],"otherwise":[{"Draw":{"count":1}}]}}]}}"#,
    "Draw a card.\nRaid — If you attacked this turn, instead draw three cards.",
    &[
        ("instead draw", "draw"),
        ("If you attacked", "If an opponent attacked"),
        ("three cards", "two cards"),
        ("Raid — If you attacked this turn, instead", "Raid — Instead"),
        ("this turn", "last turn"),
    ],
    &[
        (r#""op":"Ge""#, r#""op":"Lt""#),
    ],
)]
#[case::a_planeswalker_dies_as_well(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"AnyOf":[{"Type":"Creature"},{"Type":"Planeswalker"}]},{"ControlledBy":"Opponents"}]}}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":5}},{"Shield":{"when":{"ZoneChange":{"what":[{"Is":{"Target":0}},{"AnyOf":[{"Type":"Creature"},{"Type":"Planeswalker"}]}],"from":"Battlefield","to":"Graveyard"}},"by":{"MoveTo":"Exile"},"duration":"UntilEndOfTurn"}}]}}"#,
    "~ deals 5 damage to target creature or planeswalker an opponent controls. If that permanent would die this turn, exile it instead.",
    &[
        ("If that permanent would", "If a permanent would"),
        (" this turn", ""),
        ("exile it", "tap it"),
    ],
    &[(
        r#"[{"Is":{"Target":0}},{"AnyOf":[{"Type":"Creature"},{"Type":"Planeswalker"}]}]"#,
        r#"[{"Is":{"Target":0}},{"Type":"Creature"}]"#,
    )],
)]
#[case::they_fight_each_other(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"You"}]}},{"what":{"Object":[{"Type":"Creature"},{"Not":{"ControlledBy":"You"}}]}}],"effects":[{"If":{"condition":"Kicked","then":[{"PutCounters":{"on":{"Target":0},"counter":"+1/+1"}}]}},{"Fight":{"what":{"Target":0},"with":{"Target":1}}}]}}"#,
    "Choose target creature you control and target creature you don't control. If this spell was kicked, put a +1/+1 counter on the creature you control. Then those creatures fight each other.",
    &[
        ("those creatures fight", "those permanents fight"),
        ("fight each other", "fight"),
        ("creatures fight each other", "creatures deal damage to each other"),
        ("Then those", "Then all"),
    ],
    &[
        (r#""with":{"Target":1}"#, r#""with":{"Target":0}"#),
    ],
)]
#[case::that_many_and_one(
    r#"{"Spell":{"effects":[{"Discard":{"count":{"Count":[{"In":"Hand"},{"OwnedBy":"You"}]},"as":"d"}},{"Draw":{"count":{"Sum":[{"Bound":"d~moved"},1]}}}]}}"#,
    "Discard all the cards in your hand, then draw that many cards plus one.",
    &[
        ("plus one", "minus one"),
        ("plus one", "plus two"),
        (" plus one", ""),
        ("draw", "mill"),
    ],
    &[
        (r#""d~moved"},1"#, r#""d~moved"},2"#),
        (r#""d~moved"},1"#, r#""d~moved"},-1"#),
    ],
)]
#[case::that_many_of_all_exiled(
    r#"{"Spell":{"effects":[{"Exile":{"what":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]},"as":"e"}},{"Draw":{"count":{"Bound":"e~moved"}}}]}}"#,
    "Exile all creatures you control. Then draw that many cards.",
    &[
        ("that many cards", "a card"),
        ("you control", "your opponents control"),
        ("Exile", "Destroy"),
        ("draw", "discard"),
    ],
    &[
        (r#""e~moved"}"#, r#""f~moved"}"#),
    ],
)]
#[case::theirs_put_there_this_way(
    r#"{"Spell":{"targets":[{"what":"Player"}],"effects":[{"Mill":{"who":{"Target":0},"count":4,"as":"m"}},{"Draw":{"count":{"Count":[{"Type":"Creature"},{"Is":{"Bound":"m"}},{"In":"Graveyard"},{"OwnedBy":{"Target":0}}]}}}]}}"#,
    "Target player mills four cards. You draw a card for each creature card put into their graveyard this way.",
    &[
        ("their graveyard", "your graveyard"),
        ("creature card", "card"),
        ("creature card", "land card"),
        (" this way", ""),
        ("You draw", "They draw"),
    ],
    &[
        (r#""OwnedBy":{"Target":0}"#, r#""OwnedBy":"You""#),
        (r#""In":"Graveyard""#, r#""In":"Exile""#),
    ],
)]
#[case::hand_and_graveyard(
    r#"{"Spell":{"targets":[{"what":"Player"}],"effects":[{"Exile":{"what":{"Each":[{"OwnedBy":{"Target":0}},{"AnyOf":[{"In":"Hand"},{"In":"Graveyard"}]}]}}}]}}"#,
    "Exile all cards from target player's hand and graveyard.",
    &[
        ("hand and graveyard", "hand"),
        ("hand and graveyard", "graveyard"),
        ("hand and graveyard", "hand and library"),
        ("target player's", "your"),
        ("all cards", "all creature cards"),
        ("all cards", "a card"),
    ],
    &[
        (r#"{"In":"Hand"}"#, r#"{"In":"Library"}"#),
    ],
)]
#[case::equipment_equips_for(
    r#"{"Static":{"affected":{"Each":[{"Subtype":"Equipment"},{"ControlledBy":"You"}]},"mods":[{"AddKeyword":{"EquipTo":{"to":[{"Subtype":"Knight"}],"cost":"{0}"}}}]}}"#,
    "Equipment you control have equip Knight {0}.",
    &[
        ("Knight ", "Soldier "),
        ("Knight ", ""),
        ("{0}", "{1}"),
        ("you control", "your opponents control"),
        ("Equipment you", "Auras you"),
    ],
    &[
        (r#""cost":"{0}""#, r#""cost":"{2}""#),
        (r#""Subtype":"Knight""#, r#""Subtype":"Elf""#),
    ],
)]
#[case::spells_you_cast_have(
    r#"{"Static":{"affected":{"Each":["Commander",{"ControlledBy":"You"},{"In":"Stack"}]},"mods":[{"AddKeyword":"Cascade"}]}}"#,
    "Commander spells you cast have cascade.",
    &[
        ("you cast", "your opponents cast"),
        ("Commander spells", "Spells"),
        ("Commander spells", "Creature spells"),
        ("cascade", "storm"),
        ("spells you cast", "creatures you control"),
    ],
    &[
        (r#""Commander","#, ""),
        (r#""In":"Stack""#, r#""In":"Graveyard""#),
        (r#""ControlledBy":"You""#, r#""ControlledBy":"Opponents""#),
    ],
)]
#[case::all_it_revealed(
    r#"{"Spell":{"effects":[{"RevealUntil":{"filter":[{"Type":"Artifact"}],"as":"found","revealed_as":"revealed2"}},{"Let":{"as":"seen3","amount":{"Count":[{"Is":{"Bound":"revealed2"}},{"In":"Library"}]}}},{"Move":{"what":{"Bound":"found"},"to":{"Battlefield":{}}}},{"Move":{"what":{"Bound":"revealed2"},"to":{"Library":{"place":"Bottom","order":"Random"}}}},{"DealDamage":{"to":"You","amount":{"Bound":"seen3"}}}]}}"#,
    "Reveal cards from the top of your library until you reveal an artifact card. Put that card onto the battlefield and the rest on the bottom of your library in a random order. ~ deals damage to you equal to the number of cards revealed this way.",
    &[
        ("cards revealed this way", "artifact cards revealed this way"),
        ("cards revealed this way", "cards exiled this way"),
        ("to you", "to each player"),
        ("the number of cards", "twice the number of cards"),
    ],
    &[
        (r#""amount":{"Bound":"seen3"}"#, r#""amount":{"Sum":[{"Bound":"seen3"},-1]}"#),
    ],
)]
#[case::back_on_top_in_any_order(
    r#"{"Spell":{"effects":[{"Search":{"filter":[{"Type":"Creature"}],"count":{"min":0,"max":3},"reveal":true,"as":"f"}},{"Shuffle":{}},{"Move":{"what":{"Bound":"f"},"to":{"Library":{"place":"Top","order":"Chosen"}}}}]}}"#,
    "Search your library for up to three creature cards, reveal them, then shuffle and put those cards on top in any order.",
    &[
        ("on top in", "on the bottom in"),
        ("in any order", "in a random order"),
        ("up to three", "three"),
        ("reveal them, ", ""),
        (" in any order", ""),
    ],
    &[
        (r#""place":"Top""#, r#""place":"Bottom""#),
    ],
)]
#[case::those_with_flying(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]},"bounds":{"min":"X","max":"X"}}],"effects":[{"Tap":{"what":{"Target":0}}},{"DealDamage":{"to":{"Each":[{"Is":{"Target":0}},{"HasKeyword":"Flying"}]},"amount":2}}]}}"#,
    "Tap X target creatures. ~ deals 2 damage to each of those creatures with flying.",
    &[
        (" with flying", ""),
        ("each of those creatures", "each creature"),
        ("with flying", "without flying"),
        ("with flying", "with reach"),
    ],
    &[
        (r#",{"HasKeyword":"Flying"}"#, ""),
    ],
)]
#[case::that_one_and_itself(
    r#"{"Triggered":{"when":{"BecomesBlocked":{"what":[{"Type":"Creature"}],"by":["This"]}},"effects":[{"Destroy":{"what":{"Each":[{"AnyOf":[{"Is":"Triggering"},{"Is":"This"}]}]}}}]}}"#,
    "When ~ blocks a creature, destroy that creature and ~.",
    &[
        (" and ~", ""),
        ("that creature and ~", "~"),
        ("destroy that creature and", "destroy target creature and"),
        ("destroy", "exile"),
    ],
    &[
        (r#"{"Is":"Triggering"},"#, ""),
    ],
)]
#[case::each_player_who_controls_one(
    r#"{"Spell":{"effects":[{"DealDamage":{"to":{"PlayersWhere":{"who":"EachPlayer","test":{"Compare":{"left":{"Count":[{"Type":"Creature"},{"Color":"White"},{"ControlledBy":"You"}]},"op":"Ge","right":1}}}},"amount":2}}]}}"#,
    "~ deals 2 damage to each player who controls a white creature.",
    &[
        ("each player", "each opponent"),
        ("who controls", "who doesn't control"),
        ("a white creature", "a black creature"),
        ("a white creature", "two or more white creatures"),
        ("2 damage", "3 damage"),
    ],
    &[
        (r#""right":1"#, r#""right":2"#),
        (r#""op":"Ge""#, r#""op":"Eq""#),
        (r#""who":"EachPlayer""#, r#""who":"Opponents""#),
    ],
)]
#[case::each_opponent_who_controls_none(
    r#"{"Spell":{"effects":[{"LoseLife":{"who":{"PlayersWhere":{"who":"Opponents","test":{"Compare":{"left":{"Count":[{"Subtype":"Elf"},{"ControlledBy":"You"}]},"op":"Eq","right":0}}}},"amount":1}}]}}"#,
    "Each opponent who doesn't control an Elf loses 1 life.",
    &[
        ("doesn't control", "controls"),
        ("Each opponent", "Each player"),
        ("an Elf", "a Goblin"),
        ("loses", "gains"),
    ],
    &[
        (r#""right":0"#, r#""right":1"#),
        (r#""op":"Eq""#, r#""op":"Ge""#),
    ],
)]
#[case::as_many_as_opponents_who(
    r#"{"Spell":{"effects":[{"Draw":{"count":{"Players":{"PlayersWhere":{"who":"Opponents","test":{"Compare":{"left":{"Count":[{"Type":"Artifact"},{"ControlledBy":"You"}]},"op":"Ge","right":1}}}}}}}]}}"#,
    "Draw cards equal to the number of opponents who control an artifact.",
    &[
        ("opponents who", "players who"),
        ("an artifact", "an enchantment"),
        ("who control", "who don't control"),
        ("the number of", "twice the number of"),
    ],
    &[
        (r#""who":"Opponents""#, r#""who":"EachPlayer""#),
        (r#""right":1"#, r#""right":3"#),
    ],
)]
#[case::for_each_poisoned_one(
    r#"{"Spell":{"effects":[{"Draw":{"count":{"Players":{"PlayersWhere":{"who":"Opponents","test":{"Compare":{"left":{"Counters":{"on":"You","counter":"poison"}},"op":"Ge","right":3}}}}}}}]}}"#,
    "Draw a card for each opponent who has three or more poison counters.",
    &[
        ("three or more", "two or more"),
        ("three or more", "three or fewer"),
        ("poison", "energy"),
        ("opponent who", "player who"),
    ],
    &[
        (r#""right":3"#, r#""right":4"#),
        (r#""poison""#, r#"{"Other":"rad"}"#),
    ],
)]
#[case::all_but_the_target(
    r#"{"Spell":{"targets":[{"what":"Player"}],"effects":[{"Draw":{"who":{"PlayersWhere":{"who":"EachPlayer","test":{"Not":{"Among":{"Target":0}}}}}}}]}}"#,
    "Each player other than target player draws a card.",
    &[
        ("other than target player", "other than you"),
        ("Each player", "Each opponent"),
        (" other than target player", ""),
        ("target player", "target opponent"),
    ],
    &[
        (r#"{"Not":{"Among":{"Target":0}}}"#, r#"{"Among":{"Target":0}}"#),
    ],
)]
#[case::all_but_its_controller(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Exile":{"what":{"Target":0}}},{"Draw":{"who":{"PlayersWhere":{"who":"EachPlayer","test":{"Not":{"Among":{"ControllerOf":{"Target":0}}}}}}}}]}}"#,
    "Exile target creature. Each player other than its controller draws a card.",
    &[
        ("its controller", "its owner"),
        ("Each player", "Each opponent"),
        ("draws", "discards"),
    ],
    &[
        (r#""ControllerOf""#, r#""OwnerOf""#),
    ],
)]
#[case::who_has_more_than_you(
    r#"{"Spell":{"effects":[{"LoseLife":{"who":{"PlayersWhere":{"who":"Opponents","test":{"Compare":{"left":{"Count":[{"Type":"Creature"},{"ControlledBy":"You"}]},"op":"Gt","right":{"Count":[{"Type":"Creature"},{"ControlledBy":"Asker"}]}}}}},"amount":1}}]}}"#,
    "Each opponent who controls more creatures than you loses 1 life.",
    &[
        ("more creatures", "fewer creatures"),
        ("creatures", "lands"),
        ("than you", "than each other player"),
        ("Each opponent", "Each player"),
    ],
    &[
        (r#""op":"Gt""#, r#""op":"Ge""#),
        (r#""ControlledBy":"Asker""#, r#""ControlledBy":"You""#),
    ],
)]
#[case::who_lost_life(
    r#"{"Spell":{"effects":[{"Discard":{"who":{"PlayersWhere":{"who":"Opponents","test":{"Compare":{"left":{"Tallied":{"who":"You","what":"LifeLost"}},"op":"Ge","right":3}}}}}}]}}"#,
    "Each opponent who lost 3 or more life this turn discards a card.",
    &[
        ("3 or more", "2 or more"),
        ("lost", "gained"),
        (" this turn", ""),
        ("3 or more life", "life"),
    ],
    &[
        (r#""right":3"#, r#""right":1"#),
        (r#""LifeLost""#, r#""LifeGainedTotal""#),
    ],
)]
#[case::three_kinds_you_control(
    r#"{"Static":{"affected":{"Each":[{"AnyOf":[{"Subtype":"Skeleton"},{"Subtype":"Vampire"},{"Subtype":"Zombie"}]},{"ControlledBy":"You"}]},"mods":[{"ModifyPT":{"power":1,"toughness":1}}]}}"#,
    "Skeletons, Vampires, and Zombies you control get +1/+1.",
    &[
        (", Vampires, and", " and"),
        ("Zombies", "Spirits"),
        ("you control", "your opponents control"),
        ("Skeletons", "Other Skeletons"),
        ("+1/+1", "+1/+0"),
    ],
    &[
        (r#"{"Subtype":"Vampire"},"#, ""),
        (r#""power":1"#, r#""power":2"#),
    ],
)]
#[case::two_kinds_you_control(
    r#"{"Static":{"affected":{"Each":[{"AnyOf":[{"Subtype":"Goblin"},{"Subtype":"Orc"}]},{"ControlledBy":"You"}]},"mods":[{"ModifyPT":{"power":1,"toughness":1}}]}}"#,
    "Goblins and Orcs you control get +1/+1.",
    &[
        (" and Orcs", ""),
        ("Orcs", "Elves"),
        ("you control", "your opponents control"),
    ],
    &[
        (r#""Subtype":"Goblin""#, r#""Subtype":"Genie""#),
        (r#""toughness":1"#, r#""toughness":2"#),
    ],
)]
#[case::who_puts_the_counter(
    r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep"}},"targets":[{"what":{"ChosenBy":{"who":"Triggering","what":{"Object":[{"Type":"Creature"}]}}}}],"effects":[{"May":{"who":"Triggering","effects":[{"PutCounters":{"on":{"Target":0},"counter":"+1/+1","by":"Triggering"}}]}}]}}"#,
    "At the beginning of each player's upkeep, that player may put a +1/+1 counter on target creature of their choice.",
    &[
        ("that player may", "you may"),
        ("+1/+1", "-1/-1"),
        ("each player's upkeep", "each player's end step"),
    ],
    &[
        (r#""by":"Triggering""#, r#""by":"Opponents""#),
        (r#""by":"Triggering""#, r#""by":"You""#),
    ],
)]
#[case::any_other_target(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"You"}]}},{"what":{"Another":{"what":"AnyTarget","earlier":[0]}}}],"effects":[{"DealDamage":{"source":{"Target":0},"to":{"Target":1},"amount":{"Stat":{"of":{"Target":0},"stat":"Power"}}}}]}}"#,
    "Target creature you control deals damage equal to its power to any other target.",
    &[
        ("any other target", "any target"),
        ("any other target", "another target creature"),
        ("its power", "its toughness"),
        ("any other target", "you"),
    ],
    &[
        (r#"{"Another":{"what":"AnyTarget","earlier":[0]}}"#, r#""AnyTarget""#),
    ],
)]
#[case::each_deals_to_the_target(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"},{"Not":{"ControlledBy":"You"}}]}}],"effects":[{"RepeatEach":{"over":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]},"as":"d","effects":[{"DealDamage":{"source":{"Bound":"d"},"to":{"Target":0},"amount":{"Stat":{"of":{"Bound":"d"},"stat":"Power"}}}}]}}]}}"#,
    "Choose target creature you don't control. Each creature you control deals damage equal to its power to that creature.",
    &[
        ("its power", "its toughness"),
        ("Each creature you control", "Each creature"),
        ("to that creature", "to you"),
        ("to that creature", "to itself"),
        ("deals damage equal to its power", "deals 1 damage"),
    ],
    &[
        (r#""to":{"Target":0}"#, r#""to":{"Bound":"d"}"#),
        (r#""stat":"Power""#, r#""stat":"Toughness""#),
        (r#""of":{"Bound":"d"}"#, r#""of":{"Target":0}"#),
    ],
)]
#[case::the_other_card_stays(
    r#"{"Spell":{"targets":[{"what":"Opponent"}],"effects":[{"LookAtTop":{"who":{"Target":0},"count":2,"as":"t"}},{"Choose":{"from":{"Bound":"t"},"as":"k","rest_as":"r"}},{"Exile":{"what":{"Bound":"k"}}},{"Move":{"what":{"Bound":"r"},"to":{"Library":{"place":"Top","order":"Chosen"}}}}]}}"#,
    "Look at the top two cards of target opponent's library, then exile one of them.",
    &[
        ("top two", "top three"),
        ("exile one", "exile two"),
        ("target opponent's", "your"),
        ("exile one of them", "exile them"),
    ],
    &[
        (r#""count":2"#, r#""count":3"#),
        (r#""place":"Top""#, r#""place":"Bottom""#),
        (r#""Exile":{"what":{"Bound":"k"}}"#, r#""Exile":{"what":{"Bound":"t"}}"#),
    ],
)]
#[case::those_creatures_untap(
    r#"{"Spell":{"effects":[{"Continuous":{"affected":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]},"mods":[{"ModifyPT":{"power":2,"toughness":0}}],"duration":"UntilEndOfTurn"}},{"If":{"condition":{"Not":"YourTurn"},"then":[{"Untap":{"what":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]}}}]}}]}}"#,
    "Creatures you control get +2/+0 until end of turn. If it's not your turn, untap those creatures.",
    &[
        ("untap those creatures", "untap that creature"),
        ("untap those", "tap those"),
        ("untap those creatures", "untap those lands"),
        ("untap those creatures", "untap all creatures"),
    ],
    &[
        (r#""what":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]}"#, r#""what":{"Each":[{"Type":"Creature"}]}"#),
        (r#""what":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]}"#, r#""what":{"Each":[{"Type":"Creature"},"Other",{"ControlledBy":"You"}]}"#),
    ],
)]
#[case::one_life_for_each_of_those(
    r#"{"Spell":{"effects":[{"PutCounters":{"on":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"},"Attacking"]},"counter":"+1/+1"}},{"GainLife":{"amount":{"Count":[{"Type":"Creature"},{"ControlledBy":"You"},"Attacking"]}}}]}}"#,
    "Put a +1/+1 counter on each attacking creature you control. You gain 1 life for each of those creatures.",
    &[
        ("1 life", "2 life"),
        ("those creatures", "those counters"),
        ("for each of", "for one of"),
        ("You gain", "You lose"),
    ],
    &[
        (r#""Count":[{"Type":"Creature"},{"ControlledBy":"You"},"Attacking"]"#, r#""Count":[{"Type":"Creature"},{"ControlledBy":"You"}]"#),
    ],
)]
#[case::that_player_is_its_owner(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":[],"from":"Battlefield","to":"Hand"}},"effects":[{"Discard":{"who":{"OwnerOf":"Triggering"}}}]}}"#,
    "Whenever a permanent is returned to a player's hand, that player discards a card.",
    &[
        ("that player discards", "you discard"),
        ("that player discards", "that player draws"),
        ("discards a card", "discards two cards"),
        ("a player's hand", "your hand"),
        ("that player", "each player"),
    ],
    &[
        (r#"{"OwnerOf":"Triggering"}"#, r#"{"ControllerOf":"Triggering"}"#),
        (r#""to":"Hand""#, r#""to":"Graveyard""#),
    ],
)]
#[case::the_attacked_player(
    r#"{"Triggered":{"when":{"GroupAttacksAt":{"what":[{"Subtype":"Warrior"},{"ControlledBy":"You"}],"at":"EachPlayer"}},"effects":[{"Continuous":{"affected":{"Target":0},"mods":["CantBlock"],"duration":"UntilEndOfTurn"}}],"targets":[{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"Against"}]}}]}}"#,
    "Whenever one or more Warriors you control attack a player, target creature that player controls can't block this turn.",
    &[
        ("that player controls", "you control"),
        ("that player controls", "an opponent controls"),
        ("attack a player", "attack an opponent"),
        ("Warriors", "Goblins"),
        ("can't block", "can't attack"),
    ],
    &[
        (r#"{"ControlledBy":"Against"}"#, r#"{"ControlledBy":"Opponents"}"#),
    ],
)]
#[case::who_controls_none_counted(
    r#"{"Spell":{"effects":[{"LoseLife":{"who":{"PlayersWhere":{"who":"Opponents","test":{"CountOf":{"subject":{"Each":[{"Subtype":"Elf"},{"ControlledBy":"You"}]},"selector":[],"op":"Eq","right":0}}}},"amount":1}}]}}"#,
    "Each opponent who doesn't control an Elf loses 1 life.",
    &[
        ("doesn't control", "controls"),
        ("an Elf", "a Goblin"),
        ("Each opponent", "Each player"),
    ],
    &[
        (r#""op":"Eq""#, r#""op":"Ge""#),
        (r#""right":0"#, r#""right":1"#),
    ],
)]
#[case::a_third_target(
    r#"{"Spell":{"targets":[{"what":"AnyTarget"},{"what":{"Another":{"what":"AnyTarget","earlier":[0]}}},{"what":{"Another":{"what":"AnyTarget","earlier":[0,1]}}}],"effects":[{"Together":{"effects":[{"DealDamage":{"to":{"Target":0},"amount":1}},{"DealDamage":{"to":{"Target":1},"amount":2}},{"DealDamage":{"to":{"Target":2},"amount":3}}]}}]}}"#,
    "~ deals 1 damage to any target, 2 damage to another target, and 3 damage to a third target.",
    &[
        ("another target", "any target"),
        ("a third target", "another target"),
        ("a third target", "target creature"),
        ("3 damage", "4 damage"),
    ],
    &[
        (r#""earlier":[0,1]"#, r#""earlier":[0]"#),
        (r#""earlier":[0,1]"#, r#""earlier":[1]"#),
    ],
)]
#[case::a_third_target_creature(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}},{"what":{"Object":[{"Type":"Creature"},{"Not":{"Is":{"Target":0}}}]}},{"what":{"Object":[{"Type":"Creature"},{"Not":{"Is":{"Target":0}}},{"Not":{"Is":{"Target":1}}}]}}],"effects":[{"PutCounters":{"on":{"Target":0},"counter":"+1/+1"}},{"PutCounters":{"on":{"Target":1},"counter":"+1/+1","count":2}},{"PutCounters":{"on":{"Target":2},"counter":"+1/+1","count":3}}]}}"#,
    "Put a +1/+1 counter on target creature, two +1/+1 counters on another target creature, and three +1/+1 counters on a third target creature.",
    &[
        ("a third target creature", "another target creature"),
        ("a third target", "target"),
        ("a third target creature", "a third target land"),
    ],
    &[
        (r#",{"Not":{"Is":{"Target":1}}}"#, ""),
        (r#""count":3"#, r#""count":2"#),
    ],
)]
#[case::if_the_player_does(
    r#"{"Triggered":{"when":{"DealsDamage":{"source":["This"],"to":"Opponents"}},"effects":[{"Discard":{"who":"Triggering","random":true,"as":"d"}},{"If":{"condition":{"CountOf":{"subject":{"Bound":"d"},"selector":[],"op":"Ge","right":1}},"then":[{"Draw":{"who":"Triggering"}}]}}]}}"#,
    "Whenever ~ deals damage to an opponent, that player discards a card at random. If the player does, they draw a card.",
    &[
        ("If the player does", "If the player can't"),
        ("they draw", "you draw"),
        (" at random", ""),
        ("If the player does, they", "They"),
    ],
    &[
        (r#""op":"Ge","right":1"#, r#""op":"Eq","right":0"#),
    ],
)]
#[case::if_the_player_cannot(
    r#"{"Triggered":{"when":{"DealsDamage":{"source":["This"],"to":"EachPlayer","combat":true}},"effects":[{"Discard":{"who":"Triggering","random":true,"as":"d"}},{"If":{"condition":{"CountOf":{"subject":{"Bound":"d"},"selector":[],"op":"Eq","right":0}},"then":[{"Draw":{}}]}}]}}"#,
    "Whenever ~ deals combat damage to a player, that player discards a card at random. If the player can't, you draw a card.",
    &[
        ("can't", "does"),
        ("you draw", "they draw"),
        ("combat damage", "damage"),
    ],
    &[
        (r#""op":"Eq","right":0"#, r#""op":"Ge","right":1"#),
    ],
)]
#[case::that_player_or_its_controller(
    r#"{"Spell":{"targets":[{"what":{"Either":["Player",{"Object":[{"Type":"Planeswalker"}]}]}}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":3}},{"Discard":{"who":{"OrController":{"Target":0}},"count":2}}]}}"#,
    "~ deals 3 damage to target player or planeswalker. That player or that planeswalker's controller discards two cards.",
    &[
        ("That player or that planeswalker's controller discards", "That player discards"),
        ("planeswalker's controller", "planeswalker's owner"),
        ("discards two", "draws two"),
        ("two cards", "three cards"),
    ],
    &[
        (r#"{"OrController":{"Target":0}}"#, r#"{"ControllerOf":{"Target":0}}"#),
        (r#"{"OrController":{"Target":0}}"#, r#"{"Target":0}"#),
    ],
)]
#[case::creatures_attacking_you(
    r#"{"Spell":{"effects":[{"GainLife":{"amount":{"Times":{"by":3,"of":{"Count":[{"Type":"Creature"},{"AttackingPlayer":"You"}]}}}}}]}}"#,
    "You gain 3 life for each creature attacking you.",
    &[
        ("attacking you", "attacking"),
        ("attacking you", "attacking your opponents"),
        ("attacking you", "attacking you or a planeswalker you control"),
        ("3 life", "2 life"),
        ("creature attacking", "creature blocking"),
    ],
    &[
        (r#"{"AttackingPlayer":"You"}"#, r#"{"AttackingPlayer":"Opponents"}"#),
        (r#"{"AttackingPlayer":"You"}"#, r#""Attacking""#),
    ],
)]
#[case::creatures_attacking_opponents(
    r#"{"Static":{"affected":{"Each":[{"Type":"Creature"},{"AttackingPlayer":"Opponents"}]},"mods":[{"AddKeyword":"DoubleStrike"}]}}"#,
    "Creatures attacking your opponents have double strike.",
    &[
        ("your opponents", "you"),
        ("Creatures attacking", "Creatures you control attacking"),
        ("double strike", "first strike"),
    ],
    &[
        (r#"{"AttackingPlayer":"Opponents"}"#, r#"{"AttackingPlayer":"You"}"#),
    ],
)]
#[case::you_were_dealt(
    r#"{"Triggered":{"when":{"StepBegins":{"step":"End"}},"if":{"Compare":{"left":{"Tallied":{"who":"You","what":"DamageTaken"}},"op":"Ge","right":4}},"effects":[{"Exile":{"what":"This"}}]}}"#,
    "At the beginning of each end step, if you were dealt 4 or more damage this turn, exile ~.",
    &[
        ("were dealt 4 or more damage", "lost 4 or more life"),
        ("4 or more", "3 or more"),
        ("you were", "an opponent was"),
        (" this turn", ""),
        ("or more", "or less"),
    ],
    &[
        (r#""DamageTaken""#, r#""LifeLost""#),
        (r#""right":4"#, r#""right":5"#),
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
