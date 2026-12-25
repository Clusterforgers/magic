//! Goal: a card exiled from the top of the library that stays playable "until you exile another card with ~" is written as
//! printed in any ability, a near miss (a permission for this turn or for good, a cast in place of a play, two cards, a
//! card milled) is never written so, and only a permission over named cards may last that long.
use super::*;

const EXILES: &str = r#"{"ExileTop":{"as":"card"}}"#;
const PLAY: &str = r#","play":true"#;
const PERMISSION: &str = "ou may play that card until you exile another card with ~.";

/// The step that exiles and the permission over the card.
fn steps(exiles: &str, play: &str, duration: &str) -> String {
    format!(
        r#"{exiles},{{"Rule":{{"rule":{{"MayCast":{{"from":"Exile","only":{{"Bound":"card"}}{play}}}}},"duration":"{duration}"}}}}"#
    )
}

/// Whether the ability with these steps is written as the text.
fn says(steps: &str, frame: &str, text: &str) -> bool {
    let json = frame.replace("STEPS", steps);
    let ability = serde_json::from_str(&json).unwrap_or_else(|e| panic!("{json}: {e}"));
    written_variants(&ability)
        .iter()
        .any(|written| written == text)
}

const TAP: &str = r#"{"Activated":{"cost":["Tap"],"effects":[STEPS]}}"#;
const TAP_HEAD: &str = "{T}: Exile the top card of your library. Y";

#[rstest]
#[case::activated(TAP, TAP_HEAD)]
#[case::triggered(
    r#"{"Triggered":{"when":{"StepBegins":{"step":"End","whose":"You"}},"effects":[STEPS]}}"#,
    "At the beginning of your end step, exile the top card of your library. Y"
)]
#[case::optional(
    r#"{"Triggered":{"when":{"SpellCast":{"what":[],"by":"You"}},"effects":[{"May":{"effects":[STEPS]}}]}}"#,
    "Whenever you cast a spell, you may exile the top card of your library. If you do, y"
)]
fn clread17_a_card_is_playable_until_the_next_is_exiled(#[case] frame: &str, #[case] head: &str) {
    let steps = steps(EXILES, PLAY, "Clread17UntilExilesAnother");
    assert!(says(&steps, frame, &format!("{head}{PERMISSION}")));
}

#[rstest]
#[case::this_turn(EXILES, PLAY, "UntilEndOfTurn")]
#[case::for_good(EXILES, PLAY, "Forever")]
#[case::a_cast(EXILES, "", "Clread17UntilExilesAnother")]
#[case::two_cards(
    r#"{"ExileTop":{"count":2,"as":"card"}}"#,
    PLAY,
    "Clread17UntilExilesAnother"
)]
#[case::a_card_milled(
    r#"{"Mill":{"count":1,"as":"card"}}"#,
    PLAY,
    "Clread17UntilExilesAnother"
)]
fn clread17_a_near_miss_is_not_written_so(
    #[case] exiles: &str,
    #[case] play: &str,
    #[case] duration: &str,
) {
    let text = format!("{TAP_HEAD}{PERMISSION}");
    assert!(!says(&steps(exiles, play, duration), TAP, &text));
}
