//! Goal: a cost offered in place of the mana cost is a way of its own to cast the card when the card asks whether that very
//! cost was paid, and a `FreeCast` when no line asks, when a line asks about another cost or when the offer is no mana.
#![allow(clippy::unwrap_used)]

use mtg_cards::compile::compile;
use mtg_cards::support::{PrintedCard, PrintedFace};
use rstest::rstest;

#[rstest]
#[case::asked(
    "{1}{B}",
    "\nIf the {1}{B} cost was paid, an opponent draws a card.",
    r#"{"AltCast":{"way":"Alternative","cost":"{1}{B}"}}"#
)]
#[case::asked_of_a_larger_cost(
    "{2}{W}{W}",
    "\nIf the {2}{W}{W} cost was paid, draw a card.",
    r#"{"AltCast":{"way":"Alternative","cost":"{2}{W}{W}"}}"#
)]
#[case::never_asked("{1}{B}", "", r#"{"FreeCast":{"cost":"{1}{B}"}}"#)]
#[case::another_cost(
    "{1}{B}",
    "\nIf the {2}{B} cost was paid, an opponent draws a card.",
    r#"{"FreeCast":{"cost":"{1}{B}"}}"#
)]
#[case::kicked(
    "{1}{B}",
    "\nIf this spell was kicked, draw a card.",
    r#"{"FreeCast":{"cost":"{1}{B}"}}"#
)]
#[case::life(
    "3 life",
    "\nIf the {1}{B} cost was paid, draw a card.",
    r#"{"FreeCast":{"cost":[{"PayLife":3}]}}"#
)]
fn czh_the_offered_cost(#[case] cost: &str, #[case] question: &str, #[case] expected: &str) {
    let printed = PrintedCard {
        layout: "normal".into(),
        oracle_id: "00000000-0000-0000-0000-0000000c2b01".into(),
        name: "Test Mastery".into(),
        keywords: vec![],
        faces: vec![PrintedFace {
            name: "Test Mastery".into(),
            mana_cost: "{3}{B}".into(),
            type_line: "Instant".into(),
            oracle_text: format!(
                "You may pay {cost} rather than pay this spell's mana cost.{question}\nExile target creature."
            ),
            ..PrintedFace::default()
        }],
    };
    let compiled = compile(&printed);
    let card = compiled.card.unwrap();
    let (_, first) = card.abilities().next().unwrap();
    assert_eq!(serde_json::to_string(first).unwrap(), expected);
}
