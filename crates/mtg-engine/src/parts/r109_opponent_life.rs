//! "You may have an opponent gain 3 life" as a cost (`CostItem::OpponentGainsLife`, CR 118.3, 601.2h): the payer
//! chooses one of their opponents as the cost is paid, kept in `CostTaken::players`, and that player gains the life
//! with the other parts of the payment. A player who can't gain life can't be chosen: the cost can't be paid with them
//! (CR 119.7).

use mtg_core::ids::PlayerId;

use super::Part;
use crate::choose::Choices;
use crate::events::Event;
use crate::state::GameState;

/// The opponents of `payer` still in the game who can gain `amount` life, in turn order: those the cost may choose.
pub(crate) fn r109_opponents(state: &GameState, payer: PlayerId, amount: u32) -> Vec<PlayerId> {
    state
        .opponents_of(payer)
        .into_iter()
        .filter(|player| state.is_alive(*player) && can_gain(state, *player, amount))
        .collect()
}

/// Whether some opponent of `payer` can gain `amount` life, as a cost that has one of them gain it asks.
pub(super) fn one_can_gain(state: &GameState, payer: PlayerId, amount: u32) -> bool {
    !r109_opponents(state, payer, amount).is_empty()
}

/// Whether every other player still in the game can gain `amount` life, as a cost that has each of them gain it asks.
pub(super) fn others_can_gain(state: &GameState, payer: PlayerId, amount: u32) -> bool {
    state
        .alive_players()
        .filter(|player| *player != payer)
        .all(|player| can_gain(state, player, amount))
}

/// Whether an effect of the game lets `player` gain `amount` life; gaining none is always possible.
fn can_gain(state: &GameState, player: PlayerId, amount: u32) -> bool {
    amount == 0 || !crate::rules::cant_gain_life(state, player)
}

/// The life the opponents chosen in `choices` gain, one for each part of `parts` that has an opponent gain life, in
/// the order the cost prints them.
pub(crate) fn r109_opponent_gains(
    state: &GameState,
    parts: &[Part],
    choices: &Choices,
) -> Vec<Event> {
    let mut chosen = choices.cost_players().iter();
    let mut events = Vec::new();
    for part in parts {
        let Part::OpponentGainsLife(amount) = part else {
            continue;
        };
        let Some(&player) = chosen.next() else {
            continue;
        };
        if *amount > 0 && !crate::rules::cant_gain_life(state, player) {
            events.push(Event::LifeGained {
                player,
                amount: *amount,
            });
        }
    }
    events
}
