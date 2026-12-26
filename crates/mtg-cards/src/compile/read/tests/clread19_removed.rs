//! Goal: a step that removes every counter of a kind, and the steps that count what it removed ("that many", "that much", "for each ... removed this way"), read back as the card says them on any object, and never with another kind, number, object or place of the counters.
use super::*;

/// Whether some wording the checker accepts for the rules is the clause.
fn written(json: &str, clause: &str) -> bool {
    written_variants(&ability(json))
        .iter()
        .any(|wording| same_text(wording, clause))
}

/// The removal of every counter of the kind from the object.
fn all(from: &str, kind: &str) -> String {
    format!(
        r#"{{"RemoveCounters":{{"from":{from},"counter":{kind},"count":{{"Counters":{{"on":{from},"counter":{kind}}}}}}}}}"#
    )
}

/// The trigger of your first main phase with the steps.
fn main_phase(steps: &[String]) -> String {
    format!(
        r#"{{"Triggered":{{"when":{{"StepBegins":{{"step":"Main1","whose":"You"}}}},"effects":[{}]}}}}"#,
        steps.join(",")
    )
}

/// The spell with one target creature you control and the steps.
fn on_your_creature(steps: &[String]) -> String {
    format!(
        r#"{{"Spell":{{"targets":[{{"what":{{"Object":[{{"Type":"Creature"}},{{"ControlledBy":"You"}}]}}}}],"effects":[{}]}}}}"#,
        steps.join(",")
    )
}

const TARGET: &str = r#"{"Target":0}"#;
const PLUS: &str = r#""+1/+1""#;
const CHARGE: &str = r#""charge""#;
const DRAW: &str = r#"{"Draw":{"count":{"R110RemovedThisWay":"+1/+1"}}}"#;
const GAIN: &str = r#"{"GainLife":{"amount":{"R110RemovedThisWay":"+1/+1"}}}"#;
const ANY_COLOR: &str =
    r#"{"AddMana":{"mana":{"AnyCombination":{"count":{"R110RemovedThisWay":"charge"}}}}}"#;
const COLORLESS: &str =
    r#"{"AddMana":{"mana":{"Fixed":["Colorless"]},"times":{"R110RemovedThisWay":"charge"}}}"#;

#[rstest]
#[case::draws(
    DRAW,
    "Remove all +1/+1 counters from target creature you control. Draw that many cards."
)]
#[case::life(
    GAIN,
    "Remove all +1/+1 counters from target creature you control. You gain that much life."
)]
fn the_number_removed_is_that_many(#[case] step: &str, #[case] clause: &str) {
    let rules = on_your_creature(&[all(TARGET, PLUS), step.to_owned()]);
    assert!(
        written(&rules, clause),
        "{:?}",
        written_variants(&ability(&rules))
    );
}

#[rstest]
#[case::any_color(
    ANY_COLOR,
    "Add one mana of any color for each charge counter removed this way."
)]
#[case::colorless(COLORLESS, "Add {C} for each charge counter removed this way.")]
fn mana_for_each_counter_removed(#[case] step: &str, #[case] mana: &str) {
    let clause = format!(
        "At the beginning of your first main phase, remove all charge counters from ~. {mana}"
    );
    let rules = main_phase(&[all(r#""This""#, CHARGE), step.to_owned()]);
    assert!(
        written(&rules, &clause),
        "{:?}",
        written_variants(&ability(&rules))
    );
}

#[rstest]
#[case::another_kind(
    "Remove all -1/-1 counters from target creature you control. Draw that many cards."
)]
#[case::one_counter(
    "Remove a +1/+1 counter from target creature you control. Draw that many cards."
)]
#[case::every_kind("Remove all counters from target creature you control. Draw that many cards.")]
#[case::another_object("Remove all +1/+1 counters from target creature. Draw that many cards.")]
#[case::the_source("Remove all +1/+1 counters from ~. Draw that many cards.")]
#[case::one_card("Remove all +1/+1 counters from target creature you control. Draw a card.")]
#[case::life(
    "Remove all +1/+1 counters from target creature you control. You gain that much life."
)]
fn another_kind_number_or_object_does_not_read(#[case] clause: &str) {
    let rules = on_your_creature(&[all(TARGET, PLUS), DRAW.to_owned()]);
    assert!(!written(&rules, clause), "{clause}");
}

#[rstest]
#[case::counted_as_another_kind(&[all(TARGET, CHARGE), DRAW.to_owned()])]
#[case::one_removed(&[
    r#"{"RemoveCounters":{"from":{"Target":0},"counter":"+1/+1"}}"#.to_owned(),
    DRAW.to_owned(),
])]
#[case::counted_on_another_object(&[
    r#"{"RemoveCounters":{"from":{"Target":0},"counter":"+1/+1","count":{"Counters":{"on":"This","counter":"+1/+1"}}}}"#.to_owned(),
    DRAW.to_owned(),
])]
#[case::counted_before(&[DRAW.to_owned(), all(TARGET, PLUS)])]
#[case::removed_twice(&[all(TARGET, PLUS), DRAW.to_owned(), all(TARGET, PLUS)])]
#[case::the_counters_on_the_source(&[
    all(TARGET, PLUS),
    r#"{"Draw":{"count":{"Counters":{"on":"This","counter":"+1/+1"}}}}"#.to_owned(),
])]
fn another_run_of_steps_is_not_that_many(#[case] steps: &[String]) {
    let rules = on_your_creature(steps);
    let clause =
        "Remove all +1/+1 counters from target creature you control. Draw that many cards.";
    assert!(!written(&rules, clause));
}

#[test]
fn a_cost_that_removes_counters_too_has_no_words_for_the_number() {
    let rules = format!(
        r#"{{"Activated":{{"cost":["Tap",{{"RemoveCounters":{{"counter":"charge","count":1}}}}],"effects":[{},{COLORLESS}]}}}}"#,
        all(r#""This""#, CHARGE)
    );
    assert!(
        written_variants(&ability(&rules))
            .iter()
            .all(|wording| !wording.contains("removed this way"))
    );
}
