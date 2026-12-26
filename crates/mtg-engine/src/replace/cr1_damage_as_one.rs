//! Damage dealt at one time and the life gained with it are one event (CR 120.4b, 120.4d): a life floor weighs the total
//! the whole event leaves, so the life lifelink or a prevention gives its player counts before the life the damage takes.

use mtg_core::ids::PlayerId;

use crate::combat::DamageTarget;
use crate::events::Event;
use crate::state::GameState;

/// The batch with the life gained by a player under a life floor put before the damage dealt to that player; any other
/// batch as it is.
pub(super) fn gains_first(state: &GameState, mut events: Vec<Event>) -> Vec<Event> {
    let players: Vec<PlayerId> = state.rules().floored_players().collect();
    for player in players {
        let mut sharers = state.life_sharers(player);
        sharers.push(player);
        let first = events.iter().position(|event| {
            matches!(event, Event::DamageDealt { target: DamageTarget::Player(who), .. } if sharers.contains(who))
        });
        let Some(first) = first else { continue };
        let rest = events.split_off(first);
        let (gains, others): (Vec<Event>, Vec<Event>) = rest.into_iter().partition(
            |event| matches!(event, Event::LifeGained { player: who, .. } if sharers.contains(who)),
        );
        events.extend(gains);
        events.extend(others);
    }
    events
}
