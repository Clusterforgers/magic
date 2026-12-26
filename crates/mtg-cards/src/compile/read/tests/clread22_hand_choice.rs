//! Goal: a card you may choose from a revealed hand is written with what follows either way, for each kind of card; the words are refused when the choice is forced or of more cards, another player pays for it, the steps of one way are done in the other, or a kind differs.
use super::*;

/// Whether some wording the checker accepts for the rules is the clause.
fn written(json: &str, clause: &str) -> bool {
    written_variants(&ability(json))
        .iter()
        .any(|wording| same_text(wording, clause))
}

/// A spell on target opponent: the reveal, a choice of `min` to `max` cards of the kind, then the ways.
fn spell(kind: &str, min: u32, max: u32, then: &str, otherwise: &str) -> String {
    format!(
        r#"{{"Spell":{{"targets":[{{"what":"Opponent"}}],"effects":[{{"Reveal":{{"what":{{"Each":[{{"In":"Hand"}},{{"OwnedBy":{{"Target":0}}}}]}}}}}},{{"Choose":{{"from":{{"Each":[{{"In":"Hand"}},{{"OwnedBy":{{"Target":0}}}},{kind}]}},"count":{{"min":{min},"max":{max}}},"as":"card"}}}},{{"If":{{"condition":{{"CountOf":{{"subject":{{"Bound":"card"}},"selector":[],"op":"Ge","right":1}}}},"then":[{then}]{otherwise}}}}}]}}}}"#
    )
}

const NONLAND: &str = r#"{"Not":{"Type":"Land"}}"#;
const CREATURE: &str = r#"{"Type":"Creature"}"#;
const DISCARD: &str = r#"{"Discard":{"who":{"Target":0},"filter":[{"Is":{"Bound":"card"}}]}}"#;
const DISCARD_AND_DRAW: &str = r#"{"Discard":{"who":{"Target":0},"filter":[{"Is":{"Bound":"card"}}]}},{"Draw":{"who":{"Target":0}}}"#;
const DISCARD_AND_YOU_DRAW: &str =
    r#"{"Discard":{"who":{"Target":0},"filter":[{"Is":{"Bound":"card"}}]}},{"Draw":{}}"#;
const YOU_DISCARD: &str = r#"{"Discard":{"filter":[{"Is":{"Bound":"card"}}]}}"#;
const TWO: &str = r#","otherwise":[{"Discard":{"who":{"Target":0},"count":2}}]"#;
const YOU_TWO: &str = r#","otherwise":[{"Discard":{"count":2}}]"#;

const PLAIN: &str = "Target opponent reveals their hand. You may choose a nonland card from it. If you do, that player discards that card.";
const DRAWS: &str = "Target opponent reveals their hand. You may choose a nonland card from it. If you do, that player discards that card, then draws a card.";
const OR_TWO: &str = "Target opponent reveals their hand. You may choose a nonland card from it. If you do, that player discards that card. If you don't, that player discards two cards.";
const OF_CREATURES: &str = "Target opponent reveals their hand. You may choose a creature card from it. If you do, that player discards that card.";

#[rstest]
#[case::plain(NONLAND, 0, 1, DISCARD, "", PLAIN, true)]
#[case::draws(NONLAND, 0, 1, DISCARD_AND_DRAW, "", DRAWS, true)]
#[case::or_two(NONLAND, 0, 1, DISCARD, TWO, OR_TWO, true)]
#[case::creatures(CREATURE, 0, 1, DISCARD, "", OF_CREATURES, true)]
#[case::another_kind(CREATURE, 0, 1, DISCARD, "", PLAIN, false)]
#[case::forced(NONLAND, 1, 1, DISCARD, "", PLAIN, false)]
#[case::two_cards(NONLAND, 0, 2, DISCARD, "", PLAIN, false)]
#[case::you_draw(NONLAND, 0, 1, DISCARD_AND_YOU_DRAW, "", DRAWS, false)]
#[case::no_card_drawn(NONLAND, 0, 1, DISCARD, "", DRAWS, false)]
#[case::a_card_drawn_unsaid(NONLAND, 0, 1, DISCARD_AND_DRAW, "", PLAIN, false)]
#[case::you_discard(NONLAND, 0, 1, YOU_DISCARD, "", PLAIN, false)]
#[case::the_other_way_unsaid(NONLAND, 0, 1, DISCARD, TWO, PLAIN, false)]
#[case::no_other_way(NONLAND, 0, 1, DISCARD, "", OR_TWO, false)]
#[case::you_discard_two(NONLAND, 0, 1, DISCARD, YOU_TWO, OR_TWO, false)]
fn a_card_may_be_chosen_from_a_revealed_hand(
    #[case] kind: &str,
    #[case] min: u32,
    #[case] max: u32,
    #[case] then: &str,
    #[case] otherwise: &str,
    #[case] clause: &str,
    #[case] expected: bool,
) {
    let rules = spell(kind, min, max, then, otherwise);
    let texts = written_variants(&ability(&rules));
    assert_eq!(written(&rules, clause), expected, "{texts:?}");
}
