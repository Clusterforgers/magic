//! Players who draw from one instruction draw one after the other (CR 121.2): when a draw is replaced by winning, the
//! game ends there, and nobody who would have drawn later wins too (rulings of Jace, Wielder of Mysteries).

use mtg_core::ids::PlayerId;

use crate::events::Event;
use crate::player::LossReason;
use crate::resolve::prim::OPPONENT_WON;
use crate::state::GameState;

/// Whether a loss for this reason is none a replacement effect sees: a concession, or a win of somebody else, which ends
/// the game for them at once.
pub(super) fn ends_at_once(reason: &LossReason) -> bool {
    match reason {
        LossReason::Conceded => true,
        LossReason::Format(why) => why == OPPONENT_WON,
        _ => false,
    }
}

/// Whether two or more players draw in this batch.
pub(super) fn several_draw(events: &[Event]) -> bool {
    let mut first: Option<PlayerId> = None;
    events.iter().any(|event| match event {
        Event::CardDrawn { player, .. } | Event::DrewFromEmptyLibrary { player } => {
            *first.get_or_insert(*player) != *player
        }
        _ => false,
    })
}

/// The events of a batch of draws without the wins of players who have lost to an earlier one.
pub(super) fn only(state: &GameState, mut events: Vec<Event>) -> Vec<Event> {
    let mut lost: Vec<PlayerId> = Vec::new();
    events.retain(|event| {
        let Event::PlayerLost { player, reason } = event else {
            return true;
        };
        let beaten = matches!(reason, LossReason::Format(why) if why == OPPONENT_WON);
        let winner_left = state.players().iter().any(|other| {
            other.is_in_game()
                && state.is_opponent(other.id(), *player)
                && !lost.contains(&other.id())
        });
        let stands = !beaten || (winner_left && !lost.contains(player));
        if stands {
            lost.push(*player);
        }
        stands
    });
    events
}

#[cfg(test)]
mod tests {
    //! Goal: of several players whose draws of one instruction become wins only the first to draw wins, at tables of two, three and four and whoever draws first; one player's draws and wins that no draw made are left alone.
    use rstest::rstest;

    use super::*;
    use crate::fixtures::state;

    fn beaten(player: u64) -> Event {
        Event::PlayerLost {
            player: PlayerId(player),
            reason: LossReason::Format(OPPONENT_WON.into()),
        }
    }

    /// The wins of `winners` one after the other at a table of `seats`, as the losses of all their opponents.
    #[rstest]
    #[case::one_of_two(2, &[0], &[1])]
    #[case::two_of_two(2, &[0, 1], &[1])]
    #[case::the_other_first(2, &[1, 0], &[0])]
    #[case::two_of_three(3, &[2, 0], &[0, 1])]
    #[case::all_of_four(4, &[1, 2, 3, 0], &[0, 2, 3])]
    fn the_first_win_stands(#[case] seats: u64, #[case] winners: &[u64], #[case] losers: &[u64]) {
        let none = || (0..seats).map(|_| Vec::new()).collect::<Vec<_>>();
        let game = state(none(), none());
        let events = winners
            .iter()
            .flat_map(|winner| (0..seats).filter(move |seat| seat != winner).map(beaten))
            .collect();
        let left = only(&game, events);
        assert_eq!(
            left,
            losers.iter().map(|seat| beaten(*seat)).collect::<Vec<_>>()
        );
    }

    #[rstest]
    #[case::nobody(&[], false)]
    #[case::one_twice(&[0, 0], false)]
    #[case::two(&[0, 1], true)]
    #[case::one_twice_then_another(&[1, 1, 0], true)]
    fn several_players_draw(#[case] drawers: &[u64], #[case] several: bool) {
        let events: Vec<Event> = drawers
            .iter()
            .map(|seat| Event::DrewFromEmptyLibrary {
                player: PlayerId(*seat),
            })
            .collect();
        assert_eq!(several_draw(&events), several);
    }
}
