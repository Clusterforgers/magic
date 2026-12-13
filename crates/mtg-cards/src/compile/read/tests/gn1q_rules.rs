//! Goal: triggered abilities of named sources that trigger an additional time and permanents tapped for mana that produce more read back as the printed clause, and other sources or factors do not.
use super::*;

/// Whether some wording the checker accepts for the rules is the clause.
fn written(json: &str, clause: &str) -> bool {
    written_variants(&ability(json))
        .iter()
        .any(|wording| same_text(wording, clause))
}

/// A rule of the game.
fn rule(rule: &str) -> String {
    format!(r#"{{"Rule":{{"rule":{rule}}}}}"#)
}

#[rstest]
#[case::equipped(
    r#"{"TriggerAgain":{"source":[{"Type":"Creature"},{"Is":"Attached"}]}}"#,
    "If a triggered ability of equipped creature triggers, that ability triggers an additional time."
)]
#[case::not_owned(
    r#"{"TriggerAgain":{"source":[{"ControlledBy":"You"},{"Not":{"OwnedBy":"You"}}]}}"#,
    "If a triggered ability of a permanent you control but don't own triggers, that ability triggers an additional time."
)]
#[case::shaman_or_wizard(r#"{"TriggerAgain":{"source":[{"AnyOf":[{"Subtype":"Shaman"},{"Not":{"AnyOf":[{"Not":{"Subtype":"Wizard"}},{"Not":"Other"}]}}]},{"ControlledBy":"You"}]}}"#, "If a triggered ability of a Shaman or another Wizard you control triggers, that ability triggers an additional time.")]
#[case::twice(
    r#"{"ManaProduced":{"what":[],"who":"You","change":{"Times":2}}}"#,
    "If you tap a permanent for mana, it produces twice as much of that mana instead."
)]
#[case::three_times(
    r#"{"ManaProduced":{"what":[],"who":"You","change":{"Times":3}}}"#,
    "If you tap a permanent for mana, it produces three times as much of that mana instead."
)]
#[case::basic_land(r#"{"ManaProduced":{"what":[{"Type":"Land"},{"Supertype":"Basic"}],"who":"You","change":{"Times":3}}}"#, "If you tap a basic land for mana, it produces three times as much of that mana instead.")]
fn rules_read_back(#[case] json: &str, #[case] clause: &str) {
    let json = rule(json);
    assert!(
        written(&json, clause),
        "{:?}",
        written_variants(&ability(&json))
    );
}

#[rstest]
#[case::other_factor(
    r#"{"ManaProduced":{"what":[],"who":"You","change":{"Times":2}}}"#,
    "If you tap a permanent for mana, it produces three times as much of that mana instead."
)]
#[case::owned(
    r#"{"TriggerAgain":{"source":[{"ControlledBy":"You"},{"OwnedBy":"You"}]}}"#,
    "If a triggered ability of a permanent you control but don't own triggers, that ability triggers an additional time."
)]
fn near_misses_do_not(#[case] json: &str, #[case] clause: &str) {
    assert!(!written(&rule(json), clause));
}

#[test]
fn a_copy_with_haste_and_dethrone_reads_back() {
    let json = r#"{"Replacement":{"when":{"Enters":{"what":["This"]}},"by":{"AsCopy":{"of":[{"Type":"Creature"}],"except":[{"AddKeyword":"Haste"},{"AddKeyword":"Dethrone"}]}}}}"#;
    assert!(written(
        json,
        "You may have ~ enter as a copy of any creature on the battlefield, except it has haste and dethrone."
    ));
}
