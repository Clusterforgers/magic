//! Goal: a card exiled from a revealed hand or a graveyard is written as printed, with and without the leave to cast it, and
//! a near miss (nothing or another hand revealed, one zone alone, another zone, another fate) is never written so.
use super::*;

const OR_HAND: &str = "Target opponent reveals their hand. You choose a nonland card from that player's graveyard or hand and exile it.";
const REVEAL: &str = r#"{"Reveal":{"what":{"Each":[{"OwnedBy":{"Target":0}},{"In":"Hand"}]}}},"#;
const EITHER: &str = r#"{"AnyOf":[{"In":"Hand"},{"In":"Graveyard"}]}"#;
const EXILE: &str = r#"{"Exile":{"what":{"Bound":"picked"},"as":"gone"}}"#;

fn written(reveal: &str, zones: &str, fate: &str) -> Vec<String> {
    let json = format!(
        r#"{{"Spell":{{"targets":[{{"what":"Opponent"}}],"effects":[{reveal}{{"Choose":{{"from":{{"Each":[{{"Not":{{"Type":"Land"}}}},{zones},{{"OwnedBy":{{"Target":0}}}}]}},"as":"picked"}}}},{fate}]}}}}"#
    );
    written_variants(&serde_json::from_str(&json).expect("a spell"))
}

#[rstest]
#[case::exiled("", "")]
#[case::and_cast(
    r#","spend_as":"AnyColor""#,
    " You may cast that card for as long as it remains exiled, and you may spend mana as though it were mana of any color to cast that spell."
)]
fn a_card_from_either_zone_is_exiled(#[case] spend: &str, #[case] leave: &str) {
    let rule = format!(
        r#",{{"Rule":{{"rule":{{"MayCast":{{"from":"Exile","only":{{"Bound":"gone"}}{spend}}}}},"duration":"Forever"}}}}"#
    );
    let fate = if leave.is_empty() {
        EXILE.to_owned()
    } else {
        format!("{EXILE}{rule}")
    };
    let said = written(REVEAL, EITHER, &fate);
    assert!(said.contains(&format!("{OR_HAND}{leave}")), "{said:?}");
}

#[rstest]
#[case::nothing_is_revealed("", EITHER, EXILE)]
#[case::your_hand_is_revealed(
    r#"{"Reveal":{"what":{"Each":[{"OwnedBy":"You"},{"In":"Hand"}]}}},"#,
    EITHER,
    EXILE
)]
#[case::the_hand_alone(REVEAL, r#"{"In":"Hand"}"#, EXILE)]
#[case::the_library_too(
    REVEAL,
    r#"{"AnyOf":[{"In":"Hand"},{"In":"Graveyard"},{"In":"Library"}]}"#,
    EXILE
)]
#[case::it_is_taken(REVEAL, EITHER, r#"{"Move":{"what":{"Bound":"picked"},"to":"Hand"}}"#)]
fn a_near_miss_is_not_written_so(#[case] reveal: &str, #[case] zones: &str, #[case] fate: &str) {
    let said = written(reveal, zones, fate);
    assert!(
        !said.iter().any(|text| text.starts_with(OR_HAND)),
        "{said:?}"
    );
}
