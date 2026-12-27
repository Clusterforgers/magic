//! Speed (CR 702.179): a number from 0 to 4 each player has, which start your engines! sets to 1 and which rises once
//! on each of its player's turns when an opponent loses life.
//!
//! A player who controls a permanent with start your engines! and has no speed gets speed 1 with the state-based
//! actions, and with it an object in their command zone (`ce7_titles`) whose triggered ability is the inherent one of
//! CR 702.179d: "Whenever one or more opponents lose life during your turn, if your speed is less than 4, increase your
//! speed by 1. This ability triggers only once each turn." It uses the stack. Speed stays when the permanent leaves.

use std::collections::BTreeMap;

use mtg_cards::keyword::Keyword;
use mtg_core::ids::{ObjectId, PlayerId};

use crate::characteristics::controller_of_object;
use crate::error::EngineError;
use crate::events::Event;
use crate::keywords::has_keyword;
use crate::state::GameState;
use crate::zones::Zone;

/// The highest speed (CR 702.179b): max speed.
pub const MAX_SPEED: u8 = 4;

/// Each player's speed.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub(crate) struct Speeds {
    /// The speed of each player who has one.
    levels: BTreeMap<PlayerId, u8>,
}

impl Speeds {
    /// Whether no player has speed: nothing to hash or watch.
    pub(crate) fn is_empty(&self) -> bool {
        self.levels.is_empty()
    }
}

impl GameState {
    /// The player's speed: 0 while they have none.
    pub fn speed(&self, player: PlayerId) -> u8 {
        self.speeds.levels.get(&player).copied().unwrap_or(0)
    }

    /// Whether the player has max speed.
    pub fn has_max_speed(&self, player: PlayerId) -> bool {
        self.speed(player) >= MAX_SPEED
    }
}

/// Folds a player's new speed; `object`, when one is named, stands for it from now on.
pub(crate) fn set(
    state: &mut GameState,
    player: PlayerId,
    speed: u8,
    object: Option<ObjectId>,
) -> Result<(), EngineError> {
    state.speeds.levels.insert(player, speed.min(MAX_SPEED));
    match object {
        Some(object) => crate::ce7_titles::put_speed(state, player, object),
        None => Ok(()),
    }
}

/// What one pass of the state-based actions gives: speed 1 to each player with none who controls a permanent with
/// start your engines!.
pub(crate) fn sync(state: &GameState) -> Vec<Event> {
    let mut events = Vec::new();
    if !state.possible.engines {
        return events;
    }
    let mut starting: Vec<PlayerId> = state
        .zone(Zone::Battlefield)
        .iter()
        .filter(|id| has_keyword(state, **id, &Keyword::StartYourEngines))
        .filter_map(|id| state.object(*id))
        .map(|object| controller_of_object(state, object))
        .filter(|player| state.speed(*player) == 0 && state.is_alive(*player))
        .collect();
    starting.sort_unstable();
    starting.dedup();
    let mut next = state.next_object;
    events.extend(starting.into_iter().map(|player| Event::SpeedChanged {
        player,
        speed: 1,
        object: Some(crate::ce7_titles::take_id(&mut next)),
    }));
    events
}

#[cfg(test)]
mod tests {
    //! Goal: start your engines! gives its controller speed 1 once with the object that carries its triggered ability, two players at once an object each, a permanent without the keyword gives none, and a speed never passes 4.
    use std::sync::Arc;

    use mtg_cards::CardDefinition;
    use mtg_cards::ability::Ability;
    use rstest::rstest;

    use super::*;
    use crate::fixtures::{creature, state};
    use crate::fold::apply_event;

    const ME: PlayerId = PlayerId(0);
    const FOE: PlayerId = PlayerId(1);

    fn racer() -> Arc<CardDefinition> {
        Arc::new(
            CardDefinition::new("Racer")
                .with_type(mtg_core::card::CardType::Creature)
                .with_power_toughness(1, 1)
                .with_rules(Ability::Keyword(Keyword::StartYourEngines)),
        )
    }

    /// Folds every state-based speed event until none is left.
    fn settle(game: &mut GameState) {
        for _ in 0..8 {
            let events = sync(game);
            if events.is_empty() {
                return;
            }
            for event in &events {
                apply_event(game, event).unwrap();
            }
        }
    }

    #[test]
    fn start_your_engines_gives_speed_one_once() {
        let mut game = state(vec![vec![], vec![]], vec![vec![racer(), racer()], vec![]]);
        assert_eq!(
            sync(&game),
            [Event::SpeedChanged {
                player: ME,
                speed: 1,
                object: Some(ObjectId(game.next_object)),
            }]
        );
        settle(&mut game);
        assert_eq!((game.speed(ME), game.speed(FOE)), (1, 0));
        assert_eq!(sync(&game), []);
    }

    #[test]
    fn a_permanent_without_the_keyword_gives_no_speed() {
        let game = state(
            vec![vec![], vec![]],
            vec![vec![creature("Bear", 2, 2)], vec![]],
        );
        assert_eq!(sync(&game), []);
    }

    #[test]
    fn two_players_who_start_together_get_an_object_each() {
        let mut game = state(vec![vec![], vec![]], vec![vec![racer()], vec![racer()]]);
        settle(&mut game);
        assert_eq!((game.speed(ME), game.speed(FOE)), (1, 1));
        for player in [ME, FOE] {
            assert_eq!(game.zone(Zone::Command(player)).len(), 1);
        }
    }

    #[rstest]
    #[case(1, 1)]
    #[case(4, 4)]
    #[case(5, 4)]
    fn a_speed_never_passes_the_highest(#[case] to: u8, #[case] is: u8) {
        let mut game = state(vec![vec![], vec![]], vec![vec![], vec![]]);
        set(&mut game, ME, to, None).unwrap();
        assert_eq!(game.speed(ME), is);
        assert_eq!(game.has_max_speed(ME), is == MAX_SPEED);
    }
}
