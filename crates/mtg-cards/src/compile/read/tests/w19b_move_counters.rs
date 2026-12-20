//! Goal: a counter moved from one target onto a second target reads as a move between the two targets and is written back as the same text, without "a second" for targets of different controllers; the same target twice or a player as the second stays with the table.
use super::*;

#[rstest]
#[case::plus_one("Move a +1/+1 counter from target creature onto a second target creature.")]
#[case::two_counters("Move two +1/+1 counters from target creature onto a second target creature.")]
fn w19b_a_counter_moved_between_two_targets_reads_and_is_written_back(#[case] text: &str) {
    let read = spell(text).unwrap_or_else(|| panic!("not read: {text}"));
    let wordings = render_variants(&read);
    assert!(
        wordings.iter().any(|written| same_text(written, text)),
        "{text}: {wordings:?}"
    );
}

#[rstest]
#[case::the_same_target("Move a +1/+1 counter from target creature onto target creature.")]
#[case::a_player("Move a +1/+1 counter from target creature onto a second target player.")]
#[case::a_second_without_a_first("Move a +1/+1 counter from ~ onto a second target creature.")]
fn w19b_near_misses_stay_with_the_table(#[case] text: &str) {
    assert_eq!(spell(text), None, "{text}");
}

const STEAL: &str = r#"{"Activated":{"cost":[{"Mana":"{1}"},"Tap"],"timing":"Sorcery","targets":[{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"Opponents"}]}},{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"You"}]}}],"effects":[{"MoveCounters":{"from":{"Target":0},"to":{"Target":1}}}]}}"#;

#[rstest]
#[case::controllers_apart(
    STEAL.to_owned(),
    "{1}, {T}: Move a counter from target creature an opponent controls onto target creature you control. Activate only as a sorcery.",
    true
)]
// Targets of one controller may be one object: the second is "a second target".
#[case::one_controller(
    STEAL.replacen("Opponents", "You", 1),
    "{1}, {T}: Move a counter from target creature you control onto target creature you control. Activate only as a sorcery.",
    false
)]
#[case::one_controller_second(
    STEAL.replacen("Opponents", "You", 1),
    "{1}, {T}: Move a counter from target creature you control onto a second target creature you control. Activate only as a sorcery.",
    true
)]
fn w19b_targets_of_different_controllers_need_no_second(
    #[case] json: String,
    #[case] clause: &str,
    #[case] reads: bool,
) {
    let wordings = written_variants(&ability(&json));
    assert_eq!(
        wordings.iter().any(|written| same_text(written, clause)),
        reads,
        "{clause}: {wordings:?}"
    );
}
