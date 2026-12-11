//! Goal: "You have hexproof." and "You have shroud." read into a static ability that gives the keyword to the controller, alone or with groups of permanents ("You, planeswalkers you control, and other creatures you control have hexproof."), with a leading condition when there is one, write back as the card's own text, and the keywords a player cannot have stay with the table.
use super::*;

#[rstest]
#[case::hexproof(
    "You have hexproof.",
    r#"{"Static":{"affected":"You","mods":[{"AddKeyword":"Hexproof"}]}}"#
)]
#[case::shroud(
    "You have shroud.",
    r#"{"Static":{"affected":"You","mods":[{"AddKeyword":"Shroud"}]}}"#
)]
#[case::both(
    "You have hexproof and shroud.",
    r#"{"Static":{"affected":"You","mods":[{"AddKeyword":"Hexproof"},{"AddKeyword":"Shroud"}]}}"#
)]
#[case::with_the_commander(
    "As long as you control your commander, you have hexproof.",
    r#"{"Static":{"affected":"You","mods":[{"AddKeyword":"Hexproof"}],"condition":{"Compare":{"left":{"Count":[{"Commander":null},{"OwnedBy":"You"},{"ControlledBy":"You"}]},"op":"Ge","right":1}}}}"#
)]
#[case::after_the_ability_word(
    "Lieutenant \u{2014} As long as you control your commander, you have hexproof.",
    r#"{"Static":{"affected":"You","mods":[{"AddKeyword":"Hexproof"}],"condition":{"Compare":{"left":{"Count":[{"Commander":null},{"OwnedBy":"You"},{"ControlledBy":"You"}]},"op":"Ge","right":1}}}}"#
)]
fn a_player_keyword_reads_into_a_static_ability_and_writes_back(
    #[case] text: &str,
    #[case] json: &str,
) {
    let without = text.split(" \u{2014} ").last().unwrap_or(text);
    reads_as(without, ClauseKind::Static, false, json);
    let read = clause(text, ClauseKind::Static, false);
    assert_eq!(read, Some(ability(json)), "{text}");
}

#[rstest]
#[case::a_keyword_a_player_cannot_have("You have flying.")]
#[case::a_keyword_with_a_pump("You have hexproof and get +1/+1.")]
#[case::an_opponent("Your opponents have hexproof.")]
#[case::a_condition_after("You have hexproof as long as you control your commander.")]
#[case::lifelink_with_hexproof("You have hexproof and lifelink.")]
fn a_near_miss_is_left_to_the_table(#[case] text: &str) {
    assert_eq!(clause(text, ClauseKind::Static, false), None, "{text}");
}

#[rstest]
#[case::with_one_group(
    "You and creatures you control have hexproof.",
    r#"{"Static":{"affected":{"Union":["You",{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]}]},"mods":[{"AddKeyword":"Hexproof"}]}}"#
)]
#[case::with_permanents(
    "You and permanents you control have hexproof.",
    r#"{"Static":{"affected":{"Union":["You",{"Each":[{"ControlledBy":"You"}]}]},"mods":[{"AddKeyword":"Hexproof"}]}}"#
)]
#[case::shalai(
    "You, planeswalkers you control, and other creatures you control have hexproof.",
    r#"{"Static":{"affected":{"Union":["You",{"Each":[{"Type":"Planeswalker"},{"ControlledBy":"You"}]},{"Each":[{"Type":"Creature"},"Other",{"ControlledBy":"You"}]}]},"mods":[{"AddKeyword":"Hexproof"}]}}"#
)]
#[case::without_other(
    "You, planeswalkers you control, and creatures you control have shroud.",
    r#"{"Static":{"affected":{"Union":["You",{"Each":[{"Type":"Planeswalker"},{"ControlledBy":"You"}]},{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]}]},"mods":[{"AddKeyword":"Shroud"}]}}"#
)]
fn you_and_groups_read_into_one_union_and_write_back(#[case] text: &str, #[case] json: &str) {
    reads_as(text, ClauseKind::Static, false, json);
}

#[rstest]
#[case::each_opponent("You and each opponent have hexproof.")]
#[case::two_groups_without_and(
    "You, planeswalkers you control, creatures you control have hexproof."
)]
#[case::a_creature_keyword("You and creatures you control have flying.")]
#[case::a_pump("You, planeswalkers you control, and other creatures you control get +1/+1.")]
#[case::your_opponents_first("Your opponents and creatures they control have hexproof.")]
#[case::one_permanent("You and target creature have hexproof.")]
fn a_union_near_miss_is_left_to_the_table(#[case] text: &str) {
    assert_eq!(clause(text, ClauseKind::Static, false), None, "{text}");
}
