//! Goal: in seeded four-seat Commander bot games the batch of every move for every seat and a spectator is byte-identical whether the views of the move before are kept and the engine's state is read or every view is built from a folded copy, also when a viewer comes later, the views are forgotten or a position is skipped; and a move builds a fraction of the object views.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use mtg_core::ids::PlayerId;
use mtg_engine::{Engine, Event, GameState};
use mtg_protocol::{
    EventBatch, KeptViews, object_views_built, project_events, project_move, spectator_viewer,
};
use mtg_testkit::bot::apply_answer;
use mtg_testkit::{RandomBot, commander_fuzz_setup};
use rstest::rstest;

/// Seats at the table.
const SEATS: usize = 4;

/// Answers a game gets.
const ANSWERS: usize = 60;

/// Plays the seeded game of `seed`, calling `step` with the state before each answer, its events, where they start in
/// the log and the engine after it.
fn play(seed: u64, mut step: impl FnMut(usize, &GameState, &[Event], u64, &Engine)) {
    let setup = commander_fuzz_setup(SEATS, seed).expect("the corpus builds the decks");
    let mut bots: Vec<RandomBot> = (0u64..)
        .take(SEATS)
        .map(|seat| RandomBot::new(seed, seat))
        .collect();
    let mut engine = Engine::new(setup).expect("engine starts");
    for at in 0..ANSWERS {
        let Some(decision) = engine.decision().cloned() else {
            break;
        };
        let answer = bots[decision.player.index()].choose(&decision);
        let before = engine.state().twin();
        let from_seq = engine.events().len() as u64;
        let events = apply_answer(&mut engine, &decision, answer).expect("bot answers are legal");
        step(at, &before, &events, from_seq, &engine);
    }
}

fn json(batches: &[EventBatch]) -> String {
    serde_json::to_string(batches).unwrap()
}

/// How a server's viewers and views change between moves.
#[derive(Clone, Copy, PartialEq)]
enum Table {
    /// The same viewers at every move.
    Steady,
    /// A viewer joins or leaves at every third move.
    Joining,
    /// The views are forgotten at every third move, as a cut of the log does.
    Forgotten,
    /// Every third move is shown to nobody.
    Skipped,
}

#[rstest]
fn a_move_shown_from_kept_views_is_the_move_shown_afresh(
    #[values(Table::Steady, Table::Joining, Table::Forgotten, Table::Skipped)] table: Table,
    #[values(0, 1, 2)] seed: u64,
) {
    let mut kept = KeptViews::default();
    let mut moves = 0;
    play(seed, |at, before, events, from_seq, engine| {
        let mut viewers: Vec<PlayerId> = (0..SEATS).map(PlayerId::from_index).collect();
        viewers.push(spectator_viewer(before));
        let third = at % 3 == 0;
        match table {
            Table::Joining if third => {
                viewers.remove(at % SEATS);
            }
            Table::Forgotten if third => kept.forget(),
            Table::Skipped if third => return,
            _ => {}
        }
        let fresh = project_events(before, events, &viewers, from_seq).unwrap();
        // The engine's own state and a folded copy show the same.
        let after = (at % 2 == 0).then(|| engine.state());
        let shown = project_move(before, after, events, &viewers, from_seq, &mut kept).unwrap();
        assert_eq!(json(&shown), json(&fresh), "seed {seed}, move {at}");
        moves += 1;
    });
    assert!(moves > 25, "seed {seed}: only {moves} moves");
}

#[rstest]
fn a_move_builds_the_views_of_one_state(#[values(0, 1)] seed: u64) {
    let mut kept = KeptViews::default();
    let (mut steady, mut afresh, mut alone) = (0, 0, 0);
    play(seed, |at, before, events, from_seq, engine| {
        let viewers: Vec<PlayerId> = (0..SEATS).map(PlayerId::from_index).collect();
        let from = object_views_built();
        project_move(
            before,
            Some(engine.state()),
            events,
            &viewers,
            from_seq,
            &mut kept,
        )
        .unwrap();
        let middle = object_views_built();
        project_events(before, events, &viewers, from_seq).unwrap();
        if at > 0 {
            steady += middle - from;
            let whole = object_views_built();
            afresh += whole - middle;
            project_events(before, events, &viewers[..1], from_seq).unwrap();
            alone += object_views_built() - whole;
        }
    });
    assert!(steady > 0, "seed {seed}: no view was built");
    assert!(
        steady * 100 <= afresh * 55,
        "seed {seed}: {steady} views built against {afresh} afresh"
    );
    assert!(
        afresh <= alone * 3,
        "seed {seed}: {SEATS} viewers build {afresh} views against {alone} for one"
    );
}
