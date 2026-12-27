//! The monarch (CR 725): the designation, who takes it and who has it once its holder has left the game.
//!
//! One player at most is the monarch. A card makes a player the monarch with `Effect::BecomeMonarch`. The two inherent
//! triggered abilities of CR 725.2, the draw at the monarch's end step and the title for the controller of a creature that
//! deals combat damage to the monarch, belong to the object that stands for the title in the monarch's command zone
//! (`ce7_titles`), so both use the stack. When the monarch leaves the game the active player becomes the monarch, or the
//! next player in turn order when the active player is the one leaving (CR 725.4).

use mtg_core::ids::{ObjectId, PlayerId};

use crate::error::EngineError;
use crate::events::Event;
use crate::state::GameState;
use crate::zones::Zone;

impl GameState {
    /// The monarch, or nobody before a card has made a player the monarch.
    pub const fn monarch(&self) -> Option<PlayerId> {
        self.monarch
    }

    /// The monarch as the current turn began, or nobody.
    pub fn monarch_at_turn_start(&self) -> Option<PlayerId> {
        self.tallies.monarch_began
    }
}

/// Makes `player` the monarch: the title's object of the monarch before leaves the game and `object`, when one is named, stands for it
/// in their command zone. The cards exiled until an opponent of their exiler becomes the monarch are released (their exile
/// ends the moment the designation moves, CR 610.3).
pub(crate) fn set(
    state: &mut GameState,
    player: PlayerId,
    object: Option<ObjectId>,
) -> Result<(), EngineError> {
    if let (Some(before), Some(held)) = (state.monarch, state.ce7_monarch_object.take()) {
        crate::ce7_titles::drop_from(state, before, held);
    }
    state.monarch = Some(player);
    if let Some(object) = object {
        crate::ce7_titles::put_monarch(state, player, object)?;
        state.ce7_monarch_object = Some(object);
    }
    if !state.possible.linked_exile {
        return Ok(());
    }
    for id in state.zone(Zone::Exile).to_vec() {
        if let Some(object) = state.objects.get_mut(&id)
            && let Some((by, released)) = &mut object.monarch_wait
            && by != &player
        {
            *released = true;
        }
    }
    Ok(())
}

/// The event that makes `player` the monarch; none when they already are.
pub(crate) fn become_monarch(state: &GameState, player: PlayerId) -> Option<Event> {
    (state.monarch != Some(player)).then_some(Event::MonarchChanged {
        player,
        object: Some(ObjectId(state.next_object)),
    })
}

/// The state-based check of CR 725.4: when the monarch has left the game, the active player becomes the monarch, or the
/// next player in turn order when the active player is the one who left.
pub(crate) fn sba(state: &GameState) -> Option<Event> {
    let lost = state.monarch.filter(|holder| !state.is_alive(*holder))?;
    become_monarch(state, successor(state, lost)?)
}

/// The monarch after `lost` has left the game: the active player, else the next living player after the one leaving.
pub(crate) fn successor(state: &GameState, lost: PlayerId) -> Option<PlayerId> {
    state
        .active_player()
        .filter(|active| *active != lost && state.is_alive(*active))
        .or_else(|| state.next_alive_after(lost))
}

#[cfg(test)]
mod tests {
    //! Goal: the title moves with the object that stands for it in the holder's command zone, a monarch who leaves the game gives it to the active player or, when that is the one leaving, to the next player in turn order, and the monarch as the turn began is told.
    use rstest::rstest;

    use super::*;
    use crate::fixtures::{creature, state};
    use crate::fold::apply_event;
    use crate::player::LossReason;
    use crate::zones::Zone;

    /// Three seats, each controlling one creature on the battlefield; seat 0 is the active player.
    fn game(monarch: Option<usize>) -> GameState {
        let mut game = state(
            vec![vec![], vec![], vec![]],
            vec![
                vec![creature("Zero", 1, 1)],
                vec![creature("One", 1, 1)],
                vec![creature("Two", 1, 1)],
            ],
        );
        if let Some(seat) = monarch {
            let player = PlayerId::from_index(seat);
            apply_event(
                &mut game,
                &Event::MonarchChanged {
                    player,
                    object: None,
                },
            )
            .unwrap();
        }
        game
    }

