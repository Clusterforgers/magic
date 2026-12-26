//! Goal: a search of a player's graveyard, hand and library in one step for cards of the name of a target, of a card
//! chosen from a hand or of the card just exiled is written whole, with the shuffle and the draw for what left the hand;
//! another zone, number, player, name or count in the clause or in the data is refused.
use rstest::rstest;

use super::*;

/// The three zones of the player searched for any number of cards of the name, and all of them exiled.
fn searched(of: &str, name: &str, exiled: &str) -> String {
    format!(
        r#"{{"Search":{{"of":{of},"zone":"Graveyard","also":["Hand","Library"],"filter":[{{"SharesName":{name}}}],"count":{{"min":0,"max":null}},"as":"found"}}}},{{"Exile":{{"what":{{"Bound":"found"}}{exiled}}}}},{{"Shuffle":{{"who":{of}}}}}"#
    )
}

fn spell(target: &str, steps: &str) -> String {
    format!(r#"{{"Spell":{{"targets":[{{"what":{target}}}],"effects":[{steps}]}}}}"#)
}

/// What an exiled permanent's controller loses, and draws for.
fn ended() -> String {
    let owner = r#"{"ControllerOf":{"Target":0}}"#;
    let draw = r#"{"Draw":{"who":{"ControllerOf":{"Target":0}},"count":{"Count":[{"Is":{"Bound":"exiled"}},{"In":"Exile"},{"ArrivedFrom":"Hand"}]}}}"#;
    let steps = searched(owner, r#"{"Target":0}"#, r#","as":"exiled""#);
    spell(
        r#"{"Object":[{"AnyOf":[{"Type":"Creature"},{"Type":"Planeswalker"}]}]}"#,
        &format!(r#"{{"Exile":{{"what":{{"Target":0}}}}}},{steps},{draw}"#),
    )
}

/// What the hand shows, the card chosen from it, and the search for its name with or without that card exiled first.
fn shown(exiled_first: bool) -> String {
    let hand = r#"[{"OwnedBy":{"Target":0}},{"In":"Hand"}]"#;
    let first = if exiled_first {
        r#",{"Exile":{"what":{"Bound":"picked"},"as":"gone"}}"#
    } else {
        ""
    };
    let name = if exiled_first { "gone" } else { "picked" };
    let steps = searched(r#"{"Target":0}"#, &format!(r#"{{"Bound":"{name}"}}"#), "");
    spell(
        r#""Opponent""#,
        &format!(
            r#"{{"Reveal":{{"what":{{"Each":{hand}}}}}}},{{"Choose":{{"from":{{"Each":[{{"Not":{{"Type":"Land"}}}},{{"In":"Hand"}},{{"OwnedBy":{{"Target":0}}}}]}},"as":"picked"}}}}{first},{steps}"#
        ),
    )
}

/// A part of a text and what stands there in a near miss.
type Swaps<'a> = &'a [(&'a str, &'a str)];

const ZONES: Swaps<'_> = &[
    (r#"["Hand","Library"]"#, r#"["Library"]"#),
    (r#""max":null"#, r#""max":4"#),
    (r#""min":0"#, r#""min":1"#),
];

#[rstest]
#[case::a_permanent_and_a_draw(
    ended(),
    "Exile target creature or planeswalker. Search its controller's graveyard, hand, and library for any number of cards with the same name as that permanent and exile them. That player shuffles, then draws a card for each card exiled from their hand this way.",
    &[
        ("graveyard, hand, and library", "graveyard and library"),
        ("any number of", "all"),
        ("its controller's", "its owner's"),
        ("exiled from their hand", "exiled from their graveyard"),
        ("draws a card", "draws two cards"),
        ("That player shuffles", "Shuffle"),
    ],
    &[(r#"{"ArrivedFrom":"Hand"}"#, r#"{"ArrivedFrom":"Library"}"#), (r#"{"In":"Exile"},"#, "")],
)]
#[case::the_chosen_card(
    shown(false),
    "Target opponent reveals their hand. You choose a nonland card from it. Search that player's graveyard, hand, and library for any number of cards with the same name as the chosen card and exile them. Then that player shuffles.",
    &[
        ("the chosen card", "the exiled card"),
        ("that player's", "your"),
        ("same name", "same mana value"),
        (" Then that player shuffles.", ""),
    ],
    &[(r#"{"SharesName":{"Bound":"picked"}}"#, r#"{"Type":"Land"}"#)],
)]
#[case::the_exiled_card(
    shown(true),
    "Target opponent reveals their hand. You choose a nonland card from it and exile that card. Search that player's graveyard, hand, and library for any number of cards with the same name as the exiled card, exile those cards, then that player shuffles.",
    &[
        ("the exiled card", "a discarded card"),
        ("exile those cards", "discard those cards"),
        ("hand, and library", "hand, or library"),
    ],
    &[(r#"{"Bound":"found"}"#, r#"{"Bound":"gone"}"#)],
)]
fn a_name_is_searched_for_in_three_zones_at_once(
    #[case] data: String,
    #[case] clause: &str,
    #[case] texts: Swaps<'_>,
    #[case] others: Swaps<'_>,
) {
    let rules = ability(&data);
    assert!(clx_says(&rules, clause), "{clause}");
    for (word, instead) in texts {
        let near = clause.replacen(word, instead, 1);
        assert_ne!(near, clause);
        assert!(!clx_says(&rules, &near), "accepted: {near}");
    }
    for (part, instead) in ZONES.iter().chain(others) {
        let near = data.replace(part, instead);
        assert_ne!(near, data);
        assert!(!clx_says(&ability(&near), clause), "accepted: {near}");
    }
}
