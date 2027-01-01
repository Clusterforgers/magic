//! Rad counters (CR 728): the object that carries the triggered ability of a player's radiation (`ce7_titles`).
//!
//! Rad counters are counters on a player (`CounterKind::Other("rad")`). At the beginning of the precombat main phase of a
//! player who has any, a triggered ability without a source mills a card for each, then takes 1 life and a rad counter for
//! each nonland card milled this way (CR 728.1). It is on an object in the player's command zone, made once, so
//! it waits on the stack and can be answered, copied and countered.

use std::sync::LazyLock;

use mtg_cards::value::CounterKind;
use mtg_core::ids::{ObjectId, PlayerId};

use crate::events::Event;
use crate::object::ObjectKind;
use crate::rules::w8b_radiation_gains_life;
use crate::state::GameState;
use crate::zones::Zone;

/// The rad counter kind.
pub(crate) fn w7b_rad() -> CounterKind {
    CounterKind::Other("rad".to_owned())
}

/// The rad counter kind, made once: every pass of the state-based actions asks for it.
static RAD: LazyLock<CounterKind> = LazyLock::new(w7b_rad);

/// What one pass of the state-based actions gives: an object that stands for their radiation to each player with rad
/// counters who has none yet.
pub(crate) fn sync(state: &GameState) -> Vec<Event> {
    let rad = &*RAD;
    let mut next = state.next_object;
    state
        .players()
        .iter()
        .filter(|player| player.counters_of(rad) > 0 && state.is_alive(player.id()))
        .map(crate::player::Player::id)
        .filter(|player| {
            !state
                .zone(Zone::Command(*player))
                .iter()
                .any(|id| is_radiation(state, *id))
        })
        .map(|player| Event::RadiationBegan {
            player,
            object: crate::ce7_titles::take_id(&mut next),
        })
        .collect()
}

/// Whether the object stands for a player's radiation.
fn is_radiation(state: &GameState, id: ObjectId) -> bool {
    state
        .object(id)
        .is_some_and(|object| object.kind() == ObjectKind::Radiation)
}

/// Whether the loss of life by an ability of `source` is one from radiation, which `player` gains instead of losing.
pub(crate) fn gains_from(state: &GameState, source: ObjectId, player: PlayerId) -> bool {
    is_radiation(state, source) && w8b_radiation_gains_life(state, player)
}

#[cfg(test)]
mod tests {
    //! Goal: each player with rad counters gets one object for their radiation, two players at once an object each, and one who has it gets no second; a loss of life from radiation, and no other, is a gain for the player whose permanent says so.
    use std::sync::Arc;

    use mtg_cards::ability::Ability;
    use mtg_cards::modify::GameRule;
    use mtg_cards::refs::{Ref, ZoneKind};
    use rstest::rstest;

    use super::*;
    use crate::fixtures::{creature, setup};
    use crate::fold::apply_event;

    fn game(rad: &[u32]) -> GameState {
        let thespian = Arc::new(creature("Thespian", 7, 7).as_ref().clone().with_rules(
            Ability::Rule {
                rule: GameRule::RadiationGainsLife(Ref::You),
                condition: None,
                from: ZoneKind::Battlefield,
            },
        ));
        let mut battlefields = vec![Vec::new(); rad.len()];
        battlefields[0] = vec![thespian];
        let mut setup = setup(vec![Vec::new(); rad.len()], battlefields);
        for (seat, count) in rad.iter().enumerate() {
            if *count > 0 {
                setup.players[seat].counters = vec![(w7b_rad(), *count)];
            }
        }
        GameState::from_setup(&setup).unwrap()
    }

    #[rstest]
    #[case::nobody(&[0, 0], &[])]
    #[case::one(&[0, 3], &[1])]
    #[case::two_at_once(&[1, 0, 2, 0], &[0, 2])]
    fn each_player_with_rad_counters_gets_one_object(#[case] rad: &[u32], #[case] seats: &[u64]) {
        let mut state = game(rad);
        let events = sync(&state);
        let of: Vec<u64> = events
            .iter()
            .map(|event| match event {
                Event::RadiationBegan { player, .. } => player.0,
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(of, seats);
        for event in &events {
            apply_event(&mut state, event).unwrap();
        }
        assert!(sync(&state).is_empty(), "one object each");
    }

    #[test]
    fn only_radiation_and_only_for_its_controller_is_a_gain() {
        let mut state = game(&[1, 1]);
        let events = sync(&state);
        let made: Vec<ObjectId> = events
            .iter()
            .map(|event| match event {
                Event::RadiationBegan { object, .. } => *object,
                other => panic!("{other:?}"),
            })
            .collect();
        for event in &events {
            apply_event(&mut state, event).unwrap();
        }
        let thespian = state.zone(Zone::Battlefield)[0];
        assert!(gains_from(&state, made[0], PlayerId(0)));
        assert!(!gains_from(&state, made[1], PlayerId(1)));
        assert!(!gains_from(&state, thespian, PlayerId(0)));
    }
}
