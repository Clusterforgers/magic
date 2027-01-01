//! Goal: one of each type, halves rounded by one sentence, votes with their voter, cards exiled again and a group named by
//! its first step are written toward the printed clause; another type, number, player, time or rounding, a type less, and
//! one word less are refused, in the words and in the data.
use rstest::rstest;

use super::czb_toward::{Swaps, refused};
use crate::compile::clw1_of_each_type;

#[rstest]
#[case::one_of_each_permanent_type(
    r#"{"Loyalty":{"cost":{"Minus":9},"effects":[{"RepeatEach":{"over":"Opponents","as":"opponent","effects":[{"Choose":{"who":{"Bound":"opponent"},"from":{"Each":[{"ControlledBy":{"Bound":"opponent"}},{"Type":"Artifact"}]},"as":"artifact"}},{"Choose":{"who":{"Bound":"opponent"},"from":{"Each":[{"ControlledBy":{"Bound":"opponent"}},{"Type":"Battle"}]},"as":"battle"}},{"Choose":{"who":{"Bound":"opponent"},"from":{"Each":[{"ControlledBy":{"Bound":"opponent"}},{"Type":"Creature"}]},"as":"creature"}},{"Choose":{"who":{"Bound":"opponent"},"from":{"Each":[{"ControlledBy":{"Bound":"opponent"}},{"Type":"Enchantment"}]},"as":"enchantment"}},{"Choose":{"who":{"Bound":"opponent"},"from":{"Each":[{"ControlledBy":{"Bound":"opponent"}},{"Type":"Land"}]},"as":"land"}},{"Choose":{"who":{"Bound":"opponent"},"from":{"Each":[{"ControlledBy":{"Bound":"opponent"}},{"Type":"Planeswalker"}]},"as":"planeswalker"}},{"Sacrifice":{"who":{"Bound":"opponent"},"filter":[{"ControlledBy":{"Bound":"opponent"}},{"Not":{"Is":{"Bound":"artifact"}}},{"Not":{"Is":{"Bound":"battle"}}},{"Not":{"Is":{"Bound":"creature"}}},{"Not":{"Is":{"Bound":"enchantment"}}},{"Not":{"Is":{"Bound":"land"}}},{"Not":{"Is":{"Bound":"planeswalker"}}}],"count":{"Count":[{"ControlledBy":{"Bound":"opponent"}},{"Not":{"Is":{"Bound":"artifact"}}},{"Not":{"Is":{"Bound":"battle"}}},{"Not":{"Is":{"Bound":"creature"}}},{"Not":{"Is":{"Bound":"enchantment"}}},{"Not":{"Is":{"Bound":"land"}}},{"Not":{"Is":{"Bound":"planeswalker"}}}]}}}]}}]}}"#,
    "−9: Each opponent chooses a permanent they control of each permanent type and sacrifices the rest.",
    &[("each permanent type", "each card type"), ("Each opponent", "Each player"), ("sacrifices the rest", "destroys the rest"), (" and sacrifices the rest", ""), (" of each permanent type", "")],
    &[(r#"{"Type":"Battle"}"#, r#"{"Type":"Creature"}"#), (r#"{"Type":"Battle"}"#, r#"{"Type":"Kindred"}"#), (r#""over":"Opponents""#, r#""over":"EachPlayer""#), (r#"{"Not":{"Is":{"Bound":"battle"}}},"#, "")],
)]
#[case::one_of_each_named_type(
    r#"{"Spell":{"effects":[{"RepeatEach":{"over":"EachPlayer","as":"each","effects":[{"Choose":{"from":{"Each":[{"ControlledBy":{"Bound":"each"}},{"Type":"Artifact"}]},"as":"card3"}},{"Choose":{"from":{"Each":[{"ControlledBy":{"Bound":"each"}},{"Type":"Creature"}]},"as":"card4"}},{"Choose":{"from":{"Each":[{"ControlledBy":{"Bound":"each"}},{"Type":"Enchantment"}]},"as":"card5"}},{"Choose":{"from":{"Each":[{"ControlledBy":{"Bound":"each"}},{"Type":"Planeswalker"}]},"as":"card6"}},{"Bind":{"what":{"Union":[{"Bound":"card3"},{"Bound":"card4"},{"Bound":"card5"},{"Bound":"card6"}]},"as":"picks7","adds":true}}]}},{"Sacrifice":{"who":"EachPlayer","filter":[{"Not":{"Type":"Land"}},{"Not":{"Is":{"Bound":"picks7"}}}],"count":{"Count":[{"Not":{"Type":"Land"}},{"Not":{"Is":{"Bound":"picks7"}}}]}}}]}}"#,
    "For each player, you choose from among the permanents that player controls an artifact, a creature, an enchantment, and a planeswalker. Then each player sacrifices all other nonland permanents they control.",
    &[("an artifact, a creature, an", "a creature, an"), ("and a planeswalker", "and a land"), ("all other nonland permanents", "all nonland permanents"), ("all other nonland permanents", "all other permanents"), ("you choose", "that player chooses"), ("each player sacrifices", "each opponent sacrifices"), ("the permanents that player controls", "the permanents you control")],
    &[(r#"{"Type":"Planeswalker"}"#, r#"{"Type":"Land"}"#), (r#""over":"EachPlayer""#, r#""over":"Opponents""#), (r#"{"Union":[{"Bound":"card3"},"#, r#"{"Union":["#), (r#""who":"EachPlayer","filter""#, r#""who":"Opponents","filter""#)],
)]
#[case::a_spell_of_each_type(
    r#"{"Spell":{"effects":[{"ExileTop":{"count":8,"as":"exiled"}},{"Choose":{"from":{"Each":[{"In":"Exile"},{"Is":{"Bound":"exiled"}},{"Type":"Land"}]},"count":{"min":0,"max":1},"as":"land"}},{"Move":{"what":{"Bound":"land"},"to":{"Battlefield":{}}}},{"Rule":{"rule":{"MayCast":{"what":[{"Type":"Artifact"},{"Not":{"Type":"Land"}}],"from":"Exile","free":true,"only":{"Bound":"exiled"},"limit":1}},"duration":"UntilEndOfTurn"}},{"Rule":{"rule":{"MayCast":{"what":[{"Type":"Battle"},{"Not":{"Type":"Land"}}],"from":"Exile","free":true,"only":{"Bound":"exiled"},"limit":1}},"duration":"UntilEndOfTurn"}},{"Rule":{"rule":{"MayCast":{"what":[{"Type":"Creature"},{"Not":{"Type":"Land"}}],"from":"Exile","free":true,"only":{"Bound":"exiled"},"limit":1}},"duration":"UntilEndOfTurn"}},{"Rule":{"rule":{"MayCast":{"what":[{"Type":"Enchantment"},{"Not":{"Type":"Land"}}],"from":"Exile","free":true,"only":{"Bound":"exiled"},"limit":1}},"duration":"UntilEndOfTurn"}},{"Rule":{"rule":{"MayCast":{"what":[{"Type":"Instant"},{"Not":{"Type":"Land"}}],"from":"Exile","free":true,"only":{"Bound":"exiled"},"limit":1}},"duration":"UntilEndOfTurn"}},{"Rule":{"rule":{"MayCast":{"what":[{"Type":"Kindred"},{"Not":{"Type":"Land"}}],"from":"Exile","free":true,"only":{"Bound":"exiled"},"limit":1}},"duration":"UntilEndOfTurn"}},{"Rule":{"rule":{"MayCast":{"what":[{"Type":"Planeswalker"},{"Not":{"Type":"Land"}}],"from":"Exile","free":true,"only":{"Bound":"exiled"},"limit":1}},"duration":"UntilEndOfTurn"}},{"Rule":{"rule":{"MayCast":{"what":[{"Type":"Sorcery"},{"Not":{"Type":"Land"}}],"from":"Exile","free":true,"only":{"Bound":"exiled"},"limit":1}},"duration":"UntilEndOfTurn"}}]}}"#,
    "Exile the top eight cards of your library. You may put a land card from among them onto the battlefield. Until end of turn, for each nonland card type, you may cast a spell of that type from among the exiled cards without paying its mana cost.",
    &[("for each nonland card type", "for each card type"), ("for each nonland card type", "for each permanent type"), (" without paying its mana cost", ""), ("Until end of turn, for", "For"), ("a spell of that type", "spells of that type")],
    &[(r#"{"Type":"Kindred"}"#, r#"{"Type":"Instant"}"#), (r#""limit":1"#, r#""limit":2"#), (r#","limit":1"#, ""), (r#""free":true,"#, ""), (r#""UntilEndOfTurn""#, r#""UntilEndOfYourNextTurn""#)],
)]
#[case::halves_rounded_each_time(
    r#"{"Spell":{"targets":[{"what":"Player"}],"effects":[{"Draw":{"who":{"Target":0},"count":{"Half":{"of":{"Count":[{"In":"Library"},{"OwnedBy":{"Target":0}}]},"up":true}}}},{"LoseLife":{"who":{"Target":0},"amount":{"Half":{"of":{"Life":{"Target":0}},"up":true}}}}]}}"#,
    "Target player draws cards equal to half the number of cards in their library and loses half their life. Round up each time.",
    &[("Round up", "Round down"), (" Round up each time.", ""), ("half their life", "their life"), ("half the number", "the number"), ("loses half", "gains half"), ("in their library", "in their hand"), (". Round up each time", ", rounded up")],
    &[(r#""up":true"#, r#""up":false"#), (r#"{"Life":{"Target":0}}"#, r#"{"Life":"You"}"#), (r#"{"In":"Library"}"#, r#"{"In":"Hand"}"#)],
)]
#[case::for_each_vote(
    r#"{"Spell":{"effects":[{"Vote":{"options":{"Named":["time","money"]}}},{"ExtraTurn":{"count":{"Players":{"Bound":"time"}}}},{"RepeatEach":{"over":{"Bound":"money"},"as":"voter","effects":[{"Choose":{"from":{"Each":[{"OwnedBy":{"Bound":"voter"}}]},"as":"stolen"}},{"Continuous":{"affected":{"Bound":"stolen"},"mods":[{"SetController":"You"}],"duration":"Forever"}}]}},{"Exile":{"what":"This"}}]}}"#,
    "Starting with you, each player votes for time or money. For each time vote, take an extra turn after this one. For each money vote, choose a permanent owned by the voter and gain control of it. Exile ~.",
    &[("For each money vote", "For each time vote"), ("owned by the voter", "controlled by the voter"), ("owned by the voter", "owned by you"), ("choose a permanent", "the voter chooses a permanent"), ("and gain control of it", "and gain control of it until end of turn")],
    &[(r#"{"OwnedBy":{"Bound":"voter"}}"#, r#"{"ControlledBy":{"Bound":"voter"}}"#), (r#""over":{"Bound":"money"}"#, r#""over":{"Bound":"time"}"#), (r#""over":{"Bound":"money"}"#, r#""over":"EachPlayer""#), (r#""Forever""#, r#""UntilEndOfTurn""#)],
)]
#[case::a_group_named_by_its_first_step(
    r#"{"Spell":{"effects":[{"Bind":{"what":{"Each":[{"ControlledBy":"You"},"HasAnyCounter"]},"as":"those"}},{"Continuous":{"affected":{"Bound":"those"},"mods":[{"AddKeyword":"Hexproof"},{"AddKeyword":"Indestructible"}],"duration":"UntilEndOfTurn"}},{"Shield":{"when":{"Damage":{"to":{"Bound":"those"}}},"by":"Prevent","duration":"UntilEndOfTurn"}},{"Proliferate":{}}]}}"#,
    "Permanents you control with counters on them gain hexproof and indestructible until end of turn. Prevent all damage that would be dealt to those permanents this turn. Proliferate.",
    &[("to those permanents", "to you"), ("to those permanents", "to permanents you control"), ("Permanents you control with counters on them", "Permanents you control"), ("hexproof and indestructible", "hexproof"), ("all damage", "all combat damage")],
    &[(r#""HasAnyCounter""#, r#""Tapped""#), (r#""to":{"Bound":"those"}"#, r#""to":"You""#), (r#""affected":{"Bound":"those"}"#, r#""affected":{"Each":[{"ControlledBy":"You"}]}"#)],
)]
#[case::a_spell_they_dont_own(
    r#"{"Triggered":{"when":{"SpellCast":{}},"if":{"AtTrigger":{"Matches":{"subject":"Triggering","selector":[{"Not":{"OwnedBy":"TriggeringPlayer"}}]}}},"effects":[{"CreateToken":{"who":"TriggeringPlayer","token":{"Named":"treasure"}}}]}}"#,
    "Whenever a player casts a spell they don't own, that player creates a Treasure token.",
    &[(" they don't own", ""), ("they don't own", "they own"), ("they don't own", "you don't own"), ("a player casts", "an opponent casts"), ("that player creates", "you create")],
    &[(r#"{"Not":{"OwnedBy":"TriggeringPlayer"}}"#, r#"{"OwnedBy":"TriggeringPlayer"}"#), (r#"{"Not":{"OwnedBy":"TriggeringPlayer"}}"#, r#"{"Not":{"OwnedBy":"You"}}"#), (r#""who":"TriggeringPlayer","#, "")],
)]
#[case::another_exiles_it_face_down(
    r#"{"Triggered":{"when":{"DealsDamage":{"source":[{"Type":"Creature"}],"to":"Opponents","combat":true}},"effects":[{"ExileTop":{"who":"TriggeringPlayer","as":"card","r406_held_by":{"ControllerOf":"Dealer"}}},{"Rule":{"rule":{"MayCast":{"who":{"ControllerOf":"Dealer"},"from":"Exile","only":{"Bound":"card"},"play":true,"spend_as":"AnyType"}},"duration":"Forever"}}]}}"#,
    "Whenever a creature deals combat damage to one of your opponents, its controller looks at the top card of that opponent's library and exiles it face down. They may play that card for as long as it remains exiled. Mana of any type can be spent to cast a spell this way.",
    &[(" face down", ""), ("its controller looks", "you look"), ("that opponent's library", "their library"), ("They may play", "You may play"), ("They may play", "They may cast"), (" Mana of any type can be spent to cast a spell this way.", ""), ("one of your opponents", "a player")],
    &[(r#","r406_held_by":{"ControllerOf":"Dealer"}"#, ""), (r#""r406_held_by":{"ControllerOf":"Dealer"}"#, r#""r406_held_by":"You""#), (r#","spend_as":"AnyType""#, ""), (r#","play":true"#, ""), (r#""Forever""#, r#""UntilEndOfTurn""#), (r#""combat":true"#, r#""combat":false"#), (r#""MayCast":{"who":{"ControllerOf":"Dealer"}"#, r#""MayCast":{"who":"TriggeringPlayer""#)],
)]
#[case::exiled_again(
    r#"{"Spell":{"effects":[{"Exile":{"what":{"Each":[{"Type":"Creature"},{"Not":"Token"},{"ControlledBy":"You"}]},"as":"exiled"}},{"RollDice":{"sides":20,"results":[{"from":1,"to":9,"effects":[{"DelayedTrigger":{"when":{"StepBegins":{"step":"End"}},"effects":[{"Move":{"what":{"Bound":"exiled"},"to":{"Battlefield":{}}}}]}}]},{"from":10,"to":20,"effects":[{"Move":{"what":{"Bound":"exiled"},"to":{"Battlefield":{}},"as":"returned"}},{"Exile":{"what":{"Bound":"returned"},"as":"exiled_again"}},{"DelayedTrigger":{"when":{"StepBegins":{"step":"End"}},"effects":[{"Move":{"what":{"Union":[{"Bound":"exiled"},{"Bound":"exiled_again"}]},"to":{"Battlefield":{}}}}]}}]}]}}]}}"#,
    "Exile all nontoken creatures you control, then roll a d20.\n1—9 | Return those cards to the battlefield under their owner's control at the beginning of the next end step.\n10—20 | Return those cards to the battlefield under their owner's control, then exile them again. Return those cards to the battlefield under their owner's control at the beginning of the next end step.",
    &[("then exile them again", "then exile this spell again"), ("exile them again. Return those cards", "exile them again. Return this card"), ("10—20", "11—20")],
    &[(r#",{"Bound":"exiled_again"}]"#, r#",{"Bound":"other"}]"#)],
)]
#[case::later_by_its_controller(
    r#"{"Spell":{"targets":[{"what":{"Object":["Spell"]}}],"effects":[{"Counter":{"what":{"Target":0}}},{"Bind":{"what":{"ControllerOf":{"Target":0}},"as":"controller"}},{"DelayedTrigger":{"when":{"StepBegins":{"step":"Upkeep"}},"later_turn":true,"effects":[{"ChooseValue":{"who":{"Bound":"controller"},"kind":{"Number":[0,2]},"as":"number2"}},{"Draw":{"who":{"Bound":"controller"},"count":{"ChosenAs":"number2"}}}]}},{"DelayedTrigger":{"when":{"StepBegins":{"step":"Upkeep"}},"later_turn":true,"effects":[{"Draw":{}}]}}]}}"#,
    "Counter target spell. Its controller may draw up to two cards at the beginning of the next turn's upkeep.\nYou draw a card at the beginning of the next turn's upkeep.",
    &[("Its controller", "Its owner"), ("Its controller", "You"), ("up to two", "up to three"), ("may draw up to two cards", "draws two cards"), ("the next turn's upkeep", "the next end step")],
    &[("[0,2]", "[0,3]"), ("[0,2]", "[1,2]"), (r#"{"ControllerOf":{"Target":0}}"#, r#"{"OwnerOf":{"Target":0}}"#), (r#"{"step":"Upkeep"}"#, r#"{"step":"Upkeep","whose":"You"}"#)],
)]
#[case::another_you_control(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"effects":[{"May":{"effects":[{"Sacrifice":{"filter":[{"Type":"Creature"},"Other"],"as":"sacrificed"}},{"If":{"condition":{"Compare":{"left":{"Bound":"sacrificed~moved"},"op":"Ge","right":1}},"then":[{"CreateToken":{"token":{"Named":"treasure"},"count":{"Stat":{"of":{"Bound":"sacrificed"},"stat":"Power"}}}}]}}]}}]}}"#,
    "When this creature enters, you may sacrifice another creature you control. If you do, create a number of Treasure tokens equal to that creature's power.",
    &[("another creature you control", "a creature you control"), ("another creature you control", "another creature an opponent controls"), ("that creature's power", "that creature's toughness"), ("you may sacrifice", "sacrifice"), ("that creature's power", "this creature's power")],
    &[(r#","Other""#, ""), (r#""stat":"Power""#, r#""stat":"Toughness""#), (r#""Named":"treasure""#, r#""Named":"clue""#)],
)]
#[case::x_is_not_zero(
    r#"{"Activated":{"cost":[{"Mana":"{2}{B}"},{"XAtLeast":1},{"Sacrifice":{"filter":[{"Type":"Artifact"}],"count":"X"}}],"targets":[{"what":{"Object":[{"Type":"Creature"},{"Compare":{"stat":"Power","op":"Le","to":"X"}},{"OwnedBy":"You"},{"In":"Graveyard"}]}}],"effects":[{"Move":{"what":{"Target":0},"to":{"Battlefield":{}}}}]}}"#,
    "{2}{B}, Sacrifice X artifacts: Return target creature card with power X or less from your graveyard to the battlefield. X can't be 0.",
    &[(" X can't be 0.", ""), ("X can't be 0", "X can't be 1"), ("Sacrifice X artifacts", "Sacrifice one or more artifacts"), ("X artifacts", "X creatures"), ("X or less", "X or greater")],
    &[(r#"{"XAtLeast":1},"#, ""), (r#"{"XAtLeast":1}"#, r#"{"XAtLeast":2}"#), (r#""op":"Le""#, r#""op":"Ge""#)],
)]
fn near_misses_are_refused(
    #[case] data: &str,
    #[case] clause: &str,
    #[case] words: Swaps<'_>,
    #[case] rules: Swaps<'_>,
) {
    refused(data, clause, words, rules);
}

const BOTH: &str = "During each of your turns, you may play a land and cast a permanent spell of each permanent type from your graveyard.";

#[test]
fn a_land_and_a_spell_of_each_type_are_six_sentences() {
    let all = clw1_of_each_type(BOTH).unwrap_or_default();
    let once = "Once during each of your turns, you may";
    let spells = [
        "an artifact",
        "a battle",
        "a creature",
        "an enchantment",
        "a planeswalker",
    ];
    let mut told = vec![format!("{once} play a land from your graveyard.")];
    told.extend(spells.map(|kind| format!("{once} cast {kind} spell from your graveyard.")));
    assert_eq!(all, told);
}

#[rstest]
#[case::each_card_type("permanent type", "card type")]
#[case::no_land("play a land and ", "")]
#[case::on_any_turn("During each of your turns, ", "")]
#[case::one_spell(" of each permanent type", "")]
fn other_words_are_no_six_sentences(#[case] from: &str, #[case] to: &str) {
    assert!(BOTH.contains(from));
    assert_eq!(clw1_of_each_type(&BOTH.replacen(from, to, 1)), None);
}
