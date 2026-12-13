//! Goal: the effects of a mode that had no writer (mo1a) are written as the card words them, and another player, number or verb is not their text.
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
