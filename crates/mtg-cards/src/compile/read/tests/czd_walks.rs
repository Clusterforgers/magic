//! Goal: the walks of the `czd` modules are written toward the printed clause: a target chosen before a die is rolled, a
//! later row that counts "those tokens", what an event later this turn names, tokens kept in mind, tokens of a counted
//! size and as many cards as were sacrificed; another number, player, object, time or row, and one word less, are refused
//! in the clause and in the data.
use rstest::rstest;

use super::czb_toward::{Swaps, refused};

#[rstest]
#[case::chosen_before_the_roll(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"targets":[{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"Opponents"}]}}],"effects":[{"RollDice":{"sides":20,"results":[{"from":1,"to":9,"effects":[{"Tap":{"what":{"Target":0}}}]},{"from":10,"to":20,"effects":[{"Destroy":{"what":{"Target":0}}}]}]}}]}}"#,
    "When this creature enters, choose target creature an opponent controls, then roll a d20.\n1\u{2014}9 | Tap that creature.\n10\u{2014}20 | Destroy that creature.",
    &[
        ("an opponent controls", "you control"),
        ("target creature", "target permanent"),
        ("roll a d20", "roll a d10"),
        ("Tap that creature", "Untap that creature"),
        ("10\u{2014}20", "11\u{2014}20"),
        ("Destroy that creature", "Destroy this creature"),
    ],
    &[
        (r#""to":9"#, r#""to":10"#),
        (r#""ControlledBy":"Opponents""#, r#""ControlledBy":"You""#),
        (r#""sides":20"#, r#""sides":12"#),
        (r#"{"Tap":"#, r#"{"Untap":"#),
    ],
)]
#[case::rows_of_two_sentences(
    r#"{"Activated":{"cost":["Tap","SacrificeSelf"],"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"RollDice":{"sides":20,"results":[{"from":1,"to":9,"effects":[{"DealDamage":{"to":{"Target":0},"amount":5}}]},{"from":10,"to":20,"effects":[{"DealDamage":{"to":{"Target":0},"amount":5}},{"CreateToken":{"token":{"Named":"treasure"}}}]}]}}]}}"#,
    "{T}, Sacrifice this artifact: Choose target creature, then roll a d20.\n1\u{2014}9 | This artifact deals 5 damage to that creature.\n10\u{2014}20 | This artifact deals 5 damage to that creature. Create a Treasure token.",
    &[
        (" Create a Treasure token.", ""),
        ("Create a Treasure token", "Create two Treasure tokens"),
        ("Create a Treasure token", "Draw a card"),
        ("that creature.\n10", "that creature. Create a Treasure token.\n10"),
        ("10\u{2014}20", "10\u{2014}19"),
    ],
    &[
        (r#",{"CreateToken":{"token":{"Named":"treasure"}}}"#, ""),
        (r#"{"Named":"treasure"}"#, r#"{"Named":"food"}"#),
        (r#""from":10"#, r#""from":11"#),
    ],
)]
#[case::those_tokens_in_a_later_row(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"effects":[{"RollDice":{"sides":20,"results":[{"from":1,"to":9,"effects":[{"CreateToken":{"token":{"Custom":{"name":"Goblin","colors":["Red"],"types":["Creature"],"subtypes":["Goblin"],"power":1,"toughness":1}}}}]},{"from":10,"to":20,"effects":[{"CreateToken":{"token":{"Custom":{"name":"Goblin","colors":["Red"],"types":["Creature"],"subtypes":["Goblin"],"power":1,"toughness":1}},"count":2}}]}]}}]}}"#,
    "When this creature enters, roll a d20.\n1\u{2014}9 | Create a 1/1 red Goblin creature token.\n10\u{2014}20 | Create two of those tokens.",
    &[
        ("two of those tokens", "three of those tokens"),
        ("a 1/1 red", "a 2/2 red"),
        ("two of those tokens", "two Treasure tokens"),
        ("1\u{2014}9", "2\u{2014}9"),
    ],
    &[
        (r#""count":2"#, r#""count":3"#),
        (r#""power":1,"toughness":1}},"count""#, r#""power":2,"toughness":1}},"count""#),
        (r#""colors":["Red"],"types":["Creature"],"subtypes":["Goblin"],"power":1,"toughness":1}},"count""#, r#""colors":["Blue"],"types":["Creature"],"subtypes":["Goblin"],"power":1,"toughness":1}},"count""#),
    ],
)]
#[case::an_event_later_this_turn(
    r#"{"Spell":{"effects":[{"Untap":{"what":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]}}},{"DelayedTrigger":{"when":{"Blocks":{"what":[{"Type":"Creature"}]}},"once":false,"this_turn":true,"effects":[{"Continuous":{"affected":"Dealer","mods":[{"ModifyPT":{"power":0,"toughness":1}}],"duration":"UntilEndOfTurn"}}]}}]}}"#,
    "Untap all creatures you control. Whenever a creature blocks this turn, it gets +0/+1 until end of turn.",
    &[
        ("Whenever a creature blocks", "When a creature blocks"),
        ("blocks this turn", "attacks this turn"),
        ("blocks this turn", "blocks"),
        ("+0/+1", "+1/+0"),
        ("Untap", "Tap"),
    ],
    &[
        (r#""once":false,"#, ""),
        (r#""this_turn":true,"#, ""),
        (r#""toughness":1"#, r#""toughness":2"#),
        (r#"{"Blocks":"#, r#"{"Attacks":"#),
    ],
)]
#[case::tokens_kept_in_mind(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"targets":[{"what":{"Object":[{"Type":"Creature"},{"Not":"Token"}]}}],"effects":[{"CreateToken":{"token":{"CopyOf":{"of":{"Target":0}}},"as":"copy"}},{"Remember":{"what":{"Bound":"copy"},"slot":"tokens"}}]}}"#,
    "When this enchantment enters, create a token that's a copy of target nontoken creature.",
    &[
        ("nontoken creature", "creature"),
        ("target nontoken", "a nontoken"),
        ("a token that's a copy", "two tokens that are copies"),
    ],
    &[
        (r#""slot":"tokens""#, r#""slot":"other""#),
        (r#"{"Bound":"copy"},"slot""#, r#""This","slot""#),
        (r#"{"Not":"Token"}"#, r#""Token""#),
    ],
)]
#[case::a_token_of_a_counted_size(
    r#"{"Triggered":{"when":{"SpellCast":{"what":[{"Not":{"Type":"Creature"}}],"by":"You"}},"effects":[{"CreateToken":{"token":{"Sized":{"size":{"Stat":{"of":"Triggering","stat":"ManaSpent"}},"token":{"name":"Dragon Illusion","colors":["Red"],"types":["Creature"],"subtypes":["Dragon","Illusion"],"abilities":[{"Keyword":"Flying"},{"Keyword":"Haste"}]}}},"as":"token"}},{"DelayedTrigger":{"when":{"StepBegins":{"step":"End"}},"effects":[{"Exile":{"what":{"Bound":"token"}}}]}}]}}"#,
    "Whenever you cast a noncreature spell, create an X/X red Dragon Illusion creature token with flying and haste, where X is the amount of mana spent to cast that spell. Exile that token at the beginning of the next end step.",
    &[
        ("an X/X red", "an X/1 red"),
        ("an X/X red", "a 1/1 red"),
        ("an X/X red", "an X/X blue"),
        ("flying and haste", "flying"),
        ("the amount of mana spent to cast that spell", "that spell's power"),
        (", where X is the amount of mana spent to cast that spell", ""),
        ("Exile that token", "Exile that spell"),
    ],
    &[
        (r#""stat":"ManaSpent"}}"#, r#""stat":"ManaSpent"}},"toughness":1"#),
        (r#""stat":"ManaSpent""#, r#""stat":"Power""#),
        (r#"{"Stat":{"of":"Triggering","stat":"ManaSpent"}}"#, r#""X""#),
        (r#"{"CreateToken":{"#, r#"{"CreateToken":{"who":"Opponents","#),
        (r#"["Red"]"#, r#"["Blue"]"#),
        (r#"{"Bound":"token"}"#, r#""This""#),
    ],
)]
#[case::a_token_with_one_counted_side(
    r#"{"Triggered":{"when":{"StepBegins":{"step":"BeginCombat","whose":"You"}},"effects":[{"CreateToken":{"token":{"Sized":{"size":{"Counters":{"on":"This","counter":{"Other":"oil"}}},"toughness":1,"token":{"name":"Horror","colors":["Red"],"types":["Creature"],"subtypes":["Horror"]}}}}}]}}"#,
    "At the beginning of combat on your turn, create an X/1 red Horror creature token, where X is the number of oil counters on this artifact.",
    &[
        ("an X/1", "an X/X"),
        ("an X/1", "an X/2"),
        ("oil counters", "charge counters"),
        ("on this artifact", "on that creature"),
    ],
    &[
        (r#""toughness":1,"#, ""),
        (r#""toughness":1,"#, r#""toughness":2,"#),
        (r#"{"Other":"oil"}"#, r#"{"Other":"charge"}"#),
    ],
)]
#[case::a_token_of_two_counted_sides(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"},{"OwnedBy":"You"},{"In":"Graveyard"}]}}],"effects":[{"Exile":{"what":{"Target":0},"as":"exiled"}},{"CreateToken":{"token":{"Sized":{"size":{"Stat":{"of":{"Bound":"exiled"},"stat":"Power"}},"toughness":{"Stat":{"of":{"Bound":"exiled"},"stat":"Toughness"}},"token":{"name":"Zombie","colors":["Black"],"types":["Creature"],"subtypes":["Zombie"]}}}}}]}}"#,
    "Exile target creature card from your graveyard. Create a black Zombie creature token. Its power is equal to that card's power and its toughness is equal to that card's toughness.",
    &[
        ("Its power is equal to that card's power", "Its power is equal to that card's toughness"),
        ("its toughness is equal to that card's toughness", "its toughness is equal to that card's power"),
        (" and its toughness is equal to that card's toughness", ""),
        ("a black Zombie", "a 1/1 black Zombie"),
        ("a black Zombie", "two black Zombie"),
    ],
    &[
        (r#""stat":"Power""#, r#""stat":"Toughness""#),
        (r#""stat":"Toughness""#, r#""stat":"Power""#),
        (r#","toughness":{"Stat":{"of":{"Bound":"exiled"},"stat":"Toughness"}}"#, ""),
    ],
)]
#[case::a_target_named_within_a_row(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"},"Untapped",{"ControlledBy":"You"}]}}],"effects":[{"Tap":{"what":{"Target":0}}},{"AddMana":{"mana":{"Fixed":["Colorless"]},"times":{"Stat":{"of":{"Target":0},"stat":"ManaValue"}}}}]}}"#,
    "Tap target untapped creature you control. If you do, add an amount of {C} equal to that creature's mana value.",
    &[
        ("target untapped", "target"),
        ("you control", "an opponent controls"),
        ("mana value", "power"),
        ("If you do", "If you don't"),
        ("amount of {C}", "amount of {G}"),
        ("Tap target", "Untap target"),
    ],
    &[
        (r#""Untapped","#, ""),
        (r#""stat":"ManaValue""#, r#""stat":"Toughness""#),
        (r#""of":{"Target":0}"#, r#""of":"This""#),
        (r#"["Colorless"]"#, r#"["Green"]"#),
    ],
)]
#[case::a_number_chosen(
    r#"{"Spell":{"targets":[{"what":"Player"}],"effects":[{"ChooseValue":{"kind":{"Number":[0,100]},"as":"n"}},{"Destroy":{"what":{"Each":[{"AnyOf":[{"Type":"Artifact"},{"Type":"Creature"}]},{"Compare":{"stat":"ManaValue","op":"Eq","to":{"ChosenAs":"n"}}}]}}},{"Reveal":{"what":{"Each":[{"In":"Hand"},{"OwnedBy":{"Target":0}}]}}},{"Discard":{"who":{"Target":0},"count":{"Count":[{"In":"Hand"},{"OwnedBy":{"Target":0}},{"Not":{"Type":"Land"}},{"Compare":{"stat":"ManaValue","op":"Eq","to":{"ChosenAs":"n"}}}]},"filter":[{"Not":{"Type":"Land"}},{"Compare":{"stat":"ManaValue","op":"Eq","to":{"ChosenAs":"n"}}}]}}]}}"#,
    "Choose a number. Destroy all artifacts and creatures with mana value equal to that number. Then target player reveals their hand and discards all nonland cards with mana value equal to the number.",
    &[
        ("Choose a number", "Choose a color"),
        ("artifacts and creatures", "creatures"),
        ("equal to that number", "less than that number"),
        ("target player", "target opponent"),
        ("discards all nonland", "discards a nonland"),
        ("nonland cards", "cards"),
        (" reveals their hand and", ""),
    ],
    &[
        (r#""op":"Eq""#, r#""op":"Le""#),
        (r#""to":{"ChosenAs":"n"}"#, r#""to":3"#),
        (r#""who":{"Target":0}"#, r#""who":"You""#),
        (r#"{"Type":"Artifact"},"#, ""),
    ],
)]
#[case::the_player_an_event_names(
    r#"{"Triggered":{"when":{"DealsDamage":{"source":["This"],"to":"EachPlayer","combat":true}},"effects":[{"LookAtHand":{"of":"Triggering"}},{"Choose":{"from":{"Each":[{"Not":{"Type":"Land"}},{"OwnedBy":"Triggering"},{"In":"Hand"}]},"count":{"min":0,"max":1},"as":"picked"}},{"CastFromZone":{"what":{"Bound":"picked"},"free":true}}]}}"#,
    "Whenever this creature deals combat damage to a player, look at that player's hand. You may cast a spell from among those cards without paying its mana cost.",
    &[
        ("that player's hand", "your hand"),
        ("combat damage", "damage"),
        ("You may cast", "Cast"),
        (" without paying its mana cost", ""),
    ],
    &[
        (r#"{"OwnedBy":"Triggering"}"#, r#"{"OwnedBy":"You"}"#),
        (r#"{"In":"Hand"}"#, r#"{"In":"Graveyard"}"#),
        (r#""of":"Triggering""#, r#""of":"You""#),
        (r#""min":0"#, r#""min":1"#),
    ],
)]
#[case::up_to_as_many_as_were_sacrificed(
    r#"{"Spell":{"effects":[{"SacrificeUpTo":{"filter":[{"Type":"Land"}],"count":{"Count":[{"Type":"Land"},{"ControlledBy":"You"}]},"as":"sacrificed"}},{"Search":{"filter":[{"Type":"Land"}],"count":{"min":0,"max":{"Bound":"sacrificed~moved"}},"as":"found2"}},{"Move":{"what":{"Bound":"found2"},"to":{"Battlefield":{"tapped":true}}}},{"Shuffle":{}}]}}"#,
    "Sacrifice any number of lands. Search your library for up to that many land cards, put them onto the battlefield tapped, then shuffle.",
    &[
        ("up to that many", "up to three"),
        ("up to that many", "that many"),
        ("battlefield tapped", "battlefield"),
        ("any number of lands", "a land"),
        ("many land cards", "many creature cards"),
        (", then shuffle", ""),
    ],
    &[
        (r#""sacrificed~moved""#, r#""other~moved""#),
        (r#"{"Bound":"sacrificed~moved"}"#, "1"),
        (r#""min":0"#, r#""min":1"#),
        (r#"{"tapped":true}"#, "{}"),
        (r#",{"Shuffle":{}}"#, ""),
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
