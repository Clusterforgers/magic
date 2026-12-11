//! Goal: "Whenever an opponent attacks with creatures, if N or more of those creatures are attacking you and/or planeswalkers you control" reads into the opponent's group attack with an intervening count of its attackers at you, writes back as printed, and a near miss stays with the table.
use super::*;

const MANGARA: &str = r#"{"Triggered":{"when":{"GroupAttacks":{"what":[{"Type":"Creature"},{"ControlledBy":"Opponents"}]}},"if":{"Compare":{"left":{"Count":[{"Is":"Triggering"},{"AttackingPlayerOrPlaneswalker":"You"}]},"op":"Ge","right":2}},"effects":[{"Draw":{}}]}}"#;

#[rstest]
#[case::mangara(
    "Whenever an opponent attacks with creatures, if two or more of those creatures are attacking you and/or planeswalkers you control, draw a card.",
    MANGARA
)]
#[case::three_and_life(
    "Whenever an opponent attacks with creatures, if three or more of those creatures are attacking you and/or planeswalkers you control, you gain 3 life.",
    r#"{"Triggered":{"when":{"GroupAttacks":{"what":[{"Type":"Creature"},{"ControlledBy":"Opponents"}]}},"if":{"Compare":{"left":{"Count":[{"Is":"Triggering"},{"AttackingPlayerOrPlaneswalker":"You"}]},"op":"Ge","right":3}},"effects":[{"GainLife":{"amount":3}}]}}"#
)]
fn an_opponents_attack_counted_at_you_reads_and_writes_back(
    #[case] text: &str,
    #[case] json: &str,
) {
    reads_as(text, ClauseKind::Triggered, false, json);
}

#[rstest]
#[case::without_the_count("Whenever an opponent attacks with creatures, draw a card.")]
#[case::at_another_player(
    "Whenever an opponent attacks with creatures, if two or more of those creatures are attacking your opponents, draw a card."
)]
#[case::you_attack(
    "Whenever you attack with creatures, if two or more of those creatures are attacking you and/or planeswalkers you control, draw a card."
)]
#[case::without_and_or(
    "Whenever an opponent attacks with creatures, if two or more of those creatures are attacking you, draw a card."
)]
#[case::other_creatures(
    "Whenever an opponent attacks with creatures, if two or more creatures are attacking you and/or planeswalkers you control, draw a card."
)]
fn a_near_miss_is_left_to_the_table(#[case] text: &str) {
    assert_eq!(clause(text, ClauseKind::Triggered, false), None, "{text}");
}
