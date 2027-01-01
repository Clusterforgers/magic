//! A team with one life total loses as one (CR 810.8a): a loss of one teammate is the same event for the others, so a
//! replacement of it any of them has may apply ("your team won't lose", ruling of Lich's Mirror), and once one has the
//! whole team stays in the game.

use std::collections::BTreeSet;

use mtg_core::ids::PlayerId;

use super::{Item, Pass, Unit, rul5_first_win};
use crate::events::Event;
use crate::state::GameState;

/// The batch with the loss of a player beside those of the teammates who share their life total, for the same reason. A
/// loss nothing replaces is left alone.
pub(super) fn together(state: &GameState, mut proposed: Vec<Event>) -> Vec<Event> {
    let mut losing: BTreeSet<PlayerId> = (proposed.iter())
        .filter_map(|event| match event {
            Event::PlayerLost { player, .. } => Some(*player),
            _ => None,
        })
        .collect();
    if losing.is_empty() {
        return proposed;
    }
    let mut at = 0;
    while let Some(event) = proposed.get(at) {
        at += 1;
        let Event::PlayerLost { player, reason } = event else {
            continue;
        };
        if rul5_first_win::ends_at_once(reason) {
            continue;
        }
        let reason = reason.clone();
        for mate in state.life_sharers(*player) {
            let here = state
                .player(mate)
                .is_some_and(crate::player::Player::is_in_game);
            if here && losing.insert(mate) {
                proposed.insert(
                    at,
                    Event::PlayerLost {
                        player: mate,
                        reason: reason.clone(),
                    },
                );
                at += 1;
            }
        }
    }
    proposed
}

impl Pass<'_> {
    /// Takes the losses of the teammates out of the batch when the loss `unit` at `at` is replaced;
    /// where the slot then stands.
    pub(super) fn clteam_whole_team_stays(&mut self, at: usize, unit: &Unit) -> usize {
        let Unit::Loss { player } = unit else {
            return at;
        };
        let mates = self.state.life_sharers(*player);
        let gone = |item: &Item| matches!(item, Item::One(Event::PlayerLost { player, .. }) if mates.contains(player));
        let before = (self.slots.iter().take(at))
            .filter(|slot| gone(&slot.item))
            .count();
        self.slots.retain(|slot| !gone(&slot.item));
        at - before
    }
}
