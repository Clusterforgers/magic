//! Goal: a copy of a game that shares what was worked out of it (`Engine::clone`) and works out no options (`Engine::set_reading`) goes the way of the game that shares and leaves out nothing: the same events for the same answers, a pass offered at every priority decision, the whole offer where the playout reads it but for why a card cannot be played, all of it wherever it is asked for afterwards, in bot games of plain decks, statics, triggers, faces and other ways to be cast and on crowded boards.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use mtg_engine::decision::{Answer, Decision, DecisionKind, PriorityAction};
use mtg_engine::setup::GameSetup;
use mtg_engine::{Engine, Reading};
use mtg_testkit::PlayOptions;
use mtg_testkit::bot::apply_answer;
use mtg_testkit::harness::bots_for;
use mtg_testkit::playout_boards::PlayoutBoard;
use rstest::rstest;

/// Every this many answers of a game, playouts are made from where it stands.
const EVERY: usize = 60;

/// The answers of a playout.
const LONG: usize = 60;

/// `engine` with nothing worked out before.
fn rebuilt(engine: &Engine) -> Engine {
    Engine::resume(engine.setup().clone(), engine.events().to_vec()).unwrap()
}

/// Plays `LONG` answers on a copy that reads the options `reads` names and on the game rebuilt from its log: a pass at
/// every priority decision, a random answer to any other. Gives how many offers were left out.
fn play_beside(engine: &Engine, reading: Reading, seed: u64) -> usize {
    let mut copy = engine.clone();
    copy.set_reading(Some(reading));
    let mut whole = rebuilt(engine);
    let players = engine.state().players().len();
    let mut bots = bots_for(players, seed, PlayOptions::default());
    let mut left_out = 0;
    for given in 0..LONG {
        let (Some(asked), Some(full)) = (copy.decision().cloned(), whole.decision().cloned())
        else {
            assert_eq!(copy.decision().is_some(), whole.decision().is_some());
            break;
        };
        assert_eq!(asked.player, full.player, "seed {seed}");
        let answer = if let (DecisionKind::Priority(offer), DecisionKind::Priority(_)) =
            (&asked.kind, &full.kind)
        {
            let read = (reading.reads)(copy.state(), reading.seat, asked.player);
            if read {
                // Why a card cannot be played is told to no playout; the first question was asked before this was one.
                assert!(given == 0 || offer.unplayable.is_empty(), "seed {seed}");
                let (mut offer, mut told) = (offer.as_ref().clone(), full_offer(&full));
                offer.unplayable.clear();
                told.unplayable.clear();
                assert_eq!(offer, told, "seed {seed}: an offer that is read is whole");
            } else if offer.as_ref() != &full_offer(&full) {
                left_out += 1;
            }
            Answer::Priority(PriorityAction::Pass)
        } else {
            assert_eq!(asked, full, "seed {seed}");
            bots[asked.player.index()].choose_in(&asked, copy.state())
        };
        apply_answer(&mut copy, &asked, answer.clone()).unwrap();
        apply_answer(&mut whole, &full, answer).unwrap();
    }
    assert_eq!(copy.events(), whole.events(), "seed {seed}");
    copy.read_all();
    assert_eq!(
        copy.decision(),
        whole.decision(),
        "seed {seed}: asked for afterwards"
    );
    left_out
}

/// The offer of a priority decision.
fn full_offer(decision: &Decision) -> mtg_engine::decision::PriorityOptions {
    match &decision.kind {
        DecisionKind::Priority(offer) => offer.as_ref().clone(),
        other => panic!("no priority: {other:?}"),
    }
}

#[rstest]
#[case::plain(mtg_testkit::fuzz_setup as fn(usize, u64) -> GameSetup)]
#[case::triggers(mtg_testkit::trigger_fuzz_setup)]
#[case::statics(|p, s| mtg_testkit::statics_fuzz_setup(p, s).unwrap())]
#[case::rules(|p, s| mtg_testkit::rules_fuzz_setup(p, s).unwrap())]
#[case::faces(mtg_testkit::face_fuzz_setup)]
#[case::cast_ways(mtg_testkit::cast_way_fuzz_setup)]
fn a_playout_goes_as_the_whole_game_does(#[case] setup: fn(usize, u64) -> GameSetup) {
    for (players, seed) in [(2, 3), (4, 11)] {
        let left_out = playouts_beside(setup(players, seed), seed, 900);
        assert!(left_out > 0, "seed {seed}: every offer was worked out");
    }
}

/// The boards an answer's cost is counted on (`docs/performance.md`, Playouts).
#[rstest]
#[case::big(PlayoutBoard::Big)]
#[case::tokens(PlayoutBoard::Tokens)]
#[case::rocks(PlayoutBoard::Rocks)]
#[case::early(PlayoutBoard::Early)]
fn a_playout_of_a_crowded_board_goes_as_the_whole_game_does(#[case] board: PlayoutBoard) {
    let left_out = playouts_beside(board.setup().unwrap(), 5, 150);
    assert!(left_out > 0, "every offer was worked out");
}

/// Plays a bot game of `setup` for `most` answers with playouts beside it; how many offers they left out.
fn playouts_beside(setup: GameSetup, seed: u64, most: usize) -> usize {
    let mut engine = Engine::new(setup).unwrap();
    let players = engine.state().players().len();
    let mut bots = bots_for(players, seed, PlayOptions::default());
    let mut left_out = 0;
    for answers in 0..=most {
        let Some(decision) = engine.decision().cloned() else {
            break;
        };
        if answers % EVERY == 0 && !engine.announcing() {
            let seat = decision.player;
            let none = Reading {
                seat,
                reads: |_, _, _| false,
            };
            let own = Reading {
                seat,
                reads: |_, seat, asked| asked == seat,
            };
            left_out += play_beside(&engine, none, seed);
            left_out += play_beside(&engine, own, seed);
        }
        let answer = bots[decision.player.index()].choose_in(&decision, engine.state());
        apply_answer(&mut engine, &decision, answer).unwrap();
    }
    left_out
}
