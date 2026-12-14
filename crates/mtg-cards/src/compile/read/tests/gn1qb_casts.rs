//! Goal: limits on the controller's own casts read back alone and as Fires of Invention's one sentence, and a limit of another player, count or order does not.
use super::*;

/// A limit on the casts of `who`.
fn limit(who: &str, cast: &str) -> Ability {
    ability(&format!(
        r#"{{"Rule":{{"rule":{{"Cant":{{"who":"{who}","action":{{"Cast":{cast}}}}}}}}}}}"#
    ))
}

const TURN: &str = r#"{"unless":"YourTurn"}"#;
const TWO: &str = r#"{"more_than":2}"#;

#[rstest]
#[case::turn("You", TURN, "You can cast spells only during your turn.", true)]
#[case::two("You", TWO, "You can cast no more than two spells each turn.", true)]
#[case::one(
    "You",
    r#"{"more_than":1}"#,
    "You can cast no more than one spell each turn.",
    true
)]
#[case::three_is_not_two(
    "You",
    r#"{"more_than":3}"#,
    "You can cast no more than two spells each turn.",
    false
)]
#[case::opponents("Opponents", TURN, "You can cast spells only during your turn.", false)]
fn a_cast_limit_reads_back(
    #[case] who: &str,
    #[case] cast: &str,
    #[case] clause: &str,
    #[case] expected: bool,
) {
    let rule = limit(who, cast);
    let texts = written_variants(&rule);
    assert_eq!(
        texts.iter().any(|text| same_text(text, clause)),
        expected,
        "{texts:?}"
    );
}

#[rstest]
#[case::fires("You", TURN, TWO, true)]
#[case::swapped("You", TWO, TURN, false)]
#[case::opponents("Opponents", TURN, TWO, false)]
fn two_limits_are_one_sentence(
    #[case] who: &str,
    #[case] first: &str,
    #[case] second: &str,
    #[case] expected: bool,
) {
    let clause = "You can cast spells only during your turn and you can cast no more than two spells each turn.";
    let texts = crate::compile::read::static_pair_texts(&limit(who, first), &limit(who, second));
    assert_eq!(
        texts.iter().any(|text| same_text(text, clause)),
        expected,
        "{texts:?}"
    );
}
