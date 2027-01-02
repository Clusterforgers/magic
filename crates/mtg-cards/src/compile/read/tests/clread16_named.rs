//! Goal: a step that only keeps a name for one object is no words of the clause; the clause reads back whole, and another
//! object, player, time or number in the clause or in the data is refused.
use rstest::rstest;

use super::*;

#[rstest]
#[case::a_target_that_dies_later(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Bind":{"what":{"Target":0},"as":"creature"}},{"DelayedTrigger":{"when":{"ZoneChange":{"what":[{"Is":{"Bound":"creature"}}],"from":"Battlefield","to":"Graveyard"}},"this_turn":true,"effects":[{"Search":{"filter":[{"Type":"Creature"},{"Compare":{"stat":"ManaValue","op":"Lt","to":{"Stat":{"of":{"Bound":"creature"},"stat":"ManaValue"}}}}],"as":"found"}},{"Move":{"what":{"Bound":"found"},"to":{"Battlefield":{"tapped":true}}}},{"Shuffle":{}}]}}]}}"#,
    "Choose target creature. When that creature dies this turn, search your library for a creature card with mana value less than that creature's mana value, put it onto the battlefield tapped, then shuffle.",
    &[("that creature dies", "a creature dies"), ("less than", "greater than"), ("this turn, ", ", ")],
    &[(r#""Bind":{"what":{"Target":0}"#, r#""Bind":{"what":{"Each":[{"Type":"Creature"}]}"#)],
)]
#[case::targets_named_for_later(
    r#"{"Loyalty":{"cost":{"Plus":1},"targets":[{"what":{"Object":[{"Type":"Planeswalker"},{"ControlledBy":"You"},"Other"]},"bounds":{"min":0,"max":2}}],"effects":[{"Bind":{"what":{"Target":0},"as":"target"}},{"DelayedTrigger":{"when":{"StepBegins":{"step":"End"}},"effects":[{"PhaseOut":{"what":{"Bound":"target"}}}]}}]}}"#,
    "+1: Up to two other target planeswalkers you control phase out at the beginning of the next end step.",
    &[("Up to two", "Up to three"), ("other target", "target"), ("next end step", "next upkeep")],
    &[(r#""Bind":{"what":{"Target":0}"#, r#""Bind":{"what":"This""#)],
)]
#[case::what_a_sacrificed_source_was_attached_to(
    r#"{"Activated":{"cost":["SacrificeSelf"],"effects":[{"Bind":{"what":"Attached","as":"creature"}},{"Continuous":{"affected":{"Bound":"creature"},"mods":["CantBeBlocked"],"duration":"UntilEndOfTurn"}},{"DelayedTrigger":{"when":{"StepBegins":{"step":"End"}},"effects":[{"Sacrifice":{"filter":[{"Is":{"Bound":"creature"}}]}}]}}]}}"#,
    "Sacrifice ~: Equipped creature can't be blocked this turn. Sacrifice it at the beginning of the next end step.",
    &[("Sacrifice it at", "Sacrifice ~ at"), ("this turn", "this combat"), ("next end step", "next upkeep")],
    &[(r#""SacrificeSelf""#, r#""Tap""#), (r#""Bind":{"what":"Attached""#, r#""Bind":{"what":"This""#)],
)]
#[case::a_player_of_a_mode(
    r#"{"Spell":{"effects":[{"Modal":{"modes":[{"targets":[{"what":"Player"}],"effects":[{"Bind":{"what":{"Target":0},"as":"target"}},{"DelayedTrigger":{"when":{"StepBegins":{"step":"Upkeep"}},"later_turn":true,"effects":[{"Draw":{"who":{"Bound":"target"}}}]}}]},{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"AddKeyword":"Flying"}],"duration":"UntilEndOfTurn"}}]},{"targets":[{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"Opponents"}]}}],"effects":[{"PhaseOut":{"what":{"Target":0}}}]}]}}]}}"#,
    "Choose one —\n• Target player draws a card at the beginning of the next turn's upkeep.\n• Target creature gains flying until end of turn.\n• Target creature an opponent controls phases out.",
    &[("Target player draws", "You draw"), ("next turn's upkeep", "next end step")],
    &[(r#""Bind":{"what":{"Target":0}"#, r#""Bind":{"what":{"OwnerOf":{"Target":0}}"#)],
)]
fn clread16_a_name_kept_is_not_said(
    #[case] data: &str,
    #[case] clause: &str,
    #[case] clauses: &[(&str, &str)],
    #[case] others: &[(&str, &str)],
) {
    let ability = |data: &str| serde_json::from_str::<Ability>(data).unwrap();
    assert!(clx_says(&ability(data), clause), "refused: {clause}");
    for (from, to) in clauses {
        let near = clause.replacen(from, to, 1);
        assert_ne!(near, clause, "{from} is not in the clause");
        assert!(!clx_says(&ability(data), &near), "accepted: {near}");
    }
    for (from, to) in others {
        let near = data.replacen(from, to, 1);
        assert_ne!(near, data, "{from} is not in the data");
        assert!(!clx_says(&ability(&near), clause), "accepted: {near}");
    }
}
