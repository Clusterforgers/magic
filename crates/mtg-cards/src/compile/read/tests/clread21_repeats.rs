//! Goal: a process repeated while a condition holds after it, or when its last act was done, is written "repeat this
//! process" (with "once" for two passes), for any steps and conditions the writers know; a step beside the repeat, another
//! bound, a repeat that may do nothing or asks, a flag set before another step or beside one, and other milled cards are
//! never written so. Counters put as a permanent is turned face up or enters are written so for that event alone.
use super::*;

/// The wordings of the ability of the JSON.
fn wordings(json: &str) -> Vec<String> {
    written_variants(&serde_json::from_str(json).unwrap_or_else(|e| panic!("{json}: {e}")))
}

/// Checks that the ability is written as the text exactly when it should be.
fn check(json: &str, text: &str, said: bool) {
    let all = wordings(json);
    assert_eq!(all.iter().any(|one| one == text), said, "{text}\n{all:#?}");
}

/// A spell that repeats the steps.
fn repeated(condition: &str, steps: &str, rest: &str) -> String {
    format!(
        r#"{{"Spell":{{"effects":[{{"RepeatWhile":{{"condition":{condition},"effects":[{steps}],{rest}}}}}]}}}}"#
    )
}

const ONCE_OR_MORE: &str = r#""most":1000,"at_least_once":true"#;
const LANDS: &str = r#"{"Compare":{"left":{"Count":[{"Type":"Land"},{"ControlledBy":"You"}]},"op":"Ge","right":8}}"#;

