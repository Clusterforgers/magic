//! Goal: in seeded four-seat Commander bot games the batch of every move and every seat's and a spectator's whole view after it are byte-identical whether the views keep the words of each ability or word every ability afresh, and a move words only the abilities no earlier view on its thread showed: a handful, where wording every ability anew for each view takes hundreds.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use mtg_core::ids::PlayerId;
use mtg_engine::{Engine, Event, GameState};
use mtg_protocol::{
    EventBatch, StateView, project_events, spectator_viewer, with_fresh_wordings, wordings_worded,
};
use mtg_testkit::bot::apply_answer;
use mtg_testkit::{RandomBot, commander_fuzz_setup};
use rstest::rstest;

/// Seats at the table.
const SEATS: usize = 4;

/// One move: the state before it, its events and where they start in the log.
struct Move<'a> {
    before: &'a GameState,
    events: &'a [Event],
    from_seq: u64,
    engine: &'a Engine,
}

/// Every seat, then a spectator.
fn viewers(state: &GameState) -> Vec<PlayerId> {
    let mut all: Vec<PlayerId> = (0..SEATS).map(PlayerId::from_index).collect();
    all.push(spectator_viewer(state));
    all
}

/// Plays the seeded game of `seed` for `answers` answers with random bots, calling `step` for the opening events and
/// then for every answer.
fn play(seed: u64, answers: usize, mut step: impl FnMut(&Move<'_>)) {
    let setup = commander_fuzz_setup(SEATS, seed).expect("the corpus builds the decks");
    let initial = GameState::from_setup(&setup).expect("valid setup");
    let mut bots: Vec<RandomBot> = (0u64..)
        .take(SEATS)
        .map(|seat| RandomBot::new(seed, seat))
        .collect();
    let mut engine = Engine::new(setup).expect("engine starts");
    let opening = engine.events().to_vec();
    step(&Move {
        before: &initial,
        events: &opening,
        from_seq: 0,
        engine: &engine,
    });
    for _ in 0..answers {
        let Some(decision) = engine.decision().cloned() else {
            break;
        };
        let answer = bots[decision.player.index()].choose(&decision);
        let before = engine.state().clone();
        let from_seq = engine.events().len() as u64;
        let events = apply_answer(&mut engine, &decision, answer).expect("bot answers are legal");
        step(&Move {
            before: &before,
            events: &events,
            from_seq,
            engine: &engine,
        });
    }
}

/// The batches of `step` for every viewer.
fn batches(step: &Move<'_>, viewers: &[PlayerId]) -> Vec<EventBatch> {
    project_events(step.before, step.events, viewers, step.from_seq).expect("events project")
}

fn json<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_string(value).unwrap()
}

#[rstest]
fn every_view_is_the_same_with_the_words_kept(#[values(0, 1, 2, 3)] seed: u64) {
    let mut moves = 0;
    play(seed, 40, |step| {
        let viewers = viewers(step.engine.state());
        let kept = batches(step, &viewers);
        let fresh = with_fresh_wordings(|| batches(step, &viewers));
        assert_eq!(
            json(&kept),
            json(&fresh),
            "seed {seed}, move {moves}: a batch differs"
        );
        for viewer in &viewers {
            let state = step.engine.state();
            let kept = StateView::for_player(state, *viewer);
            let fresh = with_fresh_wordings(|| StateView::for_player(state, *viewer));
            assert_eq!(
                json(&kept),
                json(&fresh),
                "seed {seed}, move {moves}, viewer {viewer:?}: the view differs"
            );
        }
        moves += 1;
    });
    assert!(moves > 10, "seed {seed}: only {moves} moves");
}

/// The abilities the opening words at most: the cards in the seats' hands and command zones.
const OPENING_WORDINGS: u64 = 40;

/// The abilities a later move words at most.
const MOST_WORDINGS: u64 = 12;

/// The abilities the later moves of a game word in all at most, per hundred moves.
const WORDINGS_PER_100_MOVES: u64 = 50;

#[rstest]
fn a_move_words_only_the_abilities_no_earlier_view_showed(#[values(4, 5, 6, 7)] seed: u64) {
    let mut worded = Vec::new();
    let mut fresh = Vec::new();
    play(seed, 120, |step| {
        let viewers = viewers(step.engine.state());
        let start = wordings_worded();
        batches(step, &viewers);
        worded.push(wordings_worded() - start);
        if worded.len() % 20 == 0 {
            let start = wordings_worded();
            with_fresh_wordings(|| batches(step, &viewers));
            fresh.push(wordings_worded() - start);
        }
    });
    let (opening, later) = worded.split_first().expect("the opening is a move");
    assert!(
        *opening <= OPENING_WORDINGS,
        "seed {seed}: the opening words {opening} abilities"
    );
    let most = later.iter().copied().max().unwrap_or(0);
    let all: u64 = later.iter().sum();
    let moves = later.len() as u64;
    assert!(
        most <= MOST_WORDINGS && all * 100 <= WORDINGS_PER_100_MOVES * moves,
        "seed {seed}: {moves} moves word {all} abilities, up to {most} in one"
    );
    // Wording every ability afresh for each view would break a bound: the bounds measure the keeping. A quiet game, as
    // the seeded decks change with the corpus, breaks the one per hundred moves if no move of it breaks the one per move.
    let fresh_all: u64 = fresh.iter().sum();
    assert!(
        fresh.iter().any(|words| *words > MOST_WORDINGS)
            || fresh_all * 100 > WORDINGS_PER_100_MOVES * fresh.len() as u64,
        "seed {seed}: the views word at most {fresh:?} abilities afresh"
    );
}
