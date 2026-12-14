//! Goal: a combat rule of a group, the attached creature or the card itself reads back as the printed clause, alone or with the condition it holds under, and a rule with another subject or quirk does not.
use super::*;

/// Whether some wording the checker accepts for the rules is the clause.
fn written(json: &str, clause: &str) -> bool {
    written_variants(&ability(json))
        .iter()
        .any(|wording| same_text(wording, clause))
}

/// A combat rule of `who` with the quirk, under the condition when one is given.
fn rule(who: &str, quirk: &str, condition: Option<&str>) -> String {
    let held = condition.map_or_else(String::new, |held| format!(r#","condition":{held}"#));
    format!(r#"{{"Rule":{{"rule":{{"Combat":{{"who":{who},"quirk":{quirk}}}}}{held}}}}}"#)
}

const YOURS: &str = r#"{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]}"#;
const WITH_DEFENDER: &str =
    r#"{"Each":[{"Type":"Creature"},{"HasKeyword":"Defender"},{"ControlledBy":"You"}]}"#;
const WALLS: &str = r#"{"Each":[{"Type":"Creature"},{"Subtype":"Wall"}]}"#;
const DEFENDER: &str = r#""AttackDespiteDefender""#;
const TOUGHNESS: &str = r#""AssignsByToughness""#;
const UNBLOCKED: &str = r#""AssignsAsUnblocked""#;
const BIG: &str = r#"{"Compare":{"left":{"Count":[{"Type":"Creature"},{"Compare":{"stat":"Power","op":"Ge","to":4}},{"ControlledBy":"You"}]},"op":"Ge","right":1}}"#;
const ATTACKING: &str =
    r#"{"Compare":{"left":{"Count":["This","Attacking"]},"op":"Ge","right":1}}"#;

#[rstest]
#[case::group_defender(
    YOURS,
    DEFENDER,
    None,
    "Creatures you control can attack as though they didn't have defender."
)]
#[case::walls(
    WALLS,
    DEFENDER,
    None,
    "Wall creatures can attack as though they didn't have defender."
)]
#[case::each_toughness(
    YOURS,
    TOUGHNESS,
    None,
    "Each creature you control assigns combat damage equal to its toughness rather than its power."
)]
#[case::self_toughness(
    r#""This""#,
    TOUGHNESS,
    None,
    "~ assigns combat damage equal to its toughness rather than its power."
)]
#[case::attached_unblocked(
    r#""Attached""#,
    UNBLOCKED,
    None,
    "Enchanted creature's controller may have it assign its combat damage as though it weren't blocked."
)]
#[case::self_unblocked(
    r#""This""#,
    UNBLOCKED,
    None,
    "You may have ~ assign its combat damage as though it weren't blocked."
)]
#[case::equipped_defender(
    r#""Attached""#,
    DEFENDER,
    None,
    "Equipped creature can attack as though it didn't have defender."
)]
#[case::held_self(
    r#""This""#,
    DEFENDER,
    Some(BIG),
    "As long as you control a creature with power 4 or greater, ~ can attack as though it didn't have defender."
)]
#[case::held_behind(
    r#""This""#,
    DEFENDER,
    Some(BIG),
    "~ can attack as though it didn't have defender as long as you control a creature with power 4 or greater."
)]
#[case::each_unblocked(
    YOURS,
    UNBLOCKED,
    Some(ATTACKING),
    "As long as ~ is attacking, for each creature you control, you may have that creature assign its combat damage as though it weren't blocked."
)]
fn combat_rules_read_back(
    #[case] who: &str,
    #[case] quirk: &str,
    #[case] condition: Option<&str>,
    #[case] clause: &str,
) {
    let json = rule(who, quirk, condition);
    assert!(
        written(&json, clause),
        "{json} does not write {clause:?}: {:?}",
        written_variants(&ability(&json))
    );
}

#[rstest]
#[case::other_quirk(
    YOURS,
    DEFENDER,
    None,
    "Creatures you control can attack as though they had haste."
)]
#[case::other_group(
    WALLS,
    DEFENDER,
    None,
    "Creatures you control can attack as though they didn't have defender."
)]
#[case::lost_condition(
    r#""This""#,
    DEFENDER,
    Some(BIG),
    "~ can attack as though it didn't have defender."
)]
#[case::plural_unblocked(
    YOURS,
    UNBLOCKED,
    None,
    "You may have ~ assign its combat damage as though it weren't blocked."
)]
fn near_misses_do_not(
    #[case] who: &str,
    #[case] quirk: &str,
    #[case] condition: Option<&str>,
    #[case] clause: &str,
) {
    assert!(!written(&rule(who, quirk, condition), clause));
}

