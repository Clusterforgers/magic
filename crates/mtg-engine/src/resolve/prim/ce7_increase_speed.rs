//! `Effect::IncreaseSpeed`: players' speeds go up by 1, never past max speed (CR 702.179d).

use mtg_cards::effect::Effect;

use super::wrong_effect;
use crate::events::Event;
use crate::resolve::{Cx, ResolveError, Run};
use crate::speed::MAX_SPEED;

/// Each player the effect names who is in the game with a speed below 4 gets one `SpeedChanged` a step higher; a player
/// without speed has none to raise.
pub(super) fn run(cx: &Cx<'_>, effect: &Effect) -> Result<Run, ResolveError> {
    let Effect::IncreaseSpeed { who } = effect else {
        return Err(wrong_effect("IncreaseSpeed"));
    };
    let state = cx.state();
    let mut players = cx.scope.players(who)?;
    players.dedup();
    Ok(Run::events(
        players
            .into_iter()
            .filter(|player| state.is_alive(*player))
            .filter_map(|player| {
                let speed = state.speed(player);
                (1..MAX_SPEED)
                    .contains(&speed)
                    .then(|| Event::SpeedChanged {
                        player,
                        speed: speed + 1,
                        object: None,
                    })
            })
            .collect(),
    ))
}

#[cfg(test)]
mod tests {
    //! Goal: a raise lifts each named player's speed by one, never past 4 and never from none, and refuses another effect.
    use mtg_core::ids::PlayerId;
    use rstest::rstest;

    use super::*;
    use crate::fixtures::{creature, state};
    use crate::fold::apply_event;
    use crate::resolve::{Resolving, Scope};
    use crate::state::GameState;
    use crate::zones::Zone;

    const ME: PlayerId = PlayerId(0);

    fn run_on(game: &GameState, json: &str) -> Result<Run, ResolveError> {
        let source = game.object(game.zone(Zone::Battlefield)[0]).unwrap();
        let resolving = Resolving::begin(source.id());
        let cx = Cx {
            scope: Scope::announcing(game, ME, source.reference()),
            resolving: &resolving,
        };
        run(&cx, &serde_json::from_str(json).unwrap())
    }

    #[rstest]
    #[case(0, 0)]
    #[case(1, 2)]
    #[case(3, 4)]
    #[case(4, 4)]
    fn a_speed_rises_by_one(#[case] from: u8, #[case] to: u8, #[values(2, 4)] seats: usize) {
        let mut game = state(
            vec![Vec::new(); seats],
            (0..seats).map(|_| vec![creature("Bear", 2, 2)]).collect(),
        );
        for seat in 0..seats {
            if from > 0 {
                let event = Event::SpeedChanged {
                    player: PlayerId::from_index(seat),
                    speed: from,
                    object: None,
                };
                apply_event(&mut game, &event).unwrap();
            }
        }
        let Run::Done { events, .. } =
            run_on(&game, r#"{"IncreaseSpeed":{"who":"EachPlayer"}}"#).unwrap()
        else {
            panic!("events");
        };
        for event in &events {
            apply_event(&mut game, event).unwrap();
        }
        assert!((0..seats).all(|seat| game.speed(PlayerId::from_index(seat)) == to));
        assert!(run_on(&game, r#"{"Draw":{}}"#).is_err());
    }
}
