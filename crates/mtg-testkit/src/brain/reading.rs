//! Which priority windows a simulation reads the options of ([`Engine::set_reading`]): at every other one its seats pass
//! whatever they could do, and the engine works out no options for them.
//!
//! [`Engine::set_reading`]: mtg_engine::Engine::set_reading

use mtg_cards::CardDefinition;
use mtg_core::card::CardType;
use mtg_core::ids::PlayerId;
use mtg_engine::Reading;
use mtg_engine::state::GameState;
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;

use super::priority::{Window, window};
use super::seen::Seen;
use super::sim::Horizon;
use super::threat;

/// What the quick answers of a rollout for `seat` read ([`super::sim::Search::quick`]).
pub const fn rollout(seat: PlayerId) -> Reading {
    Reading {
        seat,
        reads: rollout_reads,
    }
}

/// What the tree search for `seat` reads while it walks its tree: what a rollout reads, and the seat's own windows
/// ([`window`]).
pub const fn tree(seat: PlayerId) -> Reading {
    Reading {
        seat,
        reads: tree_reads,
    }
}

/// What a simulation for `seat` played on to `horizon` reads: what a rollout does, but nothing at the empty stack where
/// one that settles ends, and nothing at all while no seat makes `plays` of its own.
pub const fn simulation(seat: PlayerId, horizon: Horizon, plays: bool) -> Reading {
    Reading {
        seat,
        reads: match horizon {
            _ if !plays => |_, _, _| false,
            Horizon::Settle => settling_reads,
            _ => rollout_reads,
        },
    }
}

fn settling_reads(state: &GameState, seat: PlayerId, asked: PlayerId) -> bool {
    !state.stack().is_empty() && rollout_reads(state, seat, asked)
}

fn tree_reads(state: &GameState, seat: PlayerId, asked: PlayerId) -> bool {
    (asked == seat && window(&Seen::new(state, seat)) != Window::Idle)
        || rollout_reads(state, seat, asked)
}

/// A rollout plays lands and spells in a seat's own main phases, instants at an opponent's end step, and answers an
/// opposing spell with a counterspell.
fn rollout_reads(state: &GameState, _seat: PlayerId, asked: PlayerId) -> bool {
    let seen = Seen::new(state, asked);
    if let Some(top) = state.stack().last() {
        return seen
            .controller(*top)
            .is_some_and(|player| !seen.is_teammate(player))
            && may_cast(&seen, state, asked, |card| threat::traits(card).counter);
    }
    match state.turn().step() {
        Step::Main1 | Step::Main2 => state.is_active(asked),
        Step::End => {
            seen.alive()
                .into_iter()
                .any(|player| seen.is_active(player) && !seen.is_teammate(player))
                && may_cast(&seen, state, asked, |card| {
                    card.types.contains(&CardType::Instant)
                })
        }
        _ => false,
    }
}

/// Whether a card `asked` could be offered to cast is `wanted`: one of its hand, its command zone, the top of its library,
/// a graveyard or exile.
fn may_cast(
    seen: &Seen<'_>,
    state: &GameState,
    asked: PlayerId,
    wanted: impl Fn(&CardDefinition) -> bool,
) -> bool {
    let graveyards = state
        .players()
        .iter()
        .flat_map(|player| state.zone(Zone::Graveyard(player.id())));
    state
        .zone(Zone::Hand(asked))
        .iter()
        .chain(state.zone(Zone::Command(asked)))
        .chain(state.zone(Zone::Library(asked)).last())
        .chain(state.zone(Zone::Exile))
        .chain(graveyards)
        .any(|id| seen.card(*id).is_some_and(&wanted))
}

#[cfg(test)]
mod tests {
    //! Goal: a simulation that leaves out the options its policies would not look at plays the same game, answer by
    //! answer, as one that works them all out.
    use rstest::rstest;

    use mtg_engine::Engine;
    use mtg_engine::decision::{Answer, DecisionKind, PriorityAction};

    use super::*;
    use crate::bot::apply_answer;
    use crate::brain::deep::rollout_settings;
    use crate::brain::eval::Weights;
    use crate::brain::sim::{Search, Settings, Start, reached};
    use crate::brain_decks::{Duel, duel_setup};
    use crate::commander_cards::commander_fuzz_setup;

    /// The answers of the first `most` decisions the rollout policy gives in a seeded game, and the state reached.
    fn played(mut engine: Engine, seed: u64, most: usize, leaves_out: bool) -> (Vec<Answer>, u64) {
        let seat = PlayerId::from_index(0);
        let mut policy = Search::new(seat, rollout_settings(Weights::NORMAL), seed).judged(true);
        policy.prime(&engine);
        if leaves_out {
            engine.set_reading(Some(rollout(seat)));
        }
        let mut given = Vec::new();
        while given.len() < most
            && let Some(decision) = engine.decision().cloned()
        {
            let answer = policy.quick(&engine, &decision);
            given.push(answer.clone());
            apply_answer(&mut engine, &decision, answer).unwrap();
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

    /// The state a simulation of `answer` leaves at `horizon`, with the options `reading` names worked out.
    fn left_by(
        engine: &Engine,
        answer: Answer,
        settings: Settings,
        horizon: Horizon,
        reading: Option<Reading>,
    ) -> Option<u64> {
        let mut sim = engine.clone();
        let mut policy = Search::new(PlayerId::from_index(0), settings, 5);
        let start = Start {
            turn: sim.state().turn().number(),
        };
        sim.set_reading(reading);
        let decision = sim.decision()?.clone();
        apply_answer(&mut sim, &decision, answer).ok()?;
        policy.prime(&sim);
        for step in 0..400 {
            let Some(decision) = sim.decision().cloned() else {
                break;
            };
            if reached(&sim, &decision, start, horizon, step) {
                break;
            }
            let answer = policy.quick(&sim, &decision);
            apply_answer(&mut sim, &decision, answer).ok()?;
        }
        Some(sim.state_hash())
    }

    #[rstest]
    fn a_simulation_ends_where_it_would_with_every_option_read(
        #[values(Settings::NORMAL, Settings::HARD)] settings: Settings,
        #[values(Horizon::Settle, Horizon::EndOfTurn)] horizon: Horizon,
        #[values(11, 12)] seed: u64,
    ) {
        let seat = PlayerId::from_index(0);
        let mut engine = Engine::new(commander_fuzz_setup(4, seed).unwrap()).unwrap();
        let mut policy = Search::new(seat, rollout_settings(Weights::NORMAL), seed).judged(true);
        policy.prime(&engine);
        let mut tried = 0;
        for _ in 0..1_200 {
            let Some(decision) = engine.decision().cloned() else {
                break;
            };
            if let DecisionKind::Priority(options) = &decision.kind
                && decision.player == seat
            {
                let casts = options.castable.iter().take(2);
                let casts = casts.map(|id| Answer::Priority(PriorityAction::CastSpell(*id)));
                for answer in casts.chain([Answer::Priority(PriorityAction::Pass)]) {
                    let plays = settings.lookahead || settings.fair;
                    let left_out = Some(simulation(seat, horizon, plays));
                    let left = |reading| {
                        left_by(
                            &engine,
                            answer.clone(),
                            settings.untimed(),
                            horizon,
                            reading,
                        )
                    };
                    assert_eq!(left(left_out), left(None), "{answer:?}");
                    tried += 1;
                }
            }
            let answer = policy.quick(&engine, &decision);
            apply_answer(&mut engine, &decision, answer).unwrap();
        }
        assert!(tried > 40, "{tried}");
    }
}