#[test]
fn two_rules_of_one_group_are_one_sentence() {
    let defender = ability(&rule(WITH_DEFENDER, DEFENDER, None));
    let toughness = ability(&rule(WITH_DEFENDER, TOUGHNESS, None));
    let clause = "Each creature you control with defender assigns combat damage equal to its toughness rather than its power and can attack as though it didn't have defender.";
    let texts = crate::compile::read::static_pair_texts(&toughness, &defender);
    assert!(
        texts.iter().any(|text| same_text(text, clause)),
        "{texts:?}"
    );
}

#[rstest]
#[case::counter(
    r#"{"Each":["This",{"HasCounter":"+1/+1"}]}"#,
    "As long as ~ has a +1/+1 counter on it, it can attack as though it didn't have defender."
)]
#[case::equipped_defender(
    r#"{"Each":[{"Is":"Attached"},{"HasKeyword":"Defender"}]}"#,
    "As long as equipped creature has defender, it can attack as though it didn't have defender."
)]
fn a_quality_of_the_one_creature_is_its_condition(#[case] who: &str, #[case] clause: &str) {
    let json = rule(who, DEFENDER, None);
    assert!(
        written(&json, clause),
        "{:?}",
        written_variants(&ability(&json))
    );
}

#[rstest]
#[case::monstrous(
    r#"{"Static":{"affected":"This","mods":[{"AddKeyword":"Trample"}],"condition":{"Matches":{"subject":"This","selector":["Monstrous"]}}}}"#,
    r#"{"Rule":{"rule":{"Combat":{"who":{"Each":["This","Monstrous"]},"quirk":"AttackDespiteDefender"}}}}"#,
    "As long as ~ is monstrous, it has trample and can attack as though it didn't have defender."
)]
#[case::metalcraft(
    r#"{"Static":{"affected":"This","mods":[{"ModifyPT":{"power":2,"toughness":2}}],"condition":{"Compare":{"left":{"Count":[{"Type":"Artifact"},{"ControlledBy":"You"}]},"op":"Ge","right":3}}}}"#,
    r#"{"Rule":{"rule":{"Combat":{"who":"This","quirk":"AttackDespiteDefender"}},"condition":{"Compare":{"left":{"Count":[{"Type":"Artifact"},{"ControlledBy":"You"}]},"op":"Ge","right":3}}}}"#,
    "As long as you control three or more artifacts, ~ gets +2/+2 and can attack as though it didn't have defender."
)]
fn a_change_and_a_combat_rule_under_one_condition_are_one_sentence(
    #[case] first: &str,
    #[case] second: &str,
    #[case] clause: &str,
) {
    let texts = crate::compile::read::static_pair_texts(&ability(first), &ability(second));
    assert!(
        texts.iter().any(|text| same_text(text, clause)),
        "{texts:?}"
    );
}

#[rstest]
#[case::any_counter(
    r#"{"Each":["This","HasAnyCounter"]}"#,
    "As long as ~ has a counter on it, it can attack as though it didn't have defender."
)]
#[case::judgment(
    r#"{"Each":["This",{"CounterCount":{"kind":{"Other":"judgment"},"op":"Ge","to":3}}]}"#,
    "As long as ~ has three or more judgment counters on it, it can attack as though it didn't have defender."
)]
fn counters_on_the_card_are_its_condition(#[case] who: &str, #[case] clause: &str) {
    let json = rule(who, DEFENDER, None);
    assert!(
        written(&json, clause),
        "{:?}",
        written_variants(&ability(&json))
    );
}

#[rstest]
#[case::your_turn(r#"{"Rule":{"rule":{"Combat":{"who":{"Each":[{"Type":"Creature"}]},"quirk":"AssignsByToughness"}},"condition":"YourTurn"}}"#, "During your turn, each creature assigns combat damage equal to its toughness rather than its power.")]
#[case::landwalk(r#"{"Rule":{"rule":{"Combat":{"who":{"Each":[{"Type":"Creature"}]},"quirk":"IgnoreAllLandwalk"}}}}"#, "Creatures with landwalk abilities can be blocked as though they didn't have those abilities.")]
fn printed_wordings_read_back(#[case] json: &str, #[case] clause: &str) {
    assert!(
        written(json, clause),
        "{:?}",
        written_variants(&ability(json))
    );
}

