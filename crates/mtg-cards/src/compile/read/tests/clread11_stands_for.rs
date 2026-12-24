//! Goal: counters distributed among targets and any number of permanents chosen for one step are written as printed in
//! every kind of ability, and a near miss of each (another number of targets, the same number on each target, a choice of
//! at least one, a choice from a hand, a name two steps read, a targeted group) is never written so.
use super::*;

/// The wordings of the ability of the JSON.
fn wordings(json: &str) -> Vec<String> {
    written_variants(&serde_json::from_str(json).expect("an ability"))
}

/// Some way an ability holds targets and steps: a spell, a trigger or a loyalty ability, with the words before them.
fn held(kind: &str, targets: &str, effects: &str) -> (String, &'static str) {
    let (head, before) = match kind {
        "loyalty" => (r#""cost":{"Plus":1},"#, "+1: "),
        "trigger" => (
            r#""when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"#,
            "When ~ enters, ",
        ),
        _ => ("", ""),
    };
    let name = match kind {
        "loyalty" => "Loyalty",
        "trigger" => "Triggered",
        _ => "Spell",
    };
    let targets = if targets.is_empty() {
        String::new()
    } else {
        format!(r#""targets":[{targets}],"#)
    };
    (
        format!(r#"{{"{name}":{{{head}{targets}"effects":[{effects}]}}}}"#),
        before,
    )
}

/// Whether the ability of the kind is written as the text after the words before its steps.
fn says(kind: &str, targets: &str, effects: &str, text: &str) -> bool {
    let (json, before) = held(kind, targets, effects);
    let text = if kind == "trigger" {
        format!("{before}{}{}", text[..1].to_lowercase(), &text[1..])
    } else {
        format!("{before}{text}")
    };
    wordings(&json).contains(&text)
}

const YOURS: &str = r#"{"Type":"Creature"},{"ControlledBy":"You"}"#;
const DIVIDED: &str = r#"{"PutCounters":{"on":{"Target":0},"counter":"+1/+1","count":"Divided"}}"#;

#[rstest]
#[case::one_two_or_three(
    1,
    "3",
    3,
    "Distribute three +1/+1 counters among one, two, or three target creatures you control."
)]
#[case::one_or_two(
    1,
    "2",
    2,
    "Distribute two +1/+1 counters among one or two target creatures you control."
)]
#[case::as_many_as_counters(
    0,
    "4",
    4,
    "Distribute four +1/+1 counters among any number of target creatures you control."
)]
#[case::up_to(
    0,
    "3",
    5,
    "Distribute five +1/+1 counters among up to three target creatures you control."
)]
#[case::no_limit(
    0,
    "null",
    7,
    "Distribute seven +1/+1 counters among any number of target creatures you control."
)]
fn counters_are_distributed_among_targets(
    #[case] min: u32,
    #[case] max: &str,
    #[case] total: u32,
    #[case] text: &str,
    #[values("spell", "trigger", "loyalty")] kind: &str,
) {
    let target = format!(
        r#"{{"what":{{"Object":[{YOURS}]}},"bounds":{{"min":{min},"max":{max}}},"divide":{total}}}"#
    );
    assert!(
        says(kind, &target, DIVIDED, text),
        "{:?}",
        wordings(&held(kind, &target, DIVIDED).0)
    );
}

