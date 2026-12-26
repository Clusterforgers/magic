//! Goal: what the `czb` writers say (steps each target player does, cards exiled face down, pairs that share a type, a
//! copy of each of a group, and costs and limits one by one) is written toward the printed clause; another player,
//! object, zone, number, time or order in the clause or in the data is refused, and so is a clause with one word less.
use rstest::rstest;

use super::*;

/// A part of a text and what stands there in a near miss.
pub(super) type Swaps<'a> = &'a [(&'a str, &'a str)];

#[rstest]
#[case::each_target_mills(
    r#"{"Spell":{"targets":[{"what":"Player","bounds":{"min":0,"max":{"Players":"EachPlayer"}}}],"effects":[{"RepeatEach":{"over":{"Target":0},"as":"each","effects":[{"Mill":{"who":{"Bound":"each"},"count":{"Half":{"of":{"Count":[{"OwnedBy":{"Bound":"each"}},{"In":"Library"}]},"up":false}}}}]}}]}}"#,
    "Any number of target players each mill half their library, rounded down.",
    &[
        ("Any number of target players each mill", "Each player mills"),
        ("target players", "target opponents"),
        ("rounded down", "rounded up"),
        ("their library", "your library"),
        (" each", ""),
    ],
    &[
        (r#""up":false"#, r#""up":true"#),
        (r#""who":{"Bound":"each"}"#, r#""who":"You""#),
        (r#"{"OwnedBy":{"Bound":"each"}}"#, r#"{"OwnedBy":"You"}"#),
        (r#""over":{"Target":0}"#, r#""over":"EachPlayer""#),
    ],
)]
#[case::each_target_may_search(
    r#"{"Spell":{"targets":[{"what":"Player","bounds":{"min":0,"max":{"Players":"EachPlayer"}}}],"effects":[{"RepeatEach":{"over":{"Target":0},"as":"player","effects":[{"May":{"who":{"Bound":"player"},"effects":[{"Search":{"who":{"Bound":"player"},"filter":[{"Supertype":"Basic"},{"Type":"Land"}],"as":"their_land"}},{"Move":{"what":{"Bound":"their_land"},"to":{"Battlefield":{"under":{"Bound":"player"}}}}},{"Shuffle":{"who":{"Bound":"player"}}}]}}]}}]}}"#,
    "Any number of target players may each search their library for a basic land card, put it onto the battlefield under their control, then shuffle.",
    &[
        ("may each", "each"),
        ("under their control", "under your control"),
        ("basic land", "land"),
        (", then shuffle", ""),
    ],
    &[
        (r#""under":{"Bound":"player"}"#, r#""under":"You""#),
        (r#""May":{"who":{"Bound":"player"}"#, r#""May":{"who":"You""#),
        (r#"{"Supertype":"Basic"},"#, ""),
    ],
)]
#[case::graveyards_of_targets(
    r#"{"Activated":{"cost":[{"Mana":"{2}"},"Tap","SacrificeSelf"],"targets":[{"what":"Player","bounds":{"min":0,"max":{"Players":"EachPlayer"}}}],"effects":[{"Exile":{"what":{"Each":[{"In":"Graveyard"},{"OwnedBy":{"Target":0}}]}}},{"Draw":{}}]}}"#,
    "{2}, {T}, Sacrifice this artifact: Exile any number of target players' graveyards. Draw a card.",
    &[
        ("players' graveyards", "players' hands"),
        ("any number of target players' graveyards", "target player's graveyard"),
        ("target players", "target opponents"),
        ("Draw a card", "Draw two cards"),
    ],
    &[
        (r#"{"In":"Graveyard"}"#, r#"{"In":"Hand"}"#),
        (r#"{"OwnedBy":{"Target":0}}"#, r#"{"OwnedBy":"You"}"#),
    ],
)]
#[case::a_pair_that_shares_a_type(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"},{"OwnedBy":"You"},{"In":"Graveyard"}]}},{"what":{"Another":{"what":{"Object":[{"Type":"Creature"},{"OwnedBy":"You"},{"In":"Graveyard"},{"SharesSubtype":{"Target":0}}]},"earlier":[0]}}}],"effects":[{"Move":{"what":{"Target":0},"to":"Hand"}},{"Move":{"what":{"Target":1},"to":"Hand"}}]}}"#,
    "Return two target creature cards that share a creature type from your graveyard to your hand.",
    &[
        ("two target", "three target"),
        ("that share a creature type ", ""),
        ("share a creature type", "share no creature types"),
        ("your graveyard", "a graveyard"),
        ("to your hand", "to the battlefield"),
    ],
    &[
        (r#"{"Move":{"what":{"Target":1},"to":"Hand"}}"#, r#"{"Move":{"what":{"Target":1},"to":"Exile"}}"#),
        (r#",{"SharesSubtype":{"Target":0}}"#, ""),
        (r#"{"SharesSubtype":{"Target":0}}"#, r#"{"Not":{"SharesSubtype":{"Target":0}}}"#),
    ],
)]
#[case::a_copy_of_every(
    r#"{"Spell":{"effects":[{"CreateToken":{"token":{"CopyOf":{"of":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"},{"Not":"Token"}]},"except":[{"RemoveSupertype":"Legendary"}]}}}}]}}"#,
    "For each nontoken creature you control, create a token that's a copy of that creature, except it isn't legendary.",
    &[
        ("nontoken ", ""),
        ("you control", "an opponent controls"),
        ("a token that's", "a tapped token that's"),
        (", except it isn't legendary", ""),
        ("For each", "For any"),
    ],
    &[
        (r#"{"ControlledBy":"You"}"#, r#"{"ControlledBy":"Opponents"}"#),
        (r#","except":[{"RemoveSupertype":"Legendary"}]"#, ""),
        (r#""Type":"Creature""#, r#""Type":"Artifact""#),
    ],
)]
#[case::exiled_face_down(
    r#"{"Activated":{"cost":[{"PayLife":1}],"effects":[{"ExileHidden":{"what":{"Each":[{"In":"Library"},{"OwnedBy":"You"},"TopOfLibrary"]},"sealed":true,"as":"exiled"}},{"DelayedTrigger":{"when":{"StepBegins":{"step":"End","whose":"You"}},"effects":[{"Move":{"what":{"Bound":"exiled"},"to":"Hand"}}]}}]}}"#,
    "Pay 1 life: Exile the top card of your library face down. Put that card into your hand at the beginning of your next end step.",
    &[
        (" face down", ""),
        ("top card", "top two cards"),
        ("your library", "target player's library"),
        ("your next end step", "the next end step"),
        ("Pay 1 life", "Pay 2 life"),
    ],
    &[
        (r#""sealed":true,"#, ""),
        (r#""whose":"You""#, r#""whose":"Opponents""#),
        (r#""to":"Hand""#, r#""to":"Graveyard""#),
    ],
)]
#[case::looked_at_as_long(
    r#"{"Triggered":{"when":{"DealsDamage":{"source":[{"Type":"Creature"},{"ControlledBy":"You"}],"to":"EachPlayer","combat":true}},"effects":[{"LookAtTop":{"who":"Triggering","as":"top"}},{"ExileHidden":{"what":{"Bound":"top"},"held":true}}]}}"#,
    "Whenever a creature you control deals combat damage to a player, exile the top card of that player's library face down. You may look at it for as long as it remains exiled.",
    &[
        (" You may look at it for as long as it remains exiled.", ""),
        ("that player's library", "your library"),
        (" face down", ""),
        ("remains exiled", "remains on the battlefield"),
    ],
    &[
        (r#","held":true"#, ""),
        (r#""who":"Triggering","#, ""),
        (r#""as":"top""#, r#""as":"top","count":2"#),
    ],
)]
#[case::others_only(
    r#"{"Activated":{"cost":"{3}","timing":"Sorcery","by":"Opponents","effects":[{"Destroy":{"what":"This"}}]}}"#,
    "{3}: Destroy this Aura. Only your opponents may activate this ability and only as a sorcery.",
    &[
        ("Only your opponents may activate this ability and only as a sorcery", "Activate only as a sorcery"),
        (" and only as a sorcery", ""),
        ("Only your opponents", "Only you"),
        ("{3}", "{2}"),
    ],
    &[
        (r#""by":"Opponents","#, ""),
        (r#""by":"Opponents""#, r#""by":"Anyone""#),
        (r#""timing":"Sorcery","#, ""),
    ],
)]
#[case::one_or_more_exiled(
    r#"{"Activated":{"cost":[{"Mana":"{1}{B}"},{"ExileFromGraveyard":{"filter":[{"Type":"Creature"}],"count":"X"}},{"XAtLeast":1}],"effects":[{"CreateToken":{"token":{"Sized":{"size":{"Times":{"by":2,"of":"X"}},"token":{"name":"Zombie Horror","colors":["Black"],"types":["Creature"],"subtypes":["Zombie","Horror"]}}},"tapped":true}}]}}"#,
    "{1}{B}, Exile one or more creature cards from your graveyard: Create a tapped X/X black Zombie Horror creature token, where X is twice the number of cards exiled this way.",
    &[
        ("one or more", "any number of"),
        ("your graveyard", "a graveyard"),
        ("creature cards", "land cards"),
        ("twice the number", "the number"),
        (", where X is twice the number of cards exiled this way", ""),
        ("exiled this way", "discarded this way"),
    ],
    &[
        (r#",{"XAtLeast":1}"#, ""),
        (r#""by":2"#, r#""by":3"#),
        (r#""ExileFromGraveyard""#, r#""Discard""#),
    ],
)]
#[case::and_one_more(
    r#"{"Activated":{"cost":[{"Mana":"{W}{W}{B}"},"Tap","SacrificeSelf",{"Sacrifice":{"filter":[{"Type":"Creature"}]}}],"timing":"Sorcery","effects":[{"Draw":{}}]}}"#,
    "{W}{W}{B}, {T}, Sacrifice this land and a creature you control: Draw a card. Activate only as a sorcery.",
    &[
        ("this land and a creature you control", "this land"),
        ("this land and a creature", "a creature"),
        ("and a creature", "or a creature"),
        ("a creature you", "two creatures you"),
        (" Activate only as a sorcery.", ""),
    ],
    &[
        (r#""SacrificeSelf","#, ""),
        (r#""Type":"Creature""#, r#""Type":"Artifact""#),
        (r#""timing":"Sorcery","#, ""),
    ],
)]
#[case::two_kinds_of_card(
    r#"{"Activated":{"cost":[{"Mana":"{1}"},"Tap",{"Discard":{"filter":[{"AnyOf":[{"Subtype":"Mountain"},{"Color":"Red"}]}]}}],"effects":[{"Draw":{}}]}}"#,
    "{1}, {T}, Discard a Mountain card or a red card: Draw a card.",
    &[
        (" or a red card", ""),
        ("a red card", "a black card"),
        ("Discard a", "Discard two"),
        ("or a red", "and a red"),
    ],
    &[
        (r#""Color":"Red""#, r#""Color":"Green""#),
        (r#"{"Discard":{"#, r#"{"RevealFromHand":{"#),
    ],
)]
#[case::when_and_if(
    r#"{"Activated":{"cost":"{R}","condition":{"All":[{"Compare":{"left":{"Count":[{"Type":"Creature"},{"Blocks":"This"}]},"op":"Ge","right":1}},{"Step":"DeclareBlockers"}]},"limit":"OncePerTurn","effects":[{"Continuous":{"affected":"This","mods":[{"ModifyPT":{"power":2,"toughness":0}}],"duration":"UntilEndOfTurn"}}]}}"#,
    "{R}: This creature gets +2/+0 until end of turn. Activate only during the declare blockers step, only if at least one creature is blocking this creature, and only once each turn.",
    &[
        ("declare blockers", "declare attackers"),
        (", and only once each turn", ""),
        ("at least one creature is", "at least two creatures are"),
        ("+2/+0", "+0/+2"),
    ],
    &[
        (r#","limit":"OncePerTurn""#, ""),
        (r#""DeclareBlockers""#, r#""DeclareAttackers""#),
        (r#"{"Blocks":"This"}"#, r#"{"ControlledBy":"You"}"#),
    ],
)]
#[case::the_other_turns(
    r#"{"Activated":{"cost":"{0}","condition":{"Not":{"Among":"ActivePlayer"}},"effects":[{"Move":{"what":"This","to":"Hand"}}]}}"#,
    "{0}: Return this land to its owner's hand. Activate only if it's not your turn.",
    &[
        ("it's not your turn", "it's your turn"),
        (" Activate only if it's not your turn.", ""),
        ("hand", "library"),
    ],
    &[
        (r#"{"Not":{"Among":"ActivePlayer"}}"#, r#""YourTurn""#),
        (r#""to":"Hand""#, r#""to":"Exile""#),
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

/// Holds that the clause is said by the data and by no near miss of the two.
pub(super) fn refused(data: &str, clause: &str, words: Swaps<'_>, rules: Swaps<'_>) {
    let whole = ability(data);
    assert!(clx_says(&whole, clause), "refused: {clause}");
    let mut accepted = Vec::new();
    for (from, to) in words {
        assert!(clause.contains(from), "{from} is not in: {clause}");
        let near = clause.replacen(from, to, 1);
        if clx_says(&whole, &near) {
            accepted.push(near);
        }
    }
    for (from, to) in rules {
        assert!(data.contains(from), "{from} is not in: {data}");
        let near = data.replacen(from, to, 1);
        let read = serde_json::from_str::<Ability>(&near);
        if read.is_ok_and(|near| clx_says(&near, clause)) {
            accepted.push(near);
        }
    }
    assert!(accepted.is_empty(), "accepted: {accepted:#?}");
}
