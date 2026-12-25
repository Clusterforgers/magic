//! Goal: the cards put into graveyards this turn are written with the graveyard first and where they came from last,
//! from the battlefield or from anywhere, in one graveyard or in all, moved in every way the card says; a card of
//! another origin, another graveyard or another player's control is refused.
use super::*;

const CREATURES: &str = r#"{"Type":"Creature"}"#;
const ANYWHERE: &str = r#""ArrivedThisTurn""#;
const BATTLEFIELD: &str = r#"{"ArrivedFrom":"Battlefield"}"#;
const LIBRARY: &str = r#"{"ArrivedFrom":"Library"}"#;
const YOURS: &str = r#"{"OwnedBy":"You"},"#;
const THEIRS: &str = r#"{"OwnedBy":"Opponents"},"#;
const UNDER_YOU: &str = r#"{"Battlefield":{"under":"You"}}"#;

fn moved(owner: &str, origin: &str, to: &str) -> String {
    format!(
        r#"{{"Spell":{{"effects":[{{"Move":{{"what":{{"Each":[{CREATURES},{owner}{origin},{{"In":"Graveyard"}}]}},"to":{to}}}}}]}}}}"#
    )
}

#[rstest]
#[case::all_from_battlefield(
    "",
    BATTLEFIELD,
    UNDER_YOU,
    "Put onto the battlefield under your control all creature cards in all graveyards that were put there from the battlefield this turn.",
    true
)]
#[case::all_from_anywhere(
    "",
    ANYWHERE,
    UNDER_YOU,
    "Put onto the battlefield under your control all creature cards in all graveyards that were put there from anywhere this turn.",
    true
)]
#[case::of_opponents(
    THEIRS,
    BATTLEFIELD,
    UNDER_YOU,
    "Put onto the battlefield under your control all creature cards in your opponents' graveyards that were put there from the battlefield this turn.",
    true
)]
#[case::yours_to_hand(
    YOURS,
    ANYWHERE,
    r#""Hand""#,
    "Return to your hand all creature cards in your graveyard that were put there from anywhere this turn.",
    true
)]
#[case::battlefield_to_hand(
    YOURS,
    BATTLEFIELD,
    r#""Hand""#,
    "Return to your hand all creature cards in your graveyard that were put there from the battlefield this turn.",
    true
)]
#[case::anywhere_is_more(
    "",
    BATTLEFIELD,
    UNDER_YOU,
    "Put onto the battlefield under your control all creature cards in all graveyards that were put there from anywhere this turn.",
    false
)]
#[case::battlefield_is_less(
    "",
    ANYWHERE,
    UNDER_YOU,
    "Put onto the battlefield under your control all creature cards in all graveyards that were put there from the battlefield this turn.",
    false
)]
#[case::library_is_no_battlefield(
    "",
    LIBRARY,
    UNDER_YOU,
    "Put onto the battlefield under your control all creature cards in all graveyards that were put there from the battlefield this turn.",
    false
)]
#[case::only_opponents(
    THEIRS,
    ANYWHERE,
    UNDER_YOU,
    "Put onto the battlefield under your control all creature cards in all graveyards that were put there from anywhere this turn.",
    false
)]
#[case::only_yours(
    YOURS,
    ANYWHERE,
    UNDER_YOU,
    "Put onto the battlefield under your control all creature cards in all graveyards that were put there from anywhere this turn.",
    false
)]
#[case::their_owners_control(
    "",
    BATTLEFIELD,
    r#"{"Battlefield":{}}"#,
    "Put onto the battlefield under your control all creature cards in all graveyards that were put there from the battlefield this turn.",
    false
)]
#[case::tapped(
    "",
    BATTLEFIELD,
    r#"{"Battlefield":{"under":"You","tapped":true}}"#,
    "Put onto the battlefield under your control all creature cards in all graveyards that were put there from the battlefield this turn.",
    false
)]
#[case::all_for_yours(
    YOURS,
    ANYWHERE,
    r#""Hand""#,
    "Return to your hand all creature cards in all graveyards that were put there from anywhere this turn.",
    false
)]
fn clread15_cards_put_there_this_turn(
    #[case] owner: &str,
    #[case] origin: &str,
    #[case] to: &str,
    #[case] text: &str,
    #[case] same: bool,
) {
    let written = written_variants(&ability(&moved(owner, origin, to)))
        .iter()
        .any(|written| same_text(written, text));
    assert_eq!(written, same, "{text}");
}