#[rstest]
#[case::as_long_as_it_holds(
    ONCE_OR_MORE,
    "Draw a card. If you control eight or more lands, repeat this process.",
    true
)]
#[case::two_passes(
    r#""most":2,"at_least_once":true"#,
    "Draw a card. If you control eight or more lands, repeat this process once.",
    true
)]
#[case::two_passes_are_not_all(
    r#""most":2,"at_least_once":true"#,
    "Draw a card. If you control eight or more lands, repeat this process.",
    false
)]
#[case::all_are_not_two_passes(
    ONCE_OR_MORE,
    "Draw a card. If you control eight or more lands, repeat this process once.",
    false
)]
#[case::three_passes(
    r#""most":3,"at_least_once":true"#,
    "Draw a card. If you control eight or more lands, repeat this process.",
    false
)]
#[case::perhaps_no_pass(
    r#""most":1000"#,
    "Draw a card. If you control eight or more lands, repeat this process.",
    false
)]
#[case::a_player_is_asked(
    r#""most":1000,"at_least_once":true,"ask":"You""#,
    "Draw a card. If you control eight or more lands, repeat this process.",
    false
)]
#[case::so_many_times(
    r#""most":1000,"at_least_once":true,"times":3"#,
    "Draw a card. If you control eight or more lands, repeat this process.",
    false
)]
fn clread21_a_repeat_with_a_condition(#[case] rest: &str, #[case] text: &str, #[case] said: bool) {
    check(&repeated(LANDS, r#"{"Draw":{}}"#, rest), text, said);
}

#[rstest]
#[case::before(r#"{"GainLife":{"amount":2}},"#, "")]
#[case::after("", r#",{"GainLife":{"amount":2}}"#)]
fn clread21_a_step_beside_the_repeat_is_no_part_of_the_process(
    #[case] before: &str,
    #[case] after: &str,
) {
    let json = format!(
        r#"{{"Spell":{{"effects":[{before}{{"RepeatWhile":{{"condition":{LANDS},"effects":[{{"Draw":{{}}}}],{ONCE_OR_MORE}}}}}{after}]}}}}"#
    );
    let all = wordings(&json);
    assert!(
        !all.iter().any(|text| text.contains("epeat this process")),
        "{all:#?}"
    );
}

/// The repeat of a pass whose last step sets the flag in its first branch.
fn flagged(then: &str, otherwise: &str, after: &str) -> String {
    repeated(
        r#"{"Compare":{"left":{"Bound":"again"},"op":"Eq","right":1}}"#,
        &format!(
            r#"{{"May":{{"effects":[{{"Discard":{{}}}}]}}}},{{"If":{{"condition":"Performed","then":[{then}],"otherwise":[{otherwise}]}}}}{after}"#
        ),
        ONCE_OR_MORE,
    )
}

const CLEAR: &str = r#"{"Let":{"as":"again","amount":0}}"#;
const SET: &str = r#"{"Let":{"as":"again","amount":1}}"#;
const DRAW: &str = r#"{"Draw":{}}"#;

#[rstest]
#[case::alone(&[SET], &[CLEAR], "", "You may discard a card. If you do, repeat this process.", true)]
#[case::after_a_step(&[DRAW, SET], &[CLEAR], "", "You may discard a card. If you do, draw a card and repeat this process.", true)]
#[case::the_step_is_said(&[DRAW, SET], &[CLEAR], "", "You may discard a card. If you do, repeat this process.", false)]
#[case::set_before_a_step(&[SET, DRAW], &[CLEAR], "", "You may discard a card. If you do, draw a card and repeat this process.", false)]
#[case::another_step_otherwise(&[SET], &[DRAW, CLEAR], "", "You may discard a card. If you do, repeat this process.", false)]
#[case::the_other_way_round(&[CLEAR], &[SET], "", "You may discard a card. If you do, repeat this process.", false)]
#[case::a_step_follows(&[SET], &[CLEAR], r#",{"Draw":{}}"#, "You may discard a card. If you do, repeat this process. Draw a card.", false)]
fn clread21_a_repeat_the_last_act_begins(
    #[case] then: &[&str],
    #[case] otherwise: &[&str],
    #[case] after: &str,
    #[case] text: &str,
    #[case] said: bool,
) {
    let json = flagged(&then.join(","), &otherwise.join(","), after);
    check(&json, text, said);
}

/// The condition that two of the cards bound to `milled`, each of the kind, share a color.
fn shares(milled: &str, kind: &str, least: u32) -> String {
    format!(
        r#"{{"CountOf":{{"subject":{{"Bound":"{milled}"}},"selector":[{kind}{{"Test":{{"left":{{"CountOf":{{"of":{{"Bound":"{milled}"}},"filter":[{kind}{{"SharesColor":"Candidate"}}]}}}},"op":"Ge","right":{least}}}}}],"op":"Ge","right":1}}}}"#
    )
}

const NONLAND: &str = r#"{"Not":{"Type":"Land"}},"#;

#[rstest]
#[case::cards("", 2, "two cards", true)]
#[case::nonland_cards(NONLAND, 2, "two nonland cards", true)]
#[case::the_kind_is_said(NONLAND, 2, "two cards", false)]
#[case::no_kind_is_invented("", 2, "two nonland cards", false)]
#[case::three_cards("", 3, "two cards", false)]
fn clread21_milled_cards_that_share_a_color(
    #[case] kind: &str,
    #[case] least: u32,
    #[case] who: &str,
    #[case] said: bool,
) {
    let json = repeated(
        &shares("milled", kind, least),
        r#"{"Mill":{"count":2,"as":"milled"}}"#,
        ONCE_OR_MORE,
    );
    let text = format!(
        "Mill two cards. If {who} that share a color were milled this way, repeat this process."
    );
    check(&json, &text, said);
}

/// Counters the permanent gets in place of an event.
fn counters(when: &str, count: &str) -> String {
    format!(
        r#"{{"Replacement":{{"when":{when},"by":{{"WithCounters":{{"counter":"+1/+1","count":{count}}}}}}}}}"#
    )
}

const FACE_UP: &str = r#"{"TurnedFaceUp":{"what":["This"]}}"#;
const ENTERS: &str = r#"{"Enters":{"what":["This"]}}"#;
const OTHERS: &str = r#"{"Count":[{"Type":"Creature"},{"ControlledBy":"You"},"Other"]}"#;

#[rstest]
#[case::face_up(
    FACE_UP,
    "5",
    "As ~ is turned face up, put five +1/+1 counters on it.",
    true
)]
#[case::one(
    FACE_UP,
    "1",
    "As ~ is turned face up, put a +1/+1 counter on it.",
    true
)]
#[case::another_number(
    FACE_UP,
    "4",
    "As ~ is turned face up, put five +1/+1 counters on it.",
    false
)]
#[case::by_a_count(
    FACE_UP,
    OTHERS,
    "As ~ is turned face up, put X +1/+1 counters on it, where X is the number of other creatures you control.",
    true
)]
#[case::entering(
    ENTERS,
    OTHERS,
    "As ~ enters, put X +1/+1 counters on it, where X is the number of other creatures you control.",
    true
)]
#[case::entering_is_not_face_up(
    ENTERS,
    "5",
    "As ~ is turned face up, put five +1/+1 counters on it.",
    false
)]
#[case::face_up_is_not_entering(FACE_UP, "5", "~ enters with five +1/+1 counters on it.", false)]
#[case::another_creature(
    r#"{"TurnedFaceUp":{"what":[{"Type":"Creature"}]}}"#,
    "5",
    "As ~ is turned face up, put five +1/+1 counters on it.",
    false
)]
fn clread21_counters_put_as_it_is_turned_face_up(
    #[case] when: &str,
    #[case] count: &str,
    #[case] text: &str,
    #[case] said: bool,
) {
    check(&counters(when, count), text, said);
}
