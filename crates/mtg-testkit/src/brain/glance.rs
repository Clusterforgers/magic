//! Where the simulations of a search need a player's options at priority: in most windows the quick policies pass
//! whatever is offered, and working the options out is most of what an answer costs. A simulated answer applied with
//! [`apply_rollout`] or [`apply_walk`] leaves them out there, so a search plays more rollouts on the same clock and
//! gives the same answers per rollout.

use mtg_core::card::CardType;
use mtg_core::ids::PlayerId;
use mtg_engine::decision::Answer;
use mtg_engine::priority::passing_where;
use mtg_engine::state::GameState;
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_engine::{Decision, Engine, EngineError};

use super::priority::{Window, window};
use super::seen::Seen;
use super::threat::{Traits, traits};
use crate::bot::apply_answer;

/// Applies a rollout's `answer`: the next priority works out its options only where the quick policies may act.
pub(crate) fn apply_rollout(
    engine: &mut Engine,
    decision: &Decision,
    answer: Answer,
) -> Result<(), EngineError> {
    passing_where(rests, || apply_answer(engine, decision, answer)).map(|_| ())
}

/// Applies an `answer` on the walk of the search tree, whose nodes also choose among responses, tricks and end step
/// plays: the next priority works out its options in every window but [`Window::Idle`].
pub(crate) fn apply_walk(
    engine: &mut Engine,
    decision: &Decision,
    answer: Answer,
) -> Result<(), EngineError> {
    passing_where(idle, || apply_answer(engine, decision, answer)).map(|_| ())
}

/// Whether `player` stands in [`Window::Idle`].
fn idle(state: &GameState, player: PlayerId) -> bool {
    window(&Seen::new(state, player)) == Window::Idle
}

/// Whether the quick policy of `player` passes in `state` whatever it may do (`sim::rollout_play`): it acts in its own
/// main phase, over an opposing spell with a counterspell to cast, and at an opponent's end step with an instant.
fn rests(state: &GameState, player: PlayerId) -> bool {
    let seen = Seen::new(state, player);
    if let Some(top) = state.stack().last() {
        return seen
            .controller(*top)
            .is_none_or(|owner| seen.is_teammate(owner))
            || !holds(state, player, |held| held.counter);
    }
    match state.turn().step() {
        Step::Main1 | Step::Main2 => !state.is_active(player),
        Step::End => {
            state.is_active(player)
                || state
                    .active_player()
                    .is_none_or(|active| seen.is_teammate(active))
                || !holds_instant(state, player)
        }
        _ => true,
    }
}

/// The zones `player` may cast a card from: its hand, and elsewhere the cards an effect or the
/// format lets it cast.
fn sources(player: PlayerId) -> [Zone; 4] {
    [
        Zone::Hand(player),
        Zone::Graveyard(player),
        Zone::Command(player),
        Zone::Exile,
    ]
}

/// Whether a card `player` may cast has the traits `wanted`.
fn holds(state: &GameState, player: PlayerId, wanted: impl Fn(Traits) -> bool) -> bool {
    sources(player).into_iter().any(|zone| {
        state.zone(zone).iter().any(|id| {
            state
                .object(*id)
                .is_some_and(|object| wanted(traits(object.card())))
        })
    })
}

/// Whether `player` may hold an instant to cast.
fn holds_instant(state: &GameState, player: PlayerId) -> bool {
    sources(player).into_iter().any(|zone| {
        state.zone(zone).iter().any(|id| {
            state
                .object(*id)
                .is_some_and(|object| object.card().types.contains(&CardType::Instant))
        })
    })
}

#[cfg(test)]
mod tests {
    //! Goal: a simulation that leaves out the options its policies would not look at plays the same game, answer by
    //! answer, as one that works them all out.
    use rstest::rstest;

    use super::*;
    use crate::brain::deep::rollout_settings;
    use crate::brain::eval::Weights;
    use crate::brain::sim::Search;
    use crate::brain_decks::{Duel, duel_setup};
    use crate::commander_cards::commander_fuzz_setup;

    /// The answers of the first `most` decisions the rollout policy gives in a seeded game, and the state reached.
    fn played(mut engine: Engine, seed: u64, most: usize, glance: bool) -> (Vec<Answer>, u64) {
        let seat = PlayerId::from_index(0);
        let mut policy = Search::new(seat, rollout_settings(Weights::NORMAL), seed).judged(true);
        policy.prime(&engine);
        let mut given = Vec::new();
        while given.len() < most
            && let Some(decision) = engine.decision().cloned()
        {
            let answer = policy.quick(&engine, &decision);
            given.push(answer.clone());
            if glance {
                apply_rollout(&mut engine, &decision, answer).unwrap();
            } else {
                apply_answer(&mut engine, &decision, answer).unwrap();
            }
        }
        (given, engine.state_hash())
    }

    #[rstest]
    #[case::counters_and_instants(&[Duel::Dimir, Duel::Izzet], 1)]
    #[case::a_wipe_and_tricks(&[Duel::Azorius, Duel::Gruul], 2)]
    #[case::four_seats(&[Duel::Dimir, Duel::Orzhov, Duel::Izzet, Duel::Azorius], 3)]
    fn duel_rollouts_play_the_same_game(#[case] decks: &[Duel], #[case] seed: u64) {
        let setup = duel_setup(decks, seed, mtg_core::house::HouseRules::default()).unwrap();
        let engine = Engine::new(setup).unwrap();
        let whole = played(engine.clone(), seed, 1_500, false);
        assert!(whole.0.len() > 100, "{} answers", whole.0.len());
        assert_eq!(played(engine, seed, 1_500, true), whole);
    }

    #[rstest]
    fn commander_rollouts_play_the_same_game(#[values(11, 12)] seed: u64) {
        let engine = Engine::new(commander_fuzz_setup(4, seed).unwrap()).unwrap();
        let whole = played(engine.clone(), seed, 1_200, false);
        assert_eq!(played(engine, seed, 1_200, true), whole);
    }
}
