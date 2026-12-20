//! Goal: a static that gives hexproof from a quality ("Equipped creature gets +2/+2 and has hexproof from monocolored.") reads into the keyword with that quality and writes back as the card's own text, and a quality the keyword has no word for is left to the table.
use super::*;

const MONOCOLORED: &str = r#"[{"Compare":{"stat":"Colors","op":"Eq","to":1}}]"#;

#[rstest]
#[case::monocolored_with_a_bonus(
    "Equipped creature gets +2/+2 and has hexproof from monocolored.",
    format!(r#"{{"Static":{{"affected":"Attached","mods":[{{"ModifyPT":{{"power":2,"toughness":2}}}},{{"AddKeyword":{{"HexproofFrom":{MONOCOLORED}}}}}]}}}}"#)
)]
#[case::monocolored_alone(
    "Enchanted creature has hexproof from monocolored.",
    format!(r#"{{"Static":{{"affected":"Attached","mods":[{{"AddKeyword":{{"HexproofFrom":{MONOCOLORED}}}}}]}}}}"#)
)]
#[case::a_color(
    "Creatures you control have hexproof from blue.",
    r#"{"Static":{"affected":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]},"mods":[{"AddKeyword":{"HexproofFrom":[{"Color":"Blue"}]}}]}}"#.to_owned()
)]
#[case::a_type(
    "Equipped creature has hexproof from artifacts.",
    r#"{"Static":{"affected":"Attached","mods":[{"AddKeyword":{"HexproofFrom":[{"Type":"Artifact"}]}}]}}"#.to_owned()
)]
fn hexproof_from_a_quality_reads_and_writes_back(#[case] text: &str, #[case] json: String) {
    reads_as(text, ClauseKind::Static, false, &json);
}

#[rstest]
#[case::a_quality_with_no_word("Equipped creature has hexproof from gizmos.")]
#[case::multicolored_is_no_quality_it_names("Equipped creature has hexproof from bicolored.")]
fn near_misses_are_left_to_the_table(#[case] text: &str) {
    assert_eq!(clause(text, ClauseKind::Static, false), None, "{text}");
}