#[rstest]
#[case::fewer_targets_than_counters(
    r#""bounds":{"min":0,"max":3},"divide":4"#,
    DIVIDED,
    "any number of target"
)]
#[case::at_least_one_is_not_any_number(
    r#""bounds":{"min":1,"max":3},"divide":3"#,
    DIVIDED,
    "any number of target"
)]
#[case::none_is_not_one(
    r#""bounds":{"min":0,"max":3},"divide":3"#,
    DIVIDED,
    "one, two, or three"
)]
#[case::the_number_on_each(
    r#""bounds":{"min":0,"max":3}"#,
    r#"{"PutCounters":{"on":{"Target":0},"counter":"+1/+1","count":3}}"#,
    "istribute"
)]
fn another_division_is_not_said_so(#[case] rest: &str, #[case] effect: &str, #[case] words: &str) {
    let target = format!(r#"{{"what":{{"Object":[{YOURS}]}},{rest}}}"#);
    for kind in ["spell", "trigger", "loyalty"] {
        let written = wordings(&held(kind, &target, effect).0);
        assert!(
            written.iter().all(|text| !text.contains(words)),
            "{written:?}"
        );
    }
}

/// A choice from a group with this count, bound to a name, and a step on the name.
fn choice(group: &str, count: &str, step: &str) -> String {
    format!(r#"{{"Choose":{{"from":{{"Each":[{group}]}},"count":{count},"as":"some"}}}},{step}"#)
}

const EQUIPMENT: &str = r#"{"Subtype":"Equipment"},{"ControlledBy":"You"}"#;
const ALL: &str = r#"{"min":0,"max":{"Count":[{"Subtype":"Equipment"},{"ControlledBy":"You"}]}}"#;
const ATTACH: &str = r#"{"Attach":{"what":{"Bound":"some"},"to":{"Target":0}}}"#;
const HOST: &str = r#"{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"You"}]}}"#;

#[rstest]
#[case::all_counted(EQUIPMENT, ALL, "Equipment")]
#[case::no_limit(EQUIPMENT, r#"{"min":0,"max":null}"#, "Equipment")]
#[case::two_kinds(
    r#"{"AnyOf":[{"Subtype":"Aura"},{"Subtype":"Equipment"}]},{"ControlledBy":"You"}"#,
    r#"{"min":0,"max":null}"#,
    "Auras and Equipment"
)]
fn any_number_is_chosen_for_one_step(
    #[case] group: &str,
    #[case] count: &str,
    #[case] noun: &str,
    #[values("spell", "trigger", "loyalty")] kind: &str,
    #[values(false, true)] optional: bool,
) {
    let mut effects = choice(group, count, ATTACH);
    if optional {
        effects = format!(r#"{{"May":{{"effects":[{effects}]}}}}"#);
    }
    let may =
        format!("You may attach any number of {noun} you control to target creature you control.");
    let bare = format!("Attach any number of {noun} you control to target creature you control.");
    let written = wordings(&held(kind, HOST, &effects).0);
    assert!(says(kind, HOST, &effects, &may), "{written:?}");
    assert_eq!(says(kind, HOST, &effects, &bare), !optional, "{written:?}");
}

#[rstest]
#[case::at_least_one(EQUIPMENT, r#"{"min":1,"max":null}"#, ATTACH)]
#[case::up_to_two(EQUIPMENT, r#"{"min":0,"max":2}"#, ATTACH)]
#[case::as_many_as_another_group(
    EQUIPMENT,
    r#"{"min":0,"max":{"Count":[{"Type":"Creature"},{"ControlledBy":"You"}]}}"#,
    ATTACH
)]
#[case::from_the_hand(
    r#"{"Subtype":"Equipment"},{"OwnedBy":"You"},{"In":"Hand"}"#,
    r#"{"min":0,"max":null}"#,
    ATTACH
)]
#[case::a_second_step_reads_the_name(
    EQUIPMENT,
    r#"{"min":0,"max":null}"#,
    r#"{"Attach":{"what":{"Bound":"some"},"to":{"Target":0}}},{"Untap":{"what":{"Bound":"some"}}}"#
)]
fn another_choice_is_not_said_so(#[case] group: &str, #[case] count: &str, #[case] step: &str) {
    for kind in ["spell", "trigger"] {
        let written = wordings(&held(kind, HOST, &choice(group, count, step)).0);
        assert!(
            written
                .iter()
                .all(|text| !text.contains("ttach any number of")),
            "{written:?}"
        );
    }
}

#[test]
fn a_targeted_group_keeps_its_word() {
    let targets =
        format!(r#"{HOST},{{"what":{{"Object":[{EQUIPMENT}]}},"bounds":{{"min":0,"max":null}}}}"#);
    let step = r#"{"Attach":{"what":{"Target":1},"to":{"Target":0}}}"#;
    let written = wordings(&held("trigger", &targets, step).0);
    assert!(
        written
            .iter()
            .all(|text| !text.contains("any number of Equipment")),
        "{written:?}"
    );
}
