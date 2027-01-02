//! Goal: steps that share their words with other cards are written toward the printed clause; another player,
//! object, zone, number, time or duration, "if" for "unless" or "when" in the clause or in the data, and one word less are
//! refused.
use rstest::rstest;

use super::czb_toward::{Swaps, refused};

#[rstest]
#[case::may_search_for_that_many(
    r#"{"Spell":{"targets":[{"what":"Player"}],"effects":[{"Exile":{"what":{"Each":[{"Type":"Creature"},"Attacking",{"ControlledBy":{"Target":0}}]},"as":"exiled"}},{"May":{"who":{"Target":0},"effects":[{"Search":{"who":{"Target":0},"filter":[{"Type":"Land"},{"Supertype":"Basic"}],"count":{"min":0,"max":{"Bound":"exiled~moved"}},"as":"found2"}},{"Move":{"what":{"Bound":"found2"},"to":{"Battlefield":{"tapped":true}}}},{"Shuffle":{"who":{"Target":0}}}]}}]}}"#,
    "Exile all attacking creatures target player controls. That player may search their library for that many basic land cards, put those cards onto the battlefield tapped, then shuffle.",
    &[("That player may", "You may"), ("may search", "searches"), ("that many", "up to two"), ("basic land", "land"), ("battlefield tapped", "battlefield"), (", then shuffle", "")],
    &[(r#""max":{"Bound":"exiled~moved"}"#, r#""max":2"#), (r#"{"tapped":true}"#, r"{}"), (r#""May":{"who":{"Target":0}"#, r#""May":{"who":"You""#), (r#",{"Shuffle":{"who":{"Target":0}}}"#, r"")],
)]
#[case::search_and_exile(
    r#"{"Spell":{"targets":[{"what":"Player"}],"effects":[{"Search":{"of":{"Target":0},"filter":[],"count":{"min":0,"max":{"Count":[{"Subtype":"Swamp"},{"ControlledBy":"You"}]}},"as":"found"}},{"Exile":{"what":{"Bound":"found"}}},{"Shuffle":{"who":{"Target":0}}}]}}"#,
    "Search target player's library for up to X cards, where X is the number of Swamps you control, and exile them. Then that player shuffles.",
    &[("up to X", "X"), ("Swamps you", "Islands you"), ("target player's", "your"), ("exile them", "put them into your hand"), ("library", "graveyard"), (", and exile them", "")],
    &[(r#""min":0"#, r#""min":1"#), (r#"{"Subtype":"Swamp"}"#, r#"{"Subtype":"Island"}"#), (r#""of":{"Target":0}"#, r#""of":"You""#), (r#"{"ControlledBy":"You"}"#, r#"{"ControlledBy":"Opponents"}"#)],
)]
#[case::its_controller_copies(
    r#"{"Activated":{"cost":[{"Mana":"{2}{U}"},"Tap"],"targets":[{"what":{"Object":["Spell",{"AnyOf":[{"Type":"Instant"},{"Type":"Sorcery"}]}]}}],"effects":[{"CopySpell":{"what":{"Target":0},"who":{"ControllerOf":{"Target":0}},"new_targets":true}}]}}"#,
    "{2}{U}, {T}: The controller of target instant or sorcery spell copies it. That player may choose new targets for the copy.",
    &[("The controller of target", "Target opponent copies"), ("That player may", "You may"), (" That player may choose new targets for the copy.", ""), ("copies it", "counters it")],
    &[(r#","new_targets":true"#, r""), (r#""who":{"ControllerOf":{"Target":0}},"#, r""), (r#"{"Type":"Sorcery"}"#, r#"{"Type":"Creature"}"#)],
)]
#[case::free_while_exiled(
    r#"{"Spell":{"targets":[{"what":{"Object":["Spell"]}}],"effects":[{"Shield":{"when":{"Countered":{"what":[{"Is":{"Target":0}},"Spell"]}},"by":{"MoveTo":"Exile"},"duration":"UntilEndOfTurn"}},{"Counter":{"what":{"Target":0},"as":"countered"}},{"Rule":{"rule":{"MayCast":{"from":"Exile","free":true,"only":{"Bound":"countered"},"play":true}},"duration":"Forever"}}]}}"#,
    "Counter target spell. If that spell is countered this way, exile it instead of putting it into its owner's graveyard. You may play it without paying its mana cost for as long as it remains exiled.",
    &[("You may play", "You may cast"), (" without paying its mana cost", ""), (" for as long as it remains exiled", " this turn"), ("You may", "Its owner may")],
    &[(r#""free":true,"#, r""), (r#","play":true"#, r""), (r#""Forever""#, r#""UntilEndOfTurn""#)],
)]
#[case::a_creature_on_other_turns(
    r#"{"Static":{"affected":"This","mods":[{"SetPT":{"power":2,"toughness":3}},{"AddType":"Creature"},{"AddSubtype":"Gargoyle"},{"AddKeyword":"Flying"}],"condition":{"Not":"YourTurn"}}}"#,
    "During turns other than yours, this artifact is a 2/3 Gargoyle artifact creature with flying.",
    &[("During turns other than yours", "During your turn"), ("2/3", "3/2"), ("flying", "reach"), ("artifact creature", "creature"), (" with flying", "")],
    &[(r#"{"Not":"YourTurn"}"#, r#""YourTurn""#), (r#""toughness":3"#, r#""toughness":2"#), (r#"{"AddType":"Creature"},"#, r""), (r#",{"AddKeyword":"Flying"}"#, r"")],
)]
#[case::mana_of_their_color(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"effects":[{"Choose":{"from":"EachPlayer","as":"player"}},{"AddMana":{"who":{"Bound":"player"},"mana":{"AnyColor":2}}}]}}"#,
    "When this creature enters, choose a player. That player adds two mana of any one color they choose.",
    &[("they choose", "you choose"), ("two mana", "three mana"), ("That player adds", "You add"), ("one color", "color")],
    &[(r#"{"AnyColor":2}"#, r#"{"AnyColor":3}"#), (r#""who":{"Bound":"player"},"#, r"")],
)]
#[case::returned_unless_paid(
    r#"{"Spell":{"effects":[{"RepeatEach":{"over":{"Each":[{"Subtype":"Spirit"}]},"as":"each","effects":[{"Pay":{"who":{"OwnerOf":{"Bound":"each"}},"cost":"{3}","unpaid":[{"Move":{"what":{"Bound":"each"},"to":"Hand"}}]}}]}}]}}"#,
    "For each Spirit, return it to its owner's hand unless that player pays {3}.",
    &[("that player pays", "you pay"), ("{3}", "{2}"), ("unless", "if"), ("return it", "exile it"), ("Spirit", "Goblin")],
    &[(r#""{3}""#, r#""{2}""#), (r#""unpaid""#, r#""paid""#), (r#"{"OwnerOf":{"Bound":"each"}}"#, r#"{"ControllerOf":{"Bound":"each"}}"#), (r#""to":"Hand""#, r#""to":"Graveyard""#)],
)]
#[case::taps_any_number(
    r#"{"AdditionalCost":{"cost":[{"TapPermanents":{"filter":[{"Type":"Creature"}],"count":"X"}}],"required":true}}"#,
    "As an additional cost to cast this spell, tap any number of untapped creatures you control.",
    &[("any number of", "two"), ("creatures", "artifacts"), ("untapped ", ""), ("tap any", "sacrifice any"), ("As an additional cost to cast this spell", "You may")],
    &[(r#""count":"X""#, r#""count":2"#), (r#"{"Type":"Creature"}"#, r#"{"Type":"Artifact"}"#), (r#""required":true"#, r#""required":false"#)],
)]
#[case::becomes_an_island(
    r#"{"Triggered":{"when":{"Attacks":{"what":["This"]}},"targets":[{"what":{"Object":["Other",{"AnyOf":[{"Type":"Creature"},{"Type":"Land"}]}]}}],"effects":[{"PutCounters":{"on":{"Target":0},"counter":{"Other":"flood"}}},{"If":{"condition":{"Matches":{"subject":{"Target":0},"selector":[{"Type":"Creature"}]}},"then":[{"BecomeCopy":{"what":{"Target":0},"of":"This","duration":"Forever"}}]}},{"If":{"condition":{"Matches":{"subject":{"Target":0},"selector":[{"Type":"Land"}]}},"then":[{"Continuous":{"affected":{"Target":0},"mods":[{"AddSubtype":"Island"}],"duration":"Forever"}}]}}]}}"#,
    "Whenever this creature attacks, put a flood counter on another target creature or land. If it's a creature, it becomes a copy of this creature. If it's a land, it becomes an Island in addition to its other types.",
    &[("If it's a land", "If it's a creature"), (" in addition to its other types", ""), ("an Island", "a Swamp"), ("If it's a land, ", ""), ("it becomes an Island", "you become an Island")],
    &[(r#"{"AddSubtype":"Island"}"#, r#"{"AddSubtype":"Swamp"}"#), (r#"{"AddSubtype":"Island"}],"duration":"Forever""#, r#"{"AddSubtype":"Island"}],"duration":"UntilEndOfTurn""#), (r#""selector":[{"Type":"Land"}]"#, r#""selector":[{"Type":"Artifact"}]"#)],
)]
#[case::twice_the_counters(
    r#"{"Replacement":{"when":{"Enters":{"what":["This"]}},"by":{"WithCounters":{"counter":"+1/+1","count":{"When":{"condition":{"Compare":{"left":"X","op":"Lt","right":5}},"then":"X","otherwise":{"Times":{"by":2,"of":"X"}}}}}}}}"#,
    "This creature enters with X +1/+1 counters on it. If X is 5 or more, it enters with an additional X +1/+1 counters on it.",
    &[("5 or more", "5 or less"), ("5 or more", "6 or more"), ("an additional X", "X"), ("+1/+1 counters on it. If", "-1/-1 counters on it. If"), ("If X", "When X")],
    &[(r#""right":5"#, r#""right":4"#), (r#""op":"Lt""#, r#""op":"Le""#), (r#""by":2"#, r#""by":3"#), (r#""then":"X""#, r#""then":1"#)],
)]
#[case::exiled_and_played(
    r#"{"Triggered":{"when":{"BecomesBlocked":{"what":[{"ControlledBy":"You"}]}},"effects":[{"May":{"effects":[{"Exile":{"what":"Triggering","as":"exiled"}},{"Rule":{"rule":{"MayCast":{"from":"Exile","only":{"Bound":"exiled"},"play":true}},"duration":"UntilEndOfTurn"}}]}}]}}"#,
    "Whenever a creature you control becomes blocked, you may exile it. You may play that card from exile this turn.",
    &[("you may exile", "exile"), ("this turn", "until your next turn"), ("play that card", "cast that card"), ("from exile", "from your graveyard"), ("becomes blocked", "blocks")],
    &[(r#""UntilEndOfTurn""#, r#""Forever""#), (r#","play":true"#, r""), (r#""May":{"#, r#""May":{"who":"Opponents","#)],
)]
#[case::draws_then_discards_as_many(
    r#"{"Spell":{"targets":[{"what":"Player"}],"effects":[{"Let":{"as":"cards","amount":{"Count":[{"In":"Hand"},{"OwnedBy":{"Target":0}}]}}},{"Draw":{"who":{"Target":0},"count":{"Bound":"cards"}}},{"Discard":{"who":{"Target":0},"count":{"Bound":"cards"}}}]}}"#,
    "Target player draws cards equal to the number of cards in their hand, then discards that many cards.",
    &[("their hand", "your hand"), ("that many cards", "two cards"), ("then discards", "then mills"), ("Target player", "Target opponent"), ("cards in their hand", "cards in their graveyard")],
    &[(r#"{"In":"Hand"}"#, r#"{"In":"Graveyard"}"#), (r#""Discard":{"who":{"Target":0},"count":{"Bound":"cards"}}"#, r#""Discard":{"who":{"Target":0},"count":2}"#), (r#""Discard":{"who":{"Target":0}"#, r#""Discard":{"who":"You""#)],
)]
#[case::dies_under_your_control(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"ModifyPT":{"power":1,"toughness":-1}}],"duration":"UntilEndOfTurn"}},{"DelayedTrigger":{"when":{"ZoneChange":{"what":[{"Is":{"Target":0}},{"ControlledBy":"You"}],"from":"Battlefield","to":"Graveyard"}},"this_turn":true,"effects":[{"Draw":{"count":2}}]}}]}}"#,
    "Target creature gets +1/-1 until end of turn. When it dies under your control this turn, draw two cards.",
    &[(" under your control", ""), ("under your control", "under an opponent's control"), ("dies", "leaves the battlefield"), (" this turn", ""), ("When it", "When this creature")],
    &[(r#"{"ControlledBy":"You"}"#, r#"{"ControlledBy":"Opponents"}"#), (r#","to":"Graveyard""#, r""), (r#","this_turn":true"#, r"")],
)]
#[case::own_cards_exiled_with(
    r#"{"Activated":{"cost":["Tap"],"effects":[{"Rule":{"rule":{"MayCast":{"what":[{"ExiledWith":"This"},{"OwnedBy":"You"}],"from":"Exile","play":true}},"duration":"UntilEndOfTurn"}}]}}"#,
    "{T}: Until end of turn, you may play cards you own exiled with this artifact.",
    &[("cards you own", "cards"), ("play cards", "cast cards"), ("Until end of turn", "Until your next turn"), ("exiled with this artifact", "in exile"), ("you may play", "each player may play")],
    &[(r#",{"OwnedBy":"You"}"#, r""), (r#""UntilEndOfTurn""#, r#""Forever""#), (r#","play":true"#, r""), (r#"{"ExiledWith":"This"},"#, r"")],
)]
#[case::also_each_other_of_yours(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"You"}]}}],"effects":[{"PutCounters":{"on":{"Target":0},"counter":"+1/+1"}},{"If":{"condition":{"CountOf":{"subject":"This","selector":[{"WasCast":{"from":"Graveyard"}}],"op":"Eq","right":1}},"then":[{"PutCounters":{"on":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"},{"Not":{"Is":{"Target":0}}}]},"counter":"+1/+1"}}]}}]}}"#,
    "Put a +1/+1 counter on target creature you control. If this spell was cast from a graveyard, also put a +1/+1 counter on each other creature you control.",
    &[("each other creature", "each creature"), ("other creature you control", "other creature"), ("also put a", "also put two"), ("each other creature", "another creature"), ("from a graveyard", "from exile")],
    &[(r#",{"Not":{"Is":{"Target":0}}}"#, r""), (r#"{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}"#, r#"{"Each":[{"Type":"Creature"},{"ControlledBy":"Opponents"}"#)],
)]
#[case::each_leaves_the_battlefield(
    r#"{"Activated":{"cost":["Tap"],"targets":[{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"You"},{"Compare":{"stat":"Toughness","op":"Le","to":2}}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"ModifyPT":{"power":1,"toughness":1}},{"AddKeyword":"Flying"}],"duration":"UntilEndOfTurn"}},{"DelayedTrigger":{"when":{"ZoneChange":{"what":["This"],"from":"Battlefield"}},"this_turn":true,"effects":[{"Sacrifice":{"filter":[{"Is":{"Target":0}}]}}]}},{"DelayedTrigger":{"when":{"ZoneChange":{"what":[{"Is":{"Target":0}}],"from":"Battlefield"}},"this_turn":true,"effects":[{"Sacrifice":{"filter":["This"]}}]}}]}}"#,
    "{T}: Target creature you control with toughness 2 or less gets +1/+1 and gains flying until end of turn. When this creature leaves the battlefield this turn, sacrifice that creature. When the creature leaves the battlefield this turn, sacrifice this creature.",
    &[("When the creature leaves the battlefield", "When the creature dies"), ("When the creature", "Whenever a creature"), ("sacrifice that creature", "destroy that creature"), ("sacrifice this creature", "exile this creature")],
    &[(r#""what":[{"Is":{"Target":0}}],"from":"Battlefield""#, r#""what":[{"Is":{"Target":0}}],"from":"Battlefield","to":"Graveyard""#), (r#""what":[{"Is":{"Target":0}}],"from":"Battlefield""#, r#""what":["Other"],"from":"Battlefield""#)],
)]
#[case::returns_that_many(
    r#"{"Spell":{"effects":[{"SacrificeUpTo":{"filter":[{"AnyOf":[{"Type":"Enchantment"},{"Type":"Artifact"},"Token"]}],"count":{"Count":[{"AnyOf":[{"Type":"Enchantment"},{"Type":"Artifact"},"Token"]},{"ControlledBy":"You"}]},"as":"sacrificed"}},{"Choose":{"from":{"Each":[{"Type":"Creature"},{"OwnedBy":"You"},{"In":"Graveyard"}]},"count":{"min":{"Bound":"sacrificed~moved"},"max":{"Bound":"sacrificed~moved"}},"as":"picked2"}},{"Move":{"what":{"Bound":"picked2"},"to":{"Battlefield":{}}}}]}}"#,
    "Sacrifice any number of artifacts, enchantments, and/or tokens. Return that many creature cards from your graveyard to the battlefield.",
    &[("that many creature", "up to that many creature"), ("creature cards", "artifact cards"), ("from your graveyard", "from your hand"), ("to the battlefield", "to your hand"), ("Return that many", "Return two")],
    &[(r#""min":{"Bound":"sacrificed~moved"}"#, r#""min":0"#), (r#""to":{"Battlefield":{}}"#, r#""to":"Hand""#), (r#"{"Type":"Creature"},{"OwnedBy":"You"}"#, r#"{"Type":"Artifact"},{"OwnedBy":"You"}"#)],
)]
#[case::entering_triggers_nothing(
    r#"{"Rule":{"rule":{"Cant":{"who":{"Each":[{"In":"Battlefield"},{"ControlledBy":"Opponents"}]},"action":{"Trigger":{"ZoneChange":{"what":[],"to":"Battlefield"}}}}}}}"#,
    "Permanents entering don't cause abilities of permanents your opponents control to trigger.",
    &[("your opponents control", "you control"), ("entering", "dying"), ("Permanents entering", "Creatures entering"), ("don't cause", "cause"), ("abilities of permanents", "abilities of creatures")],
    &[(r#""ControlledBy":"Opponents""#, r#""ControlledBy":"You""#), (r#"{"Each":[{"In":"Battlefield"},{"ControlledBy":"Opponents"}]}"#, r#""Opponents""#), (r#""what":[]"#, r#""what":[{"Type":"Creature"}]"#), (r#""to":"Battlefield""#, r#""to":"Graveyard""#)],
)]
#[case::sacrifices_one_of_them(
    r#"{"Spell":{"targets":[{"what":{"Together":{"what":{"Object":[{"Type":"Creature"}]},"rule":"SameController"}},"bounds":{"min":2,"max":2}}],"effects":[{"Sacrifice":{"who":{"ControllerOf":{"Target":0}},"filter":[{"Is":{"Target":0}}]}}]}}"#,
    "Choose two target creatures controlled by the same player. That player sacrifices one of them of their choice.",
    &[("one of them", "both of them"), ("one of them of their choice", "one of them of your choice"), ("That player", "Each player"), ("sacrifices", "exiles"), ("two target", "three target")],
    &[(r#""rule":"SameController""#, r#""rule":"DifferentControllers""#), (r#""who":{"ControllerOf":{"Target":0}}"#, r#""who":"You""#), (r#""min":2,"max":2"#, r#""min":1,"max":1"#), (r#""filter":[{"Is":{"Target":0}}]"#, r#""filter":[{"Type":"Creature"}]"#)],
)]
#[case::may_choose_a_card_to_discard(
    r#"{"Spell":{"targets":[{"what":"Opponent"}],"effects":[{"Reveal":{"what":{"Each":[{"OwnedBy":{"Target":0}},{"In":"Hand"}]}}},{"Discard":{"who":{"Target":0},"filter":[{"AnyOf":[{"Type":"Creature"},{"Type":"Enchantment"},{"Type":"Planeswalker"}]}],"by":"You","optional":true}}]}}"#,
    "Target opponent reveals their hand. You may choose a creature, enchantment, or planeswalker card from it. That player discards that card.",
    &[("You may choose", "You choose"), ("You may", "That player may"), ("discards that card", "exiles that card"), ("enchantment, ", ""), ("That player discards", "You discard")],
    &[(r#","optional":true"#, r""), (r#","by":"You""#, r""), (r#"{"Type":"Planeswalker"}"#, r#"{"Type":"Artifact"}"#), (r#""Discard":{"who":{"Target":0}"#, r#""Discard":{"who":"You""#)],
)]
#[case::become_copies_of_it(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Move":{"what":{"Target":0},"to":"Hand"}},{"May":{"effects":[{"BecomeCopy":{"what":{"Each":[{"Subtype":"Shapeshifter"},{"ControlledBy":"You"}]},"of":{"Target":0},"duration":"UntilEndOfTurn"}}]}}]}}"#,
    "Return target creature to its owner's hand. You may have Shapeshifters you control become copies of that creature until end of turn.",
    &[("You may have Shapeshifters", "Shapeshifters"), ("Shapeshifters you control", "Shapeshifters"), (" until end of turn", ""), ("copies of that creature", "copies of this creature"), ("Shapeshifters", "Goblins")],
    &[(r#"{"Subtype":"Shapeshifter"}"#, r#"{"Subtype":"Goblin"}"#), (r#""UntilEndOfTurn""#, r#""Forever""#), (r#""of":{"Target":0}"#, r#""of":"This""#)],
)]
fn near_misses_are_refused(
    #[case] data: &str,
    #[case] clause: &str,
    #[case] words: Swaps<'_>,
    #[case] rules: Swaps<'_>,
) {
    refused(data, clause, words, rules);
}
