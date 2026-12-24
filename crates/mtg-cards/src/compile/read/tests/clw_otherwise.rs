//! Goal: two statics of an Aura under opposite kinds are one sentence with its "Otherwise"; two that are not opposite,
//! or not of the creature it enchants, are not.
use rstest::rstest;

use super::*;

/// A static of the attached creature while it is of the kind.
fn attached(mods: &str, kind: &str) -> String {
    format!(
        r#"{{"Static":{{"affected":"Attached","mods":[{mods}],"condition":{{"Matches":{{"subject":"Attached","selector":[{kind}]}}}}}}}}"#
    )
}

/// A change of size.
fn size(power: i8, toughness: i8) -> String {
    format!(r#"{{"ModifyPT":{{"power":{power},"toughness":{toughness}}}}}"#)
}

const ZOMBIE: &str = r#"{"Subtype":"Zombie"}"#;
const NOT_ZOMBIE: &str = r#"{"Type":"Creature"},{"Not":{"Subtype":"Zombie"}}"#;
const TEXT: &str =
    "Enchanted creature gets +3/+3 as long as it's a Zombie. Otherwise, it gets -3/-3.";

#[rstest]
#[case::in_its_condition(attached(&size(3, 3), ZOMBIE), attached(&size(-3, -3), NOT_ZOMBIE), TEXT, true)]
#[case::in_its_group(
    attached(&size(3, 3), ZOMBIE),
    format!(r#"{{"Static":{{"affected":{{"Each":[{{"Type":"Creature"}},{{"Is":"Attached"}},{{"Not":{ZOMBIE}}}]}},"mods":[{}]}}}}"#, size(-3, -3)),
    TEXT,
    true
)]
#[case::another_kind(
    attached(&size(3, 3), ZOMBIE),
    attached(&size(-3, -3), r#"{"Type":"Creature"},{"Not":{"Subtype":"Human"}}"#),
    TEXT,
    false
)]
#[case::the_same_kind(attached(&size(3, 3), ZOMBIE), attached(&size(-3, -3), ZOMBIE), TEXT, false)]
#[case::every_other_creature(
    attached(&size(3, 3), ZOMBIE),
    format!(r#"{{"Static":{{"affected":{{"Each":[{{"Type":"Creature"}},{{"Not":{ZOMBIE}}}]}},"mods":[{}]}}}}"#, size(-3, -3)),
    TEXT,
    false
)]
#[case::always(
    attached(&size(3, 3), ZOMBIE),
    format!(r#"{{"Static":{{"affected":"Attached","mods":[{}]}}}}"#, size(-3, -3)),
    TEXT,
    false
)]
fn an_aura_says_otherwise_of_the_opposite_kind(
    #[case] first: String,
    #[case] second: String,
    #[case] text: &str,
    #[case] written: bool,
) {
    let ability = |json: &str| serde_json::from_str(json).expect("an ability");
    let texts = static_pair_texts(&ability(&first), &ability(&second));
    assert_eq!(texts.iter().any(|w| w == text), written, "{texts:#?}");
}
