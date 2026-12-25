//! Goal: more damage instead that can't be prevented is written for each condition and number; the words are refused when the damage can be prevented, the smaller damage can't, the ways are swapped, the damage is dealt besides or the number or the condition differs.
use super::*;

/// Whether some wording the checker accepts for the rules is the clause.
fn written(json: &str, clause: &str) -> bool {
    written_variants(&ability(json))
        .iter()
        .any(|wording| same_text(wording, clause))
}

/// Damage to the target, with the mark or not.
fn damage(amount: u32, unpreventable: bool) -> String {
    let mark = if unpreventable {
        r#","unpreventable":true"#
    } else {
        ""
    };
    format!(r#"{{"DealDamage":{{"to":{{"Target":0}},"amount":{amount}{mark}}}}}"#)
}

/// A spell of any target with these steps.
fn spell(steps: &str) -> String {
    format!(r#"{{"Spell":{{"targets":[{{"what":"AnyTarget"}}],"effects":[{steps}]}}}}"#)
}

/// A spell that deals one damage by the condition and the other otherwise.
fn either(condition: &str, then: &str, otherwise: &str) -> String {
    spell(&format!(
        r#"{{"If":{{"condition":{condition},"then":[{then}],"otherwise":[{otherwise}]}}}}"#
    ))
}

const ATTACKED: &str =
    r#"{"Compare":{"left":{"Tallied":{"who":"You","what":"Attackers"}},"op":"Ge","right":1}}"#;
const THRESHOLD: &str =
    r#"{"Compare":{"left":{"Count":[{"In":"Graveyard"},{"OwnedBy":"You"}]},"op":"Ge","right":7}}"#;
const KICKED: &str = r#""Kicked""#;

const RAID: &str = "~ deals 4 damage to any target. If you attacked this turn, instead ~ deals 5 damage to that permanent or player and the damage can't be prevented.";
const SEVEN: &str = "~ deals 4 damage to any target. If there are seven or more cards in your graveyard, instead ~ deals 6 damage to that permanent or player and the damage can't be prevented.";
const KICK: &str = "~ deals 3 damage to any target. If this spell was kicked, instead it deals 10 damage to that permanent or player and the damage can't be prevented.";

#[rstest]
#[case::attacked(either(ATTACKED, &damage(5, true), &damage(4, false)), RAID, true)]
#[case::threshold(either(THRESHOLD, &damage(6, true), &damage(4, false)), SEVEN, true)]
#[case::kicked(either(KICKED, &damage(10, true), &damage(3, false)), KICK, true)]
#[case::can_be_prevented(either(ATTACKED, &damage(5, false), &damage(4, false)), RAID, false)]
#[case::neither_can(either(ATTACKED, &damage(5, true), &damage(4, true)), RAID, false)]
#[case::the_ways_swapped(either(ATTACKED, &damage(4, false), &damage(5, true)), RAID, false)]
#[case::another_number(either(THRESHOLD, &damage(5, true), &damage(4, false)), SEVEN, false)]
#[case::another_condition(either(THRESHOLD, &damage(5, true), &damage(4, false)), RAID, false)]
#[case::both(
    spell(&format!(
        r#"{},{{"If":{{"condition":{KICKED},"then":[{}]}}}}"#,
        damage(3, false),
        damage(10, true)
    )),
    KICK,
    false
)]
fn more_damage_instead_is_written_with_its_mark(
    #[case] rules: String,
    #[case] clause: &str,
    #[case] expected: bool,
) {
    let texts = written_variants(&ability(&rules));
    assert_eq!(written(&rules, clause), expected, "{texts:?}");
}
