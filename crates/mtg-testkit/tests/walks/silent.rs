//! Goal: no activated ability is passed over in silence: each one a permanent of the pool has in play is offered to its controller or named with the reason it cannot be used, so a cost the engine cannot read shows itself.

use std::sync::Arc;

use mtg_cards::CardDefinition;
use rstest::rstest;

use crate::boards::{Board, deal, is_permanent};
use crate::pool::{PARTS, part, report};

/// The abilities of `card` in play that the offer leaves out and gives no reason for.
fn silent(card: &Arc<CardDefinition>) -> Vec<String> {
    let Ok(driver) = deal(Board::Creatures, card, 7) else {
        return Vec::new();
    };
    let engine = driver.engine();
    engine
        .left_out()
        .into_iter()
        .filter(|(ability, reason)| {
            reason.is_none()
                && engine
                    .state()
                    .object(ability.object)
                    .is_some_and(|object| object.card().name == card.name)
        })
        .map(|(ability, _)| {
            format!(
                "{}\tability {} {:?}",
                card.name, ability.ability, ability.source
            )
        })
        .collect()
}

#[rstest]
fn every_ability_in_play_is_offered_or_refused_with_a_reason(
    #[values(0, 1, 2, 3, 4, 5, 6, 7)] tens: usize,
    #[values(0, 1, 2, 3, 4, 5)] ones: usize,
) {
    let at = tens * 6 + ones;
    assert!(at < PARTS);
    let cards: Vec<_> = part(at)
        .into_iter()
        .filter(|card| is_permanent(card))
        .collect();
    let found: Vec<String> = cards.iter().flat_map(silent).collect();
    report("silent", at, cards.len(), &found);
}
