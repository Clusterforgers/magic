//! Goal: the effects of a mode that had no writer (mo1a) are written as the card words them (a target player scries, an exile whose card its owner may cast for {2} is airbend), and another player, number, cost, duration or verb is not their text.
use rstest::rstest;

use super::*;

/// Whether some wording the checker accepts for the rules is the clause.
fn written(json: &str, clause: &str) -> bool {
    written_variants(&ability(json))
        .iter()
        .any(|wording| same_text(wording, clause))
}

/// A spell of one targeted scry.
fn scry(target: &str, count: i32) -> String {
    format!(
        r#"{{"Spell":{{"targets":[{{"what":{target}}}],"effects":[{{"Scry":{{"who":{{"Target":0}},"count":{count}}}}}]}}}}"#
    )
}

#[rstest]
#[case::target_player(scry(r#""Player""#, 3), "Target player scries 3.", true)]
#[case::target_opponent(scry(r#""Opponent""#, 2), "Target opponent scries 2.", true)]
#[case::another_number(scry(r#""Player""#, 3), "Target player scries 2.", false)]
#[case::another_player(scry(r#""Player""#, 3), "Target opponent scries 3.", false)]
#[case::you_for_target(scry(r#""Player""#, 3), "Scry 3.", false)]
#[case::surveil_for_scry(scry(r#""Player""#, 3), "Target player surveils 3.", false)]
fn a_target_player_scries(#[case] json: String, #[case] clause: &str, #[case] wanted: bool) {
    assert_eq!(written(&json, clause), wanted, "{clause}");
}

/// A spell that exiles one target nonland permanent as `bound` and lets the card named `only` be cast for `cost` for as
/// long as `duration`.
fn exiled_for(bound: &str, only: &str, cost: &str, duration: &str) -> String {
    format!(
        r#"{{"Spell":{{"targets":[{{"what":{{"Object":[{{"Not":{{"Type":"Land"}}}}]}}}}],"effects":[{{"Exile":{{"what":{{"Target":0}},"as":"{bound}"}}}},{{"Rule":{{"rule":{{"MayCastRather":{{"only":{{"Bound":"{only}"}},"cost":"{cost}"}}}},"duration":"{duration}"}}}}]}}}}"#
    )
}

const AIRBEND: &str = "Airbend target nonland permanent.";

#[rstest]
#[case::airbend(exiled_for("airbent", "airbent", "{2}", "Forever"), AIRBEND, true)]
#[case::another_name(exiled_for("gone", "gone", "{2}", "Forever"), AIRBEND, true)]
#[case::another_cost(exiled_for("airbent", "airbent", "{3}", "Forever"), AIRBEND, false)]
#[case::for_a_turn(
    exiled_for("airbent", "airbent", "{2}", "UntilEndOfTurn"),
    AIRBEND,
    false
)]
#[case::another_card(exiled_for("airbent", "other", "{2}", "Forever"), AIRBEND, false)]
#[case::exile_alone(
    exiled_for("airbent", "airbent", "{2}", "Forever"),
    "Exile target nonland permanent.",
    false
)]
fn an_exile_castable_for_two_is_airbend(
    #[case] json: String,
    #[case] clause: &str,
    #[case] wanted: bool,
) {
    assert_eq!(written(&json, clause), wanted, "{clause}");
}
