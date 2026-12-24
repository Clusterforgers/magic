//! Goal: a delayed trigger with a rule of its own (a condition, a target, an end of its time) is never written as the same
//! trigger without that rule, for each event it may wait for.
use super::*;

const END: &str = r#"{"StepBegins":{"step":"End"}}"#;
const UPKEEP: &str = r#"{"StepBegins":{"step":"Upkeep","whose":"You"}}"#;
const DIES: &str =
    r#"{"ZoneChange":{"what":[{"Is":{"Target":0}}],"from":"Battlefield","to":"Graveyard"}}"#;
const LEAVES: &str = r#"{"ZoneChange":{"what":[{"Is":{"Target":0}}],"from":"Battlefield"}}"#;
const CAST: &str = r#"{"SpellCast":{"by":"You"}}"#;
const CAST_OR_ACTIVATED: &str =
    r#"{"AnyOf":[{"SpellCast":{"by":"You"}},{"Did":{"action":"Activated","who":"You"}}]}"#;

/// The wordings of "untap target creature" with a delayed trigger that does this step.
fn written(when: &str, step: &str, turn: &str, rule: &str) -> Vec<String> {
    let json = format!(
        r#"{{"Spell":{{"targets":[{{"what":{{"Object":[{{"Type":"Creature"}}]}}}}],"effects":[{{"Untap":{{"what":{{"Target":0}}}}}},{{"DelayedTrigger":{{"when":{when},"effects":[{step}]{turn}{rule}}}}}]}}}}"#
    );
    written_variants(&serde_json::from_str(&json).expect("a spell"))
}

#[rstest]
fn a_rule_of_the_trigger_is_never_left_out(
    #[values(END, UPKEEP, DIES, LEAVES, CAST, CAST_OR_ACTIVATED)] when: &str,
    #[values(
        r#"{"Draw":{}}"#,
        r#"{"Sacrifice":{"filter":["This"]}}"#,
        r#"{"GainLife":{"amount":2}}"#
    )]
    step: &str,
    #[values("", r#","this_turn":true"#)] turn: &str,
    #[values(
        r#","intervening_if":{"Compare":{"left":{"Count":[{"Type":"Artifact"},{"ControlledBy":"You"}]},"op":"Ge","right":1}}"#,
        r#","targets":[{"what":"Player"}]"#,
        r#","until":"UntilYourNextTurn""#
    )]
    rule: &str,
) {
    let plain = written(when, step, turn, "");
    let ruled = written(when, step, turn, rule);
    let same: Vec<_> = ruled.iter().filter(|text| plain.contains(text)).collect();
    assert!(same.is_empty(), "{same:?}");
}

/// The table above compares wordings that exist.
#[rstest]
#[case::end(END, "")]
#[case::upkeep(UPKEEP, "")]
#[case::dies(DIES, r#","this_turn":true"#)]
#[case::cast(CAST, r#","this_turn":true"#)]
fn the_plain_trigger_is_written(#[case] when: &str, #[case] turn: &str) {
    assert_ne!(
        written(when, r#"{"Draw":{}}"#, turn, ""),
        Vec::<String>::new()
    );
}
