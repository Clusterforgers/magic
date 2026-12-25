//! Goal: a replacement of the damage to a player and to what that player controls is one sentence in every way the
//! damage changes, its source is named by color and kind, and other players, groups, colors and numbers are refused.
use super::*;

const THEIRS: &str = r#"{"Union":["Opponents",{"Each":[{"ControlledBy":"Opponents"}]}]}"#;
const YOURS: &str = r#"{"Union":["You",{"Each":["Other",{"ControlledBy":"You"}]}]}"#;
const HEROES: &str = r#"{"Union":["You",{"Each":[{"Subtype":"Hero"},{"ControlledBy":"You"}]}]}"#;
const MIXED: &str = r#"{"Union":["Opponents",{"Each":[{"ControlledBy":"You"}]}]}"#;

const RED: &str = r#""source":[{"Color":"Red"},{"ControlledBy":"You"}]"#;
const RED_OR_ARTIFACT: &str =
    r#""source":[{"AnyOf":[{"Color":"Red"},{"Type":"Artifact"}]},{"ControlledBy":"You"}]"#;
const ANOTHER: &str = r#""source":["Other",{"ControlledBy":"You"}]"#;
const ANY_NONCOMBAT: &str = r#""source":[{"ControlledBy":"You"}],"combat":false"#;
const SPELL: &str = r#""source":["Spell"]"#;
const ALL: &str = r#""source":[]"#;

#[rstest]
#[case::red(
    THEIRS,
    RED,
    r#"{"Add":2}"#,
    "If a red source you control would deal damage to an opponent or a permanent an opponent controls, it deals that much damage plus 2 instead.",
    true
)]
#[case::red_or_artifact(
    THEIRS,
    RED_OR_ARTIFACT,
    r#"{"Add":1}"#,
    "If a red or artifact source you control would deal damage to an opponent or a permanent an opponent controls, it deals that much damage plus 1 instead.",
    true
)]
#[case::another(
    THEIRS,
    ANOTHER,
    r#"{"Add":1}"#,
    "If another source you control would deal damage to an opponent or a permanent an opponent controls, it deals that much damage plus 1 instead.",
    true
)]
#[case::a_spell(
    THEIRS,
    SPELL,
    r#"{"Add":1}"#,
    "If a spell would deal damage to an opponent or a permanent an opponent controls, it deals that much damage plus 1 instead.",
    true
)]
#[case::doubled_again(
    THEIRS,
    ANY_NONCOMBAT,
    r#"{"Multiply":2}"#,
    "If a source you control would deal noncombat damage to an opponent or a permanent an opponent controls, it deals double that damage to that player or permanent instead.",
    true
)]
#[case::prevented(
    YOURS,
    SPELL,
    r#""Prevent""#,
    "If a spell would deal damage to you or another permanent you control, prevent that damage.",
    true
)]
#[case::all_but_one(
    HEROES,
    ALL,
    r#"{"PreventAllBut":1}"#,
    "If a source would deal damage to you or a Hero you control, prevent all but 1 of that damage.",
    true
)]
#[case::other_color(
    THEIRS,
    RED,
    r#"{"Add":2}"#,
    "If a blue source you control would deal damage to an opponent or a permanent an opponent controls, it deals that much damage plus 2 instead.",
    false
)]
#[case::one_kind_for_two(
    THEIRS,
    RED_OR_ARTIFACT,
    r#"{"Add":1}"#,
    "If a red source you control would deal damage to an opponent or a permanent an opponent controls, it deals that much damage plus 1 instead.",
    false
)]
#[case::any_damage(
    THEIRS,
    ANY_NONCOMBAT,
    r#"{"Multiply":2}"#,
    "If a source you control would deal damage to an opponent or a permanent an opponent controls, it deals double that damage instead.",
    false
)]
#[case::this_one_too(
    YOURS,
    SPELL,
    r#""Prevent""#,
    "If a spell would deal damage to you or a permanent you control, prevent that damage.",
    false
)]
#[case::all_but_two(
    HEROES,
    ALL,
    r#"{"PreventAllBut":2}"#,
    "If a source would deal damage to you or a Hero you control, prevent all but 1 of that damage.",
    false
)]
#[case::only_the_player(
    "\"Opponents\"",
    RED,
    r#"{"Add":2}"#,
    "If a red source you control would deal damage to an opponent or a permanent an opponent controls, it deals that much damage plus 2 instead.",
    false
)]
#[case::permanents_of_another(
    MIXED,
    RED,
    r#"{"Add":2}"#,
    "If a red source you control would deal damage to an opponent or a permanent an opponent controls, it deals that much damage plus 2 instead.",
    false
)]
fn clread15_damage_to_a_player_or_what_they_control(
    #[case] to: &str,
    #[case] rest: &str,
    #[case] by: &str,
    #[case] text: &str,
    #[case] same: bool,
) {
    let json =
        format!(r#"{{"Replacement":{{"when":{{"Damage":{{"to":{to},{rest}}}}},"by":{by}}}}}"#);
    let written = written_variants(&ability(&json))
        .iter()
        .any(|written| same_text(written, text));
    assert_eq!(written, same, "{text}");
}
