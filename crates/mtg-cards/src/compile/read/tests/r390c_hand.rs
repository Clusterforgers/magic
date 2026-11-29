//! Goal: "enters from anywhere other than your hand" (also "your graveyard") reads into a zone change that names the zone's owner and writes back as the same text; a hand of no named owner, another player's zone, another zone and a loose "or" never read or write as "your hand".
use super::*;

const LAND: &str = r#"[{"Type":"Land"},{"ControlledBy":"You"}]"#;
const DRAW: &str = r#"[{"Draw":{}}]"#;

fn enters_but(what: &str, except: &str, owner: Option<&str>) -> String {
    let owner = owner.map_or_else(String::new, |who| format!(r#","owner":"{who}""#));
    format!(
        r#"{{"Triggered":{{"when":{{"ZoneChangeExcept":{{"what":{what},"except":"{except}"{owner},"to":"Battlefield"}}}},"effects":{DRAW}}}}}"#
    )
}

#[rstest]
#[case::a_land_you_control_from_anywhere_but_your_hand(
    "Whenever a land you control enters from anywhere other than your hand, draw a card.",
    enters_but(LAND, "Hand", Some("You"))
)]
#[case::the_card_itself(
    "When ~ enters from anywhere other than your hand, draw a card.",
    enters_but(r#"["This"]"#, "Hand", Some("You"))
)]
#[case::from_anywhere_but_your_graveyard(
    "Whenever a land you control enters from anywhere other than your graveyard, draw a card.",
    enters_but(LAND, "Graveyard", Some("You"))
)]
fn reads_and_writes_back(#[case] text: &str, #[case] json: String) {
    reads_as(text, ClauseKind::Triggered, false, &json);
}

#[rstest]
#[case::any_hand(
    "Whenever a land you control enters from anywhere other than a hand, draw a card."
)]
#[case::an_opponents_hand(
    "Whenever a land you control enters from anywhere other than an opponent's hand, draw a card."
)]
#[case::your_library(
    "Whenever a land you control enters from anywhere other than your library, draw a card."
)]
#[case::your_exile(
    "Whenever a land you control enters from anywhere other than your exile, draw a card."
)]
#[case::two_zones(
    "Whenever a land you control enters from anywhere other than your hand or your graveyard, draw a card."
)]
#[case::a_hand_or_exile(
    "Whenever a land you control enters from anywhere other than your hand or exile, draw a card."
)]
#[case::no_zone("Whenever a land you control enters from anywhere other than, draw a card.")]
#[case::your_alone(
    "Whenever a land you control enters from anywhere other than your, draw a card."
)]
#[case::a_graveyard_without_its_owner(
    "Whenever a land you control enters from anywhere other than a graveyard, draw a card."
)]
fn near_misses_stay_unread(#[case] text: &str) {
    assert_eq!(clause(text, ClauseKind::Triggered, false), None, "{text}");
}

// The hand's owner is part of the wording: "your hand" is written only for a zone that names you.
#[rstest]
#[case::no_owner(enters_but(LAND, "Hand", None))]
#[case::an_opponents_hand(enters_but(LAND, "Hand", Some("Opponents")))]
#[case::your_library(enters_but(LAND, "Library", Some("You")))]
fn another_owner_is_not_your_hand(#[case] json: String) {
    for written in written_variants(&ability(&json)) {
        assert!(!written.contains("your hand"), "{written}");
    }
}
