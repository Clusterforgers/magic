//! Goal: boards past anything a table reaches by hand (counts of the whole board on every permanent, hundreds of triggers at once, a deep stack of questions, copies of copies, piles of Auras) never hold a game: every answer, the batches of all seats and a spectator, the view a seat joins with and the forecasts stay a small part of the time a game may take on the server, and the game restored from its log is the same.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::time::Duration;

use mtg_core::ids::PlayerId;
use mtg_engine::decision::{Answer, DecisionKind, PayChoice, PriorityAction};
use mtg_engine::{Decision, Engine, replay};
use mtg_protocol::{AskingView, StateView, project_events, project_window};
use mtg_testkit::bot::apply_answer;
use mtg_testkit::stopwatch::Stopwatch;
use mtg_testkit::stress::Board;
use mtg_testkit::{Driver, RandomBot};
use rstest::rstest;

/// A third of the time after which the server gives a game's work up. An optimised build takes a few milliseconds.
const LIMIT: Duration = Duration::from_secs(5);

const SEATS: usize = 4;

fn timed<T>(what: &str, run: impl FnOnce() -> T) -> T {
    let begun = Stopwatch::start();
    let value = run();
    let took = begun.worked();
    assert!(took < LIMIT, "{what} took {took:?}");
    value
}

/// Casts whatever the board is there for, and holds priority over it on the board of the deep stack.
fn wanted(board: Board, bot: &mut RandomBot, engine: &Engine, decision: &Decision) -> Answer {
    let stack = engine.state().stack().len();
    match &decision.kind {
        DecisionKind::Priority(options) => {
            let more = stack == 0 || (board == Board::Stack && stack < 40);
            let card = options.castable.first().filter(|_| more);
            Answer::Priority(card.map_or(PriorityAction::Pass, |card| {
                PriorityAction::CastSpell(*card)
            }))
        }
        DecisionKind::PayMana(_) => Answer::PayMana(PayChoice::Auto),
        DecisionKind::ChooseReplacement(_) => Driver::passive_answer(decision),
        _ => bot.choose_in(decision, engine.state()),
    }
}

#[rstest]
fn a_crowded_board_never_holds_the_table(
    #[values(
        Board::Mixed,
        Board::Tokens,
        Board::Triggers,
        Board::Stack,
        Board::Copies,
        Board::Auras
    )]
    board: Board,
) {
    let setup = board.setup(SEATS, 100).unwrap();
    let mut engine = timed("the start", || Engine::new(setup.clone()).unwrap());
    let viewers: Vec<PlayerId> = (0..=SEATS).map(PlayerId::from_index).collect();
    let mut bot = RandomBot::new(3, 0);
    for _ in 0..30 {
        let Some(decision) = engine.decision().cloned() else {
            break;
        };
        let mut answer = wanted(board, &mut bot, &engine, &decision);
        timed("a forecast", || {
            let _ = engine.preview_forecast(decision.player, &answer);
            let _ = engine.preview_targets(decision.player, &answer);
        });
        let before = engine.state().clone();
        let from = engine.events().len() as u64;
        let events = timed("an answer", || {
            apply_answer(&mut engine, &decision, answer.clone())
        })
        .unwrap_or_else(|_| {
            answer = Driver::passive_answer(&decision);
            apply_answer(&mut engine, &decision, answer.clone()).unwrap()
        });
        timed(&format!("the batches after {answer:?}"), || {
            project_events(&before, &events, &viewers, from).unwrap()
        });
        timed("the view and the question of a seat", || {
            let decision = engine.decision()?;
            let view = StateView::for_player(engine.state(), decision.player);
            Some((
                view,
                AskingView::in_game(&engine, decision.player, decision),
            ))
        });
    }
    let log = engine.events();
    timed("the log of a seat that joins", || {
        let ahead = log.len().saturating_sub(mtg_protocol::SNAPSHOT_LOG);
        let state = replay(&setup, &log[..ahead]).unwrap();
        project_window(&state, &log[ahead..], PlayerId::from_index(0)).unwrap()
    });
    let back = timed("the restore", || {
        Engine::resume(setup.clone(), log.to_vec()).unwrap()
    });
    assert_eq!(back.state_hash(), engine.state_hash());
}