    /// Folds the state-based check of the title until it gives nothing.
    fn settle(game: &mut GameState) {
        while let Some(event) = sba(game) {
            apply_event(game, &event).unwrap();
        }
    }

    /// The seats with a title's object in their command zone.
    fn stands_for(game: &GameState) -> Vec<usize> {
        (0..3)
            .filter(|seat| {
                !game
                    .zone(Zone::Command(PlayerId::from_index(*seat)))
                    .is_empty()
            })
            .collect()
    }

    #[test]
    fn the_title_moves_with_the_object_that_stands_for_it() {
        let mut game = game(None);
        for seat in [0, 2, 1] {
            let event = become_monarch(&game, PlayerId::from_index(seat)).unwrap();
            apply_event(&mut game, &event).unwrap();
            assert_eq!(stands_for(&game), [seat]);
            assert_eq!(become_monarch(&game, PlayerId::from_index(seat)), None);
        }
    }

    #[test]
    fn a_log_without_the_object_still_names_the_monarch() {
        let game = game(Some(1));
        assert_eq!(game.monarch(), Some(PlayerId(1)));
        assert_eq!(stands_for(&game).len(), 0);
    }

    #[rstest]
    #[case::the_active_player_is_the_monarch_and_leaves(0, 1)]
    #[case::another_seat_leaves(2, 0)]
    fn the_monarch_who_leaves_gives_the_designation_to_the_active_player_or_the_next_seat(
        #[case] leaving: usize,
        #[case] expected: usize,
    ) {
        let mut game = game(Some(leaving));
        let event = Event::PlayerLost {
            player: PlayerId::from_index(leaving),
            reason: LossReason::Conceded,
        };
        apply_event(&mut game, &event).unwrap();
        settle(&mut game);
        assert_eq!(game.monarch(), Some(PlayerId::from_index(expected)));
        assert_eq!(stands_for(&game), [expected]);
    }

    #[test]
    fn a_player_who_is_not_the_monarch_leaving_changes_nothing() {
        let mut game = game(Some(0));
        let event = Event::PlayerLost {
            player: PlayerId(2),
            reason: LossReason::Conceded,
        };
        apply_event(&mut game, &event).unwrap();
        assert_eq!(game.monarch(), Some(PlayerId(0)));
    }

    #[rstest]
    #[case::held_before_the_turn(Some(1), None, Some(1))]
    #[case::taken_in_the_turn(None, Some(2), None)]
    #[case::held_and_lost_in_the_turn(Some(0), Some(2), Some(0))]
    #[case::nobody(None, None, None)]
    fn the_monarch_as_the_turn_began_is_the_one_before_anything_in_the_turn_changed_it(
        #[case] before: Option<usize>,
        #[case] during: Option<usize>,
        #[case] began: Option<usize>,
    ) {
        let mut game = game(None);
        let seat = |n: usize| PlayerId::from_index(n);
        if let Some(n) = before {
            apply_event(
                &mut game,
                &Event::MonarchChanged {
                    player: seat(n),
                    object: None,
                },
            )
            .unwrap();
        }
        apply_event(
            &mut game,
            &Event::TurnBegan {
                number: 2,
                active: PlayerId(1),
                extra: false,
            },
        )
        .unwrap();
        if let Some(n) = during {
            apply_event(
                &mut game,
                &Event::MonarchChanged {
                    player: seat(n),
                    object: None,
                },
            )
            .unwrap();
        }
        assert_eq!(game.monarch_at_turn_start(), began.map(seat));
        // The next turn starts from what this one ended with.
        apply_event(
            &mut game,
            &Event::TurnBegan {
                number: 3,
                active: PlayerId(2),
                extra: false,
            },
        )
        .unwrap();
        assert_eq!(game.monarch_at_turn_start(), game.monarch());
    }

    #[test]
    fn the_designation_is_part_of_the_state_hash() {
        assert_ne!(game(None).state_hash(), game(Some(1)).state_hash());
        assert_ne!(game(Some(0)).state_hash(), game(Some(1)).state_hash());
    }
}
