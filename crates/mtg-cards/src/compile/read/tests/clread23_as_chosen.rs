//! Goal: a target player whose quality is judged as the ability is activated is written in the printed words and read
//! back, for each amount compared; the same comparison judged again on resolution is not.
use rstest::rstest;

use crate::refs::Ref;

use super::super::r9w_players::clread23_as_chosen;

/// The players for whom `left op right` holds, `You` being the one tested and `Asker` the one who chooses.
fn among(who: &str, left: &str, op: &str, right: &str) -> Ref {
    serde_json::from_str(&format!(
        r#"{{"PlayersWhere":{{"who":"{who}","test":{{"Compare":{{"left":{left},"op":"{op}","right":{right}}}}}}}}}"#
    ))
    .unwrap()
}

const HAND: &str = r#"{"Count":[{"In":"Hand"},{"OwnedBy":"You"}]}"#;
const MY_HAND: &str = r#"{"Count":[{"In":"Hand"},{"OwnedBy":"Asker"}]}"#;
const GRAVE: &str = r#"{"Count":[{"Type":"Creature"},{"In":"Graveyard"},{"OwnedBy":"You"}]}"#;
const MY_GRAVE: &str = r#"{"Count":[{"Type":"Creature"},{"In":"Graveyard"},{"OwnedBy":"Asker"}]}"#;

fn plus(amount: &str, more: i32) -> String {
    format!(r#"{{"Sum":[{amount},{more}]}}"#)
}

#[rstest]
#[case::more_life(
    r#"{"Life":"You"}"#,
    "Gt",
    r#"{"Life":"Asker"}"#,
    "opponent who has more life than you do"
)]
#[case::less_life(
    r#"{"Life":"You"}"#,
    "Lt",
    r#"{"Life":"Asker"}"#,
    "opponent who has less life than you do"
)]
#[case::creatures(
    r#"{"Count":[{"Type":"Creature"},{"ControlledBy":"You"}]}"#,
    "Gt",
    r#"{"Count":[{"Type":"Creature"},{"ControlledBy":"Asker"}]}"#,
    "opponent who controls more creatures than you do"
)]
#[case::two_more_cards(HAND, "Ge", &plus(MY_HAND, 2), "opponent who has at least two more cards in hand than you do")]
#[case::two_fewer_cards(
    &plus(GRAVE, 2),
    "Le",
    MY_GRAVE,
    "opponent who has at least two fewer creature cards in their graveyard than you do"
)]
fn clread23_the_quality_is_said_as_the_ability_is_activated(
    #[case] left: &str,
    #[case] op: &str,
    #[case] right: &str,
    #[case] words: &str,
) {
    let said = clread23_as_chosen(&among("Opponents", left, op, right));
    assert_eq!(said, Some(format!("{words} as you activate this ability")));
}

#[rstest]
#[case::another_amount(HAND, "Gt", r#"{"Life":"Asker"}"#)]
#[case::another_zone(HAND, "Gt", MY_GRAVE)]
#[case::the_same_player(HAND, "Gt", HAND)]
#[case::one_more(HAND, "Ge", &plus(MY_HAND, 1))]
#[case::as_many(HAND, "Ge", MY_HAND)]
#[case::two_on_the_wrong_side(&plus(HAND, 2), "Ge", MY_HAND)]
#[case::a_number(HAND, "Gt", "3")]
fn clread23_a_near_comparison_has_no_words(
    #[case] left: &str,
    #[case] op: &str,
    #[case] right: &str,
) {
    assert_eq!(
        clread23_as_chosen(&among("Opponents", left, op, right)),
        None
    );
}

/// Whether a proposal of the ability is proved against the printed line.
fn proved(what: &str, text: &str) -> bool {
    let ability = serde_json::from_str(&format!(
        r#"{{"Activated":{{"cost":["Tap",{{"Mana":"{{W}}"}}],"targets":[{{"what":{what}}}],"effects":[{{"GainLife":{{"amount":3}}}}]}}}}"#
    ))
    .unwrap();
    crate::compile::written_variants(&ability)
        .iter()
        .any(|said| said == text)
}

#[test]
fn clread23_a_quality_judged_twice_is_not_said_so() {
    let test = serde_json::to_string(&among(
        "Opponents",
        r#"{"Life":"You"}"#,
        "Gt",
        r#"{"Life":"Asker"}"#,
    ))
    .unwrap();
    let printed = "{W}, {T}: Choose target opponent who has more life than you do as you activate this ability. You gain 3 life.";
    assert!(!proved(&format!(r#"{{"PlayerAmong":{test}}}"#), printed));
    assert!(!proved(r#""Opponent""#, printed));
}
