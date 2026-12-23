//! Goal: a batch that is one event for all its players ("deal combat damage to one or more players") reads into `AllPlayers` and writes back as the card's text; a batch of each player keeps its own reading, and an `AllPlayers` outside a batch or of another event is refused.
use super::*;

#[rstest]
#[case::creatures_and_players(
    "Whenever one or more creatures you control deal combat damage to one or more players, proliferate.",
    r#"{"Triggered":{"when":{"Batch":{"AllPlayers":{"DealsDamage":{"source":[{"Type":"Creature"},{"ControlledBy":"You"}],"to":"EachPlayer","combat":true}}}},"effects":[{"Proliferate":{}}]}}"#
)]
#[case::creatures_and_opponents(
    "Whenever one or more creatures you control deal combat damage to one or more of your opponents, draw a card.",
    r#"{"Triggered":{"when":{"Batch":{"AllPlayers":{"DealsDamage":{"source":[{"Type":"Creature"},{"ControlledBy":"You"}],"to":"Opponents","combat":true}}}},"effects":[{"Draw":{}}]}}"#
)]
#[case::each_player_alone(
    "Whenever one or more creatures you control deal combat damage to a player, draw a card.",
    r#"{"Triggered":{"when":{"Batch":{"DealsDamage":{"source":[{"Type":"Creature"},{"ControlledBy":"You"}],"to":"EachPlayer","combat":true}}},"effects":[{"Draw":{}}]}}"#
)]
fn rk2_a_batch_for_all_players_reads_and_writes_back(#[case] text: &str, #[case] json: &str) {
    reads_as(text, ClauseKind::Triggered, false, json);
}
