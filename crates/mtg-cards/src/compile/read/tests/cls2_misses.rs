//! Goal: "an opponent controls no X" is true once one opponent has none, and "a commander you own" is the player's pick;
//! the counts over all opponents together, the greatest value and the neighbouring wordings are refused.
use super::czb_toward::{Swaps, refused};
use super::*;

#[rstest]
#[case::the_commander_chosen(
    r#"{"Spell":{"effects":[{"Choose":{"from":{"Each":["Commander",{"OwnedBy":"You"},{"AnyOf":[{"In":"Battlefield"},{"In":"Command"}]}]},"as":"commander"}},{"Draw":{"count":{"Stat":{"of":{"Bound":"commander"},"stat":"ManaValue"}}}},{"LoseLife":{"amount":{"Stat":{"of":{"Bound":"commander"},"stat":"ManaValue"}}}}]}}"#,
    "You draw X cards and you lose X life, where X is the mana value of a commander you own on the battlefield or in the command zone.",
    &[
        ("the mana value", "the greatest mana value"),
        ("you own", "you control"),
        ("mana value", "power"),
        (" or in the command zone", ""),
    ],
    &[
        (
            r#"{"Stat":{"of":{"Bound":"commander"},"stat":"ManaValue"}}"#,
            r#"{"Greatest":{"of":["Commander",{"OwnedBy":"You"},{"AnyOf":[{"In":"Battlefield"},{"In":"Command"}]}],"stat":"ManaValue"}}"#,
        ),
        (r#""stat":"ManaValue""#, r#""stat":"Power""#),
        (r#",{"In":"Command"}"#, ""),
        (r#""as":"commander""#, r#""as":"commander","who":"Opponents""#),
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

/// The least number of basic lands one opponent controls is none.
const LACKS: &str = r#"{"CostModifier":{"applies_to":["This"],"change":"Reduce","mana":"{1}","condition":{"Compare":{"left":{"Smallest":{"who":"Opponents","of":[{"Type":"Land"},{"Supertype":"Basic"},{"ControlledBy":"You"}]}},"op":"Eq","right":0}}}}"#;

#[rstest]
#[case::one_opponent("an opponent controls no basic lands", true)]
#[case::none_of_them("no opponent controls a basic land", false)]
#[case::all_together("your opponents control no basic lands", false)]
#[case::each_of_them("each opponent controls no basic lands", false)]
#[case::you("you control no basic lands", false)]
#[case::one_has_some("an opponent controls a basic land", false)]
#[case::any_land("an opponent controls no lands", false)]
fn one_opponent_without_a_kind_is_said_of_one(#[case] condition: &str, #[case] same: bool) {
    let text = format!("This spell costs {{1}} less to cast if {condition}.");
    let read = clause(&text, ClauseKind::Static, false);
    assert_eq!(read == Some(ability(LACKS)), same, "{read:?}");
}