#[test]
fn landwalk_is_not_a_blockers_quirk() {
    let json = rule(YOURS, r#""IgnoreAllLandwalk""#, None);
    assert!(!written(
        &json,
        "Creatures you control can block creatures with landwalk abilities as though they didn't have those abilities."
    ));
}

const SPELLS_CAST: &str = r#"{"Compare":{"left":{"Tally":{"event":"SpellCast","who":"EachPlayer","filter":[{"AnyOf":[{"Type":"Instant"},{"Type":"Sorcery"}]},{"ControlledBy":"You"}]}},"op":"Ge","right":1}}"#;
const COUNTERS_AMONG: &str = r#"{"Compare":{"left":{"AnyCounters":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]}},"op":"Ge","right":2}}"#;
const TOUGHER: &str = r#"{"Each":[{"Type":"Creature"},{"Is":"Attached"},{"Test":{"left":{"Stat":{"of":"Candidate","stat":"Power"}},"op":"Lt","right":{"Stat":{"of":"Candidate","stat":"Toughness"}}}}]}"#;
const STRONGER: &str = r#"{"Each":[{"Type":"Creature"},{"Is":"Attached"},{"Test":{"left":{"Stat":{"of":"Candidate","stat":"Power"}},"op":"Gt","right":{"Stat":{"of":"Candidate","stat":"Toughness"}}}}]}"#;

#[rstest]
#[case::spells_cast(
    r#""This""#,
    DEFENDER,
    Some(SPELLS_CAST),
    "As long as you've cast an instant or sorcery spell this turn, ~ can attack as though it didn't have defender.",
    true
)]
#[case::spells_cast_other_kind(
    r#""This""#,
    DEFENDER,
    Some(SPELLS_CAST),
    "As long as you've cast a creature spell this turn, ~ can attack as though it didn't have defender.",
    false
)]
#[case::counters_among(
    r#""This""#,
    DEFENDER,
    Some(COUNTERS_AMONG),
    "As long as there are two or more counters among creatures you control, ~ can attack as though it didn't have defender.",
    true
)]
#[case::counters_among_count(
    r#""This""#,
    DEFENDER,
    Some(COUNTERS_AMONG),
    "As long as there are three or more counters among creatures you control, ~ can attack as though it didn't have defender.",
    false
)]
#[case::tougher(
    TOUGHER,
    TOUGHNESS,
    None,
    "As long as equipped creature's toughness is greater than its power, it assigns combat damage equal to its toughness rather than its power.",
    true
)]
#[case::tougher_is_not_stronger(
    STRONGER,
    TOUGHNESS,
    None,
    "As long as equipped creature's toughness is greater than its power, it assigns combat damage equal to its toughness rather than its power.",
    false
)]
#[case::crews_by_toughness(
    r#""This""#,
    r#"{"CrewPower":"Toughness"}"#,
    None,
    "~ crews Vehicles using its toughness rather than its power.",
    true
)]
#[case::crews_more(
    r#""This""#,
    r#"{"CrewPower":{"Plus":2}}"#,
    None,
    "~ crews Vehicles as though its power were 2 greater.",
    true
)]
#[case::crew_is_not_saddle(
    r#""This""#,
    r#"{"CrewPower":"Toughness"}"#,
    None,
    "~ saddles Mounts and crews Vehicles using its toughness rather than its power.",
    false
)]
#[case::saddles_and_crews(
    r#""This""#,
    r#"{"TapPower":"Toughness"}"#,
    None,
    "~ saddles Mounts and crews Vehicles using its toughness rather than its power.",
    true
)]
#[case::saddle_is_not_crew_alone(
    r#""This""#,
    r#"{"TapPower":"Toughness"}"#,
    None,
    "~ crews Vehicles using its toughness rather than its power.",
    false
)]
fn gn1qa_conditions_and_crews_read_back(
    #[case] who: &str,
    #[case] quirk: &str,
    #[case] condition: Option<&str>,
    #[case] clause: &str,
    #[case] expected: bool,
) {
    let json = rule(who, quirk, condition);
    assert_eq!(
        written(&json, clause),
        expected,
        "{:?}",
        written_variants(&ability(&json))
    );
}
