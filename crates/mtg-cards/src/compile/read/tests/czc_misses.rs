//! Goal: what a step did "this way", and the parts of sentences the table of small wordings (`czc_words`) holds, are written
//! toward the printed clause; another verb, player, object, zone, number or stat, "if" for "when" in the clause or in the
//! data, and one word less are refused.
use rstest::rstest;

use super::czb_toward::{Swaps, refused};

#[rstest]
#[case::returns_flipped(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"from":"Battlefield","to":"Graveyard"}},"effects":[{"Move":{"what":"This","to":{"Battlefield":{"under":"You","transformed":true}}}}]}}"#,
    "When this creature dies, return it to the battlefield flipped.",
    &[
        ("flipped", "tapped"),
        (" flipped", ""),
        ("return it", "return that creature"),
        ("dies", "leaves the battlefield"),
    ],
    &[
        (r#","transformed":true"#, ""),
        (r#""under":"You""#, r#""under":"Opponents""#),
        (r#""to":"Graveyard""#, r#""to":"Exile""#),
        (
            r#"{"under":"You","transformed":true}}}}"#,
            r#"{"under":"You"}},"as":"moved"}},{"Flip":{"what":{"Bound":"moved"}}}"#,
        ),
    ],
)]
#[case::that_player_discards(
    r#"{"Activated":{"cost":[{"Mana":"{1}"},"Tap"],"targets":[{"what":"Player"}],"effects":[{"Draw":{"who":{"Target":0}}},{"Discard":{"who":{"Target":0},"as":"discarded"}},{"If":{"condition":{"CountOf":{"subject":{"Bound":"discarded"},"selector":[{"Type":"Artifact"}],"op":"Eq","right":1}},"then":[{"Untap":{"what":"This"}}]}}]}}"#,
    "{1}, {T}: Target player draws a card, then discards a card. If that player discards an artifact card this way, untap this creature.",
    &[
        ("that player discards", "you discard"),
        ("an artifact card this way", "a creature card this way"),
        ("this way", ""),
        ("If that player", "When that player"),
        ("discards an artifact card this way", "reveals an artifact card this way"),
    ],
    &[
        (r#""op":"Eq","right":1"#, r#""op":"Eq","right":2"#),
        (r#"{"Type":"Artifact"}"#, r#"{"Type":"Creature"}"#),
        (r#""op":"Eq","right":1"#, r#""op":"Eq","right":0"#),
    ],
)]
#[case::is_sacrificed(
    r#"{"Spell":{"targets":[{"what":"Player"}],"effects":[{"Sacrifice":{"who":{"Target":0},"filter":[{"Type":"Creature"}],"as":"sacrificed"}},{"If":{"condition":{"Matches":{"subject":{"Bound":"sacrificed"},"selector":[{"Subtype":"Goblin"}]}},"then":[{"CreateToken":{"who":{"Target":0},"token":{"Custom":{"name":"Goblin Rogue","colors":["Black"],"types":["Creature"],"subtypes":["Goblin","Rogue"],"power":1,"toughness":1}},"count":2,"as":"tokens"}},{"Continuous":{"affected":{"Each":[{"Is":{"Bound":"tokens"}}]},"mods":[{"AddKeyword":"Haste"}],"duration":"UntilEndOfTurn"}}]}}]}}"#,
    "Target player sacrifices a creature of their choice. If a Goblin is sacrificed this way, that player creates two 1/1 black Goblin Rogue creature tokens, and those tokens gain haste until end of turn.",
    &[
        ("is sacrificed this way", "is destroyed this way"),
        ("a Goblin is", "a Zombie is"),
        ("If a Goblin", "If no Goblin"),
        ("sacrificed this way", "sacrificed this turn"),
    ],
    &[
        (r#""selector":[{"Subtype":"Goblin"}]"#, r#""selector":[{"Subtype":"Zombie"}]"#),
        (r#""selector":[{"Subtype":"Goblin"}]"#, r#""selector":[]"#),
    ],
)]
#[case::put_onto_the_battlefield(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"effects":[{"Draw":{}},{"Choose":{"from":{"Each":[{"Type":"Land"},{"In":"Hand"},{"OwnedBy":"You"}]},"count":{"min":0,"max":1},"as":"picked"}},{"Move":{"what":{"Bound":"picked"},"to":{"Battlefield":{}},"as":"moved2"}},{"If":{"condition":{"CountOf":{"subject":{"Bound":"moved2"},"selector":[{"Subtype":"Cave"}],"op":"Ge","right":1}},"then":[{"GainLife":{"amount":4}}]}}]}}"#,
    "When this enchantment enters, draw a card, then you may put a land card from your hand onto the battlefield. If you put a Cave onto the battlefield this way, you gain 4 life.",
    &[
        ("a Cave onto the battlefield", "a Cave into your hand"),
        ("a Cave onto the battlefield", "two or more Caves onto the battlefield"),
        ("If you put", "If that player puts"),
        (" this way", ""),
    ],
    &[
        (r#"{"Battlefield":{}}"#, r#""Hand""#),
        (r#"{"Subtype":"Cave"}"#, r#"{"Subtype":"Desert"}"#),
        (r#""op":"Ge","right":1"#, r#""op":"Ge","right":2"#),
    ],
)]
#[case::when_exiled(
    r#"{"Activated":{"cost":[{"Mana":"{2}{R}"},"Tap"],"effects":[{"ExileTop":{"as":"exiled"}},{"Rule":{"rule":{"MayCast":{"from":"Exile","only":{"Bound":"exiled"},"play":true}},"duration":"UntilEndOfTurn"}},{"If":{"condition":{"CountOf":{"subject":{"Bound":"exiled"},"selector":[{"Not":{"Type":"Land"}}],"op":"Ge","right":1}},"then":[{"Bind":{"what":{"Bound":"exiled"},"as":"when2"}},{"Reflexive":{"targets":[{"what":"AnyTarget"}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":{"Stat":{"of":{"Bound":"when2"},"stat":"ManaValue"}}}}]}}]}}]}}"#,
    "{2}{R}, {T}: Exile the top card of your library. You may play that card this turn. When you exile a nonland card this way, this creature deals damage equal to the exiled card's mana value to any target.",
    &[
        ("When you exile", "If you exile"),
        ("a nonland card this way", "a land card this way"),
        ("exile a nonland", "discard a nonland"),
        ("any target", "target creature"),
        (" this way", ""),
    ],
    &[
        (r#"{"Not":{"Type":"Land"}}"#, r#"{"Type":"Land"}"#),
        (r#""op":"Ge","right":1"#, r#""op":"Ge","right":2"#),
        (r#""op":"Ge","right":1"#, r#""op":"Eq","right":0"#),
    ],
)]
#[case::when_discarded_then_drawn(
    r#"{"Spell":{"effects":[{"Discard":{"as":"discarded"}},{"Draw":{}},{"If":{"condition":{"CountOf":{"subject":{"Bound":"discarded"},"selector":[{"AnyOf":[{"Type":"Instant"},{"Type":"Sorcery"}]}],"op":"Ge","right":1}},"then":[{"Bind":{"what":{"Bound":"discarded"},"as":"when2"}},{"Reflexive":{"targets":[{"what":{"Object":[{"AnyOf":[{"Type":"Creature"},{"Type":"Planeswalker"}]},{"Not":{"ControlledBy":"You"}}]}}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":{"Stat":{"of":{"Bound":"when2"},"stat":"ManaValue"}}}}]}}]}}]}}"#,
    "Discard a card, then draw a card. When you discard an instant or sorcery card this way, this spell deals damage equal to that card's mana value to target creature or planeswalker you don't control.",
    &[
        ("When you discard", "When you draw"),
        ("When you discard", "Whenever an opponent discards"),
        ("instant or sorcery", "creature"),
    ],
    &[
        (r#"{"AnyOf":[{"Type":"Instant"},{"Type":"Sorcery"}]}"#, r#"{"Type":"Creature"}"#),
        (r#""op":"Ge","right":1"#, r#""op":"Lt","right":1"#),
    ],
)]
#[case::is_put_into_exile(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"targets":[{"what":{"Object":[{"Type":"Creature"},{"In":"Graveyard"}]},"bounds":{"min":0,"max":1}}],"effects":[{"Exile":{"what":{"Target":0},"as":"exiled"}},{"If":{"condition":{"CountOf":{"subject":{"Bound":"exiled"},"selector":[{"In":"Exile"}],"op":"Ge","right":1}},"then":[{"LookAtTop":{"count":3,"as":"top2"}},{"Choose":{"from":{"Bound":"top2"},"as":"kept3","rest_as":"rest4"}},{"Move":{"what":{"Bound":"kept3"},"to":"Hand"}},{"Move":{"what":{"Bound":"rest4"},"to":"Graveyard"}}]}}]}}"#,
    "When this creature enters, exile up to one target creature card from a graveyard. If a card is put into exile this way, look at the top three cards of your library, then put one of those cards into your hand and the rest into your graveyard.",
    &[
        ("put into exile this way", "put into your hand this way"),
        ("If a card", "If two or more cards"),
        ("is put into exile this way", "is discarded this way"),
    ],
    &[
        (r#""op":"Ge","right":1"#, r#""op":"Ge","right":2"#),
        (r#"{"In":"Exile"}"#, r#"{"In":"Graveyard"}"#),
    ],
)]
#[case::none_were_revealed(
    r#"{"Spell":{"effects":[{"LookAtTop":{"who":"EachPlayer","as":"top"}},{"Reveal":{"what":{"Bound":"top"}}},{"CreateToken":{"token":{"CopyOf":{"of":{"Each":[{"Type":"Creature"},{"Is":{"Bound":"top"}},{"In":"Library"}]},"except":[{"SetPT":{"power":1,"toughness":1}},{"AddSubtype":"Spirit"},{"AddKeyword":"Flying"}]}}}},{"If":{"condition":{"CountOf":{"subject":{"Bound":"top"},"selector":[{"Type":"Creature"}],"op":"Eq","right":0}},"then":[{"Move":{"what":"This","to":"Hand"}}]}}]}}"#,
    "Each player reveals the top card of their library. For each creature card revealed this way, create a token that's a copy of that card, except it's 1/1, it's a Spirit in addition to its other types, and it has flying. If no creature cards were revealed this way, return this spell to its owner's hand.",
    &[
        ("If no creature cards were", "If a creature card was"),
        ("were revealed this way", "were milled this way"),
        ("no creature cards", "no land cards"),
    ],
    &[
        (r#""op":"Eq","right":0"#, r#""op":"Ge","right":1"#),
        (r#""op":"Eq","right":0"#, r#""op":"Eq","right":1"#),
    ],
)]
#[case::was_destroyed(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"targets":[{"what":{"PerPlayer":{"players":"EachPlayer","what":[{"Type":"Creature"}]}},"bounds":{"min":0,"max":1}}],"effects":[{"Destroy":{"what":{"Target":0}}},{"If":{"condition":{"Compare":{"left":{"Destroyed":[{"Type":"Creature"},{"ControlledBy":"You"}]},"op":"Ge","right":1}},"then":[{"PutCounters":{"on":"This","counter":"+1/+1","count":2}}]}}]}}"#,
    "When this Vehicle enters, for each player, destroy up to one target creature that player controls. If a creature you controlled was destroyed this way, put two +1/+1 counters on this Vehicle.",
    &[
        ("you controlled", "an opponent controlled"),
        ("a creature you controlled was destroyed", "a creature you controlled was sacrificed"),
    ],
    &[
        (r#"{"ControlledBy":"You"}"#, r#"{"ControlledBy":"Opponents"}"#),
        (r#""op":"Ge","right":1"#, r#""op":"Eq","right":0"#),
    ],
)]
#[case::the_greatest_of_each(
    r#"{"Activated":{"cost":[{"Mana":"{4}"},"Tap","SacrificeSelf"],"effects":[{"RepeatEach":{"over":{"PlayersWhere":{"who":"Opponents","test":{"Compare":{"left":{"Tallied":{"who":"You","what":"LifeLost"}},"op":"Ge","right":1}}}},"as":"player","effects":[{"Choose":{"who":{"Bound":"player"},"from":{"Each":[{"Type":"Creature"},{"ControlledBy":{"Bound":"player"}},{"GreatestAmong":{"stat":"Power","group":[{"Type":"Creature"},{"ControlledBy":{"Bound":"player"}}]}}]},"as":"card"}},{"Bind":{"what":{"Bound":"card"},"as":"picks","adds":true}},{"Reveal":{"what":{"Bound":"card"}}}]}},{"Sacrifice":{"who":"EachPlayer","filter":[{"Is":{"Bound":"picks"}}],"count":{"Count":[{"Is":{"Bound":"picks"}}]}}}]}}"#,
    "{4}, {T}, Sacrifice this creature: Each opponent who lost life this turn sacrifices a creature with the greatest power among creatures they control.",
    &[
        ("greatest power", "least power"),
        ("greatest power", "greatest toughness"),
        ("Each opponent who", "Each player who"),
        ("creatures they control", "creatures you control"),
    ],
    &[
        (r#""stat":"Power""#, r#""stat":"Toughness""#),
        (r#""who":{"Bound":"player"}"#, r#""who":"You""#),
        (r#""adds":true"#, r#""adds":false"#),
    ],
)]
#[case::as_long_as_exiled(
    r#"{"Spell":{"targets":[{"what":"Opponent"}],"effects":[{"Search":{"of":{"Target":0},"filter":[],"as":"found"}},{"ExileHidden":{"what":{"Bound":"found"},"sealed":true,"as":"exiled2"}},{"Shuffle":{"who":{"Target":0}}},{"Rule":{"rule":{"MayCast":{"from":"Exile","only":{"Bound":"exiled2"},"play":true}},"duration":"Forever"}},{"Rule":{"rule":{"LookAtExiled":{"what":[{"In":"Exile"}],"only":{"Bound":"exiled2"}}},"duration":"Forever"}}]}}"#,
    "Search target opponent's library for a card and exile it face down. Then that player shuffles. You may play that card for as long as it remains exiled.",
    &[
        ("for as long as it remains exiled", "this turn"),
        ("You may play", "That player may play"),
        ("face down", "face up"),
    ],
    &[
        (r#""duration":"Forever""#, r#""duration":"UntilEndOfTurn""#),
        (r#""play":true"#, r#""play":false"#),
    ],
)]
#[case::no_more_than_the_other(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"targets":[{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"You"}]}},{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"Opponents"},{"Test":{"left":{"Stat":{"of":"Candidate","stat":"Power"}},"op":"Le","right":{"Stat":{"of":{"Target":0},"stat":"Power"}}}}]}}],"effects":[{"May":{"effects":[{"ExchangeControl":{"what":[{"Target":0},{"Target":1}],"duration":"Forever"}}]}}]}}"#,
    "When this creature enters, you may exchange control of target creature you control and target creature with power less than or equal to that creature's power an opponent controls.",
    &[
        ("less than or equal to", "greater than or equal to"),
        ("with power less", "with toughness less"),
        ("that creature's power an", "its power an"),
    ],
    &[
        (r#""op":"Le""#, r#""op":"Ge""#),
        (r#""op":"Le""#, r#""op":"Lt""#),
        (r#""of":{"Target":0},"stat":"Power""#, r#""of":{"Target":0},"stat":"Toughness""#),
    ],
)]
#[case::up_to_that_many(
    r#"{"Triggered":{"when":{"DealsDamage":{"source":["This"],"to":"EachPlayer","combat":true}},"targets":[{"what":{"Object":[{"OwnedBy":"Triggering"},{"In":"Graveyard"}]},"bounds":{"min":0,"max":"Triggering"}}],"effects":[{"Exile":{"what":{"Target":0},"as":"exiled"}},{"PutCounters":{"on":"This","counter":"+1/+1","count":{"Count":[{"Is":{"Bound":"exiled"}},{"AnyOf":[{"In":"Battlefield"},{"In":"Hand"},{"In":"Library"},{"In":"Graveyard"},{"In":"Exile"},{"In":"Stack"}]},{"Type":"Creature"}]}}},{"GainLife":{"amount":{"Count":[{"Is":{"Bound":"exiled"}},{"AnyOf":[{"In":"Battlefield"},{"In":"Hand"},{"In":"Library"},{"In":"Graveyard"},{"In":"Exile"},{"In":"Stack"}]},{"Not":{"Type":"Creature"}}]}}}]}}"#,
    "Whenever this creature deals combat damage to a player, exile up to that many target cards from their graveyard. Put a +1/+1 counter on this creature for each creature card exiled this way. You gain 1 life for each noncreature card exiled this way.",
    &[
        ("up to that many", "that many"),
        ("up to that many", "up to two"),
        ("their graveyard", "your graveyard"),
    ],
    &[
        (r#""max":"Triggering""#, r#""max":2"#),
        (r#""min":0,"max":"Triggering""#, r#""min":"Triggering","max":"Triggering""#),
    ],
)]
#[case::the_top_card_shown(
    r#"{"Triggered":{"when":{"StepBegins":{"step":"End","whose":"You"}},"effects":[{"May":{"effects":[{"LookAtTop":{"as":"top"}},{"Reveal":{"what":{"Bound":"top"}}},{"Move":{"what":{"Each":[{"In":"Library"},{"Is":{"Bound":"top"}}]},"to":{"Library":{"place":"Top"}},"as":"moved4"}},{"LoseLife":{"who":"Opponents","amount":{"Stat":{"of":{"Bound":"moved4"},"stat":"ManaValue"}}}}]}}]}}"#,
    "At the beginning of your end step, you may reveal the top card of your library. If you do, each opponent loses life equal to that card's mana value.",
    &[
        ("that card's mana value", "that card's power"),
        ("the top card", "the top two cards"),
        ("each opponent", "each player"),
    ],
    &[
        (r#""place":"Top""#, r#""place":"Bottom""#),
        (r#""place":"Top""#, r#""place":"Shuffled""#),
    ],
)]
#[case::of_each_library(
    r#"{"Triggered":{"when":{"Attacks":{"what":["This"]}},"effects":[{"ExileTop":{"who":"EachPlayer","as":"exiled"}},{"PutCounters":{"on":{"Bound":"exiled"},"counter":{"Other":"fetch"}}},{"PutCounters":{"on":"This","counter":"+1/+1","count":{"Count":[{"In":"Exile"},{"Is":{"Bound":"exiled"}},{"Not":{"Type":"Creature"}}]}}}]}}"#,
    "Whenever this creature attacks, exile the top card of each player's library and put a fetch counter on each of them. Put a +1/+1 counter on this creature for each noncreature card exiled this way.",
    &[
        ("each player's library", "your library"),
        ("each player's library", "each opponent's library"),
        ("a fetch counter", "a time counter"),
    ],
    &[
        (r#"{"ExileTop":{"who":"EachPlayer""#, r#"{"ExileTop":{"who":"Opponents""#),
        (r#""on":{"Bound":"exiled"}"#, r#""on":"This""#),
    ],
)]
#[case::grim_reminder(
    r#"{"Spell":{"effects":[{"Search":{"filter":[{"Not":{"Type":"Land"}}],"reveal":true,"as":"card"}},{"LoseLife":{"who":{"PlayersWhere":{"who":"Opponents","test":{"Compare":{"left":{"Tally":{"event":"SpellCast","who":"You","filter":[{"SharesName":{"Bound":"card"}}]}},"op":"Ge","right":1}}}},"amount":6}},{"Shuffle":{}}]}}"#,
    "Search your library for a nonland card and reveal it. Each opponent who cast a spell this turn with the same name as that card loses 6 life. Then shuffle.",
    &[
        ("Each opponent who", "Each player who"),
        ("cast a spell this turn", "drew a card this turn"),
        ("the same name", "the same mana value"),
        ("nonland card", "land card"),
    ],
    &[
        (r#""who":"Opponents""#, r#""who":"EachPlayer""#),
        (r#""op":"Ge","right":1"#, r#""op":"Ge","right":2"#),
        (r#""op":"Ge","right":1"#, r#""op":"Eq","right":0"#),
        (r#""event":"SpellCast""#, r#""event":"CardDrawn""#),
    ],
)]
#[case::dread_summons(
    r#"{"Spell":{"effects":[{"Mill":{"who":"EachPlayer","count":"X","as":"milled"}},{"CreateToken":{"token":{"Custom":{"name":"Zombie","colors":["Black"],"types":["Creature"],"subtypes":["Zombie"],"power":2,"toughness":2}},"count":{"Count":[{"Is":{"Bound":"milled"}},{"AnyOf":[{"In":"Battlefield"},{"In":"Hand"},{"In":"Library"},{"In":"Graveyard"},{"In":"Exile"},{"In":"Stack"}]},{"Type":"Creature"},{"In":"Graveyard"}]},"tapped":true}}]}}"#,
    "Each player mills X cards. For each creature card put into a graveyard this way, you create a tapped 2/2 black Zombie creature token.",
    &[
        ("creature card put into a graveyard", "land card put into a graveyard"),
        ("put into a graveyard this way", "put into exile this way"),
        ("Each player mills", "Each opponent mills"),
        ("tapped 2/2", "2/2"),
    ],
    &[
        (r#"{"Type":"Creature"},{"In":"Graveyard"}"#, r#"{"Type":"Land"},{"In":"Graveyard"}"#),
        (r#"{"Type":"Creature"},{"In":"Graveyard"}"#, r#"{"Type":"Creature"},{"In":"Exile"}"#),
    ],
)]
#[case::food_chain(
    r#"{"Activated":{"cost":[{"ExilePermanents":{"filter":[{"Type":"Creature"}]}}],"effects":[{"AddMana":{"mana":{"AnyColor":{"Sum":[1,{"Stat":{"of":"Paid","stat":"ManaValue"}}]}},"only":[{"Spell":{"types":["Creature"]}}]}}]}}"#,
    "Exile a creature you control: Add X mana of any one color, where X is 1 plus the exiled creature's mana value. Spend this mana only to cast creature spells.",
    &[
        ("1 plus", "2 plus"),
        ("mana value", "power"),
        ("creature spells", "artifact spells"),
        ("X is 1 plus the", "X is the"),
    ],
    &[
        (r#"{"Sum":[1,"#, r#"{"Sum":[2,"#),
        (r#""stat":"ManaValue""#, r#""stat":"Power""#),
        (r#"{"types":["Creature"]}"#, r#"{"types":["Artifact"]}"#),
    ],
)]
#[case::imposing_grandeur(
    r#"{"Spell":{"effects":[{"RepeatEach":{"over":"EachPlayer","as":"player","effects":[{"May":{"who":{"Bound":"player"},"effects":[{"Discard":{"who":{"Bound":"player"},"count":{"Count":[{"In":"Hand"},{"OwnedBy":{"Bound":"player"}}]}}},{"Draw":{"who":{"Bound":"player"},"count":{"Greatest":{"of":["Commander",{"OwnedBy":{"Bound":"player"}},{"AnyOf":[{"In":"Battlefield"},{"In":"Command"}]}],"stat":"ManaValue"}}}}]}}]}}]}}"#,
    "Each player may discard their hand and draw cards equal to the greatest mana value of a commander they own on the battlefield or in the command zone.",
    &[
        ("greatest mana value", "total mana value"),
        ("they own", "they control"),
        ("or in the command zone", "or in exile"),
        ("may discard", "discards"),
    ],
    &[
        (r#"{"In":"Command"}"#, r#"{"In":"Exile"}"#),
        (r#""stat":"ManaValue""#, r#""stat":"Power""#),
        (r#""Greatest""#, r#""Total""#),
    ],
)]
#[case::rushed_rebirth(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Bind":{"what":{"Target":0},"as":"creature"}},{"DelayedTrigger":{"when":{"ZoneChange":{"what":[{"Is":{"Bound":"creature"}}],"from":"Battlefield","to":"Graveyard"}},"this_turn":true,"effects":[{"Search":{"filter":[{"Type":"Creature"},{"Compare":{"stat":"ManaValue","op":"Lt","to":{"Stat":{"of":{"Bound":"creature"},"stat":"ManaValue"}}}}],"as":"found"}},{"Move":{"what":{"Bound":"found"},"to":{"Battlefield":{"tapped":true}}}},{"Shuffle":{}}]}}]}}"#,
    "Choose target creature. When that creature dies this turn, search your library for a creature card with lesser mana value, put it onto the battlefield tapped, then shuffle.",
    &[
        ("lesser mana value", "greater mana value"),
        ("lesser mana value", "lesser power"),
        ("When that creature dies", "When a creature dies"),
    ],
    &[
        (r#""op":"Lt""#, r#""op":"Le""#),
        (r#""op":"Lt""#, r#""op":"Gt""#),
        (r#""stat":"ManaValue","op""#, r#""stat":"Power","op""#),
    ],
)]
#[case::talaras_bane(
    r#"{"Spell":{"targets":[{"what":"Opponent"}],"effects":[{"Reveal":{"what":{"Each":[{"In":"Hand"},{"OwnedBy":{"Target":0}}]}}},{"Choose":{"from":{"Each":[{"In":"Hand"},{"OwnedBy":{"Target":0}},{"Type":"Creature"},{"AnyOf":[{"Color":"Green"},{"Color":"White"}]}]},"as":"chosen"}},{"GainLife":{"amount":{"Stat":{"of":{"Bound":"chosen"},"stat":"Toughness"}}}},{"Discard":{"who":{"Target":0},"filter":[{"Is":{"Bound":"chosen"}}]}}]}}"#,
    "Target opponent reveals their hand. You choose a green or white creature card from it. You gain life equal to that creature card's toughness, then that player discards that card.",
    &[
        ("card's toughness", "card's power"),
        ("You gain life", "You lose life"),
        ("then that player discards", "then you discard"),
    ],
    &[
        (r#""stat":"Toughness""#, r#""stat":"Power""#),
    ],
)]
#[case::goblin_tinkerer(
    r#"{"Activated":{"cost":[{"Mana":"{R}"},"Tap"],"targets":[{"what":{"Object":[{"Type":"Artifact"}]}}],"effects":[{"Destroy":{"what":{"Target":0}}},{"DealDamage":{"source":{"Target":0},"to":"This","amount":{"Stat":{"of":{"Target":0},"stat":"ManaValue"}}}}]}}"#,
    "{R}, {T}: Destroy target artifact. That artifact deals damage equal to its mana value to this creature.",
    &[
        ("mana value to this creature", "mana value to you"),
        ("equal to its mana value", "equal to its power"),
        ("That artifact deals", "This creature deals"),
    ],
    &[
        (r#""stat":"ManaValue""#, r#""stat":"Power""#),
        (r#""source":{"Target":0}"#, r#""source":"This""#),
    ],
)]
#[case::wojek_investigator(
    r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep","whose":"You"}},"effects":[{"CreateToken":{"token":{"Named":"clue"},"count":{"Players":{"PlayersWhere":{"who":"Opponents","test":{"Compare":{"left":{"Count":[{"In":"Hand"},{"OwnedBy":"You"}]},"op":"Gt","right":{"Count":[{"In":"Hand"},{"OwnedBy":"Asker"}]}}}}}}}},{"Performed":{"action":"Investigated","times":{"Players":{"PlayersWhere":{"who":"Opponents","test":{"Compare":{"left":{"Count":[{"In":"Hand"},{"OwnedBy":"You"}]},"op":"Gt","right":{"Count":[{"In":"Hand"},{"OwnedBy":"Asker"}]}}}}}}}}]}}"#,
    "At the beginning of your upkeep, investigate once for each opponent who has more cards in hand than you.",
    &[
        ("more cards in hand", "fewer cards in hand"),
        ("each opponent who", "each player who"),
        ("than you", "than that player"),
    ],
    &[
        (r#""op":"Gt""#, r#""op":"Lt""#),
        (r#""op":"Gt""#, r#""op":"Ge""#),
        (r#""who":"Opponents""#, r#""who":"EachPlayer""#),
        (
            r#""action":"Investigated","times":{"Players":{"PlayersWhere":{"who":"Opponents""#,
            r#""action":"Investigated","times":{"Players":{"PlayersWhere":{"who":"EachPlayer""#,
        ),
        (r#""action":"Investigated""#, r#""action":"Discovered""#),
    ],
)]
#[case::discerning_taste(
    r#"{"Spell":{"effects":[{"LookAtTop":{"count":4,"as":"top"}},{"Choose":{"from":{"Bound":"top"},"as":"kept","rest_as":"rest"}},{"Move":{"what":{"Bound":"kept"},"to":"Hand"}},{"Move":{"what":{"Bound":"rest"},"to":"Graveyard","as":"graved"}},{"GainLife":{"amount":{"Greatest":{"of":[{"Is":{"Bound":"graved"}},{"Type":"Creature"},{"In":"Graveyard"}],"stat":"Power"}}}}]}}"#,
    "Look at the top four cards of your library. Put one of them into your hand and the rest into your graveyard. You gain life equal to the greatest power among creature cards put into your graveyard this way.",
    &[
        ("greatest power", "total power"),
        ("greatest power", "greatest toughness"),
        ("among creature cards", "among cards"),
        ("your graveyard this way", "exile this way"),
    ],
    &[
        (r#""Greatest""#, r#""Total""#),
        (r#""stat":"Power""#, r#""stat":"Toughness""#),
        (r#"{"In":"Graveyard"}]"#, r#"{"In":"Exile"}]"#),
    ],
)]
#[case::mimeofacture(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"ControlledBy":"Opponents"}]}}],"effects":[{"Search":{"of":{"ControllerOf":{"Target":0}},"filter":[{"SharesName":{"Target":0}}],"as":"found"}},{"Move":{"what":{"Bound":"found"},"to":{"Battlefield":{"under":"You"}}}},{"Shuffle":{"who":{"ControllerOf":{"Target":0}}}}]}}"#,
    "Choose target permanent an opponent controls. Search that player's library for a card with the same name and put it onto the battlefield under your control. Then that player shuffles.",
    &[
        ("the same name", "the same mana value"),
        ("that player's library", "your library"),
        ("under your control", "under that player's control"),
    ],
    &[
        (r#"{"SharesName":{"Target":0}}"#, r#"{"SharesColor":{"Target":0}}"#),
        (r#"{"Search":{"of":{"ControllerOf":{"Target":0}},"#, r#"{"Search":{"#),
    ],
)]
fn near_misses_are_refused(
    #[case] data: &str,
    #[case] clause: &str,
    #[case] words: Swaps<'_>,
    #[case] rules: Swaps<'_>,
) {
    refused(data, clause, words, rules);
}
