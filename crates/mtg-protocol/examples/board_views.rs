//! What the views of a move cost on the boards a bot's playout meets (`mtg_testkit::playout_boards`): plays each on as
//! `board_cost` does and makes the batch of every answer for four seats and a spectator, as a table does
//! (`docs/performance.md`, Playouts): `board_views [board|all] [answers]`. It prints the bytes of the messages and a digest
//! of them, which a change that only makes the views cheaper keeps. Callgrind with
//! `--collect-atstart=no --toggle-collect='board_views::show'` counts the views alone.
#![allow(clippy::print_stdout, clippy::unwrap_used)]

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::time::{Duration, Instant};

use mtg_core::ids::PlayerId;
use mtg_engine::{Engine, Event, GameState};
use mtg_protocol::{EventBatch, KeptViews, Viewer, project_move};
use mtg_testkit::bot::apply_answer;
use mtg_testkit::brain::Search;
use mtg_testkit::brain::deep::rollout_settings;
use mtg_testkit::brain::eval::Weights;
use mtg_testkit::playout_boards::{PlayoutBoard, SEATS};

/// The batches of one answer.
#[inline(never)]
fn show(
    before: &GameState,
    after: &GameState,
    events: &[Event],
    viewers: &[Viewer],
    from: usize,
    kept: &mut KeptViews,
) -> Vec<EventBatch> {
    let from = u64::try_from(from).unwrap();
    project_move(before, Some(after), events, viewers, from, kept).unwrap()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let most = args.iter().find_map(|a| a.parse().ok()).unwrap_or(400);
    let named = |board: &PlayoutBoard| args.iter().any(|a| a == board.name());
    let all = !PlayoutBoard::ALL.iter().any(&named);
    let viewers: Vec<Viewer> = (0..SEATS)
        .map(|seat| Viewer::from(PlayerId::from_index(seat)))
        .chain([Viewer::spectator(SEATS, None, [])])
        .collect();
    for board in PlayoutBoard::ALL.into_iter().filter(|b| all || named(b)) {
        let mut engine = Engine::new(board.setup().unwrap()).unwrap();
        let mut policy = Search::new(
            PlayerId::from_index(0),
            rollout_settings(Weights::NORMAL),
            3,
        )
        .judged(true);
        let mut kept = KeptViews::default();
        let mut digest = DefaultHasher::new();
        let (mut given, mut bytes, mut largest) = (0, 0, 0);
        let (mut took, mut slowest) = (Duration::ZERO, Duration::ZERO);
        while given < most
            && !board.is_over(engine.state(), given)
            && let Some(decision) = engine.decision().cloned()
        {
            let answer = board
                .scripted(&engine, &decision)
                .unwrap_or_else(|| policy.quick(&engine, &decision));
            let (before, from) = (engine.state().twin(), engine.events().len());
            let events = apply_answer(&mut engine, &decision, answer).unwrap();
            let started = Instant::now();
            let batches = show(&before, engine.state(), &events, &viewers, from, &mut kept);
            let once = started.elapsed();
            took += once;
            slowest = slowest.max(once);
            for batch in &batches {
                let json = serde_json::to_vec(batch).unwrap();
                json.hash(&mut digest);
                bytes += json.len();
                largest = largest.max(json.len());
            }
            given += 1;
        }
        println!(
            "{}: {given} answers, views {took:.1?}, slowest {slowest:.1?}, {} kB sent, largest message {} kB, digest {:016x}",
            board.name(),
            bytes / 1000,
            largest / 1000,
            digest.finish()
        );
    }
}
