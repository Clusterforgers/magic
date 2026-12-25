//! Goal: permanents that are creatures as big as their mana value are written as printed for a group and for a group
//! under a condition, and a near miss (another size, one of the two alone, an ability lost, a type lost,
//! a group that is no artifact called one, the mana value of the source) is never written so.
use super::*;

const SIZE: &str = r#"{"Stat":{"of":"Affected","stat":"ManaValue"}}"#;
const ARTIFACTS: &str = r#"{"Each":[{"Type":"Artifact"},{"Not":{"Type":"Creature"}}]}"#;
const ENCHANTMENTS: &str =
    r#"{"Each":[{"Type":"Enchantment"},{"Not":{"Subtype":"Aura"}},"Other"]}"#;
const LANDS: &str = r#"{"Each":[{"Type":"Land"}]}"#;
const ALWAYS: &str = "";
const CREATURE: &str = r#"{"AddType":"Creature"}"#;

const ARTIFACT_CREATURE: &str = "Each noncreature artifact is an artifact creature with power and toughness each equal to its mana value.";
const BASE: &str = "Each other non-Aura enchantment is a creature in addition to its other types and has base power and base toughness each equal to its mana value.";

/// Whether the static ability is written as the text.
fn says(affected: &str, (power, toughness): (&str, &str), then: (&str, &str), text: &str) -> bool {
    let (mods, condition) = then;
    let json = format!(
        r#"{{"Static":{{"affected":{affected},"mods":[{{"SetPT":{{"power":{power},"toughness":{toughness}}}}},{mods}]{condition}}}}}"#
    );
    let ability = serde_json::from_str(&json).unwrap_or_else(|e| panic!("{json}: {e}"));
    written_variants(&ability)
        .iter()
        .any(|written| written == text)
}

#[rstest]
#[case::artifacts(ARTIFACTS, ALWAYS, ARTIFACT_CREATURE)]
#[case::enchantments(ENCHANTMENTS, ALWAYS, BASE)]
#[case::under_a_condition(
    ENCHANTMENTS,
    r#","condition":{"Compare":{"left":{"Count":[{"Type":"Enchantment"},{"ControlledBy":"You"}]},"op":"Ge","right":5}}"#,
    "As long as you control five or more enchantments, each other non-Aura enchantment is a creature in addition to its other types and has base power and base toughness each equal to its mana value."
)]
fn clread17_a_creature_as_big_as_its_mana_value_is_written(
    #[case] affected: &str,
    #[case] condition: &str,
    #[case] text: &str,
) {
    assert!(says(affected, (SIZE, SIZE), (CREATURE, condition), text));
}

#[rstest]
#[case::power_alone(ARTIFACTS, SIZE, "1", CREATURE, ARTIFACT_CREATURE)]
#[case::toughness_alone(ARTIFACTS, "1", SIZE, CREATURE, ARTIFACT_CREATURE)]
#[case::a_fixed_size(ARTIFACTS, "97", "97", CREATURE, ARTIFACT_CREATURE)]
#[case::the_sources_mana_value(
    ARTIFACTS,
    r#"{"Stat":{"of":"This","stat":"ManaValue"}}"#,
    r#"{"Stat":{"of":"This","stat":"ManaValue"}}"#,
    CREATURE,
    ARTIFACT_CREATURE
)]
#[case::abilities_lost(
    ARTIFACTS,
    SIZE,
    SIZE,
    r#""LoseAbilities",{"AddType":"Creature"}"#,
    ARTIFACT_CREATURE
)]
#[case::types_lost(
    ARTIFACTS,
    SIZE,
    SIZE,
    r#"{"SetTypes":["Creature"]}"#,
    ARTIFACT_CREATURE
)]
#[case::no_creature(ARTIFACTS, SIZE, SIZE, r#"{"AddType":"Land"}"#, ARTIFACT_CREATURE)]
#[case::one_permanent(
    r#""Attached""#,
    SIZE,
    SIZE,
    CREATURE,
    "Enchanted artifact is a creature in addition to its other types and has base power and base toughness each equal to its mana value."
)]
#[case::lands(
    LANDS,
    SIZE,
    SIZE,
    CREATURE,
    "Each land is an artifact creature with power and toughness each equal to its mana value."
)]
fn clread17_a_near_size_is_not_written_so(
    #[case] affected: &str,
    #[case] power: &str,
    #[case] toughness: &str,
    #[case] mods: &str,
    #[case] text: &str,
) {
    assert!(!says(affected, (power, toughness), (mods, ALWAYS), text));
}
