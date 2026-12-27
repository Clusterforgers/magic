//! What an engine answer costs on the boards a bot's playout meets (`mtg_testkit::playout_boards`): plays each on with the
//! quick answers of a rollout and prints a digest of the questions, answers and events, which a change that only makes the
//! engine faster keeps (`docs/performance.md`, Playouts): `board_cost [board|all] [answers] [--setup]`, `CARDS=<file>`
//! keeps the cards of the boards in a file. Callgrind with
//! `--collect-atstart=no --toggle-collect='board_cost::play_on'` counts the answers alone.
#![allow(clippy::print_stdout, clippy::unwrap_used)]

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Arc;
use std::time::Instant;

use mtg_cards::CardDefinition;
use mtg_core::ids::PlayerId;
use mtg_engine::Engine;
use mtg_testkit::bot::apply_answer;
use mtg_testkit::brain::deep::rollout_settings;
use mtg_testkit::brain::eval::Weights;
use mtg_testkit::brain::{Search, reading};
use mtg_testkit::corpus::card;
use mtg_testkit::playout_boards::PlayoutBoard;

/// The boards by name, their cards read from the file `CARDS` names, which is written when it is not there: the corpus
/// takes callgrind minutes to load.
fn boards() -> Vec<(PlayoutBoard, Engine)> {
    let file = std::env::var_os("CARDS");
    let kept: BTreeMap<String, CardDefinition> = file
        .as_ref()
        .and_then(|file| std::fs::read(file).ok())
        .map_or_default(|bytes| serde_json::from_slice(&bytes).unwrap());
    let used = RefCell::new(BTreeMap::new());
    let read = |name: &str| {
        let found = match used.borrow().get(name) {
            Some(found) => Arc::clone(found),
            None => match kept.get(name) {
                Some(found) => Arc::new(found.clone()),
                None => card(name)?,
            },
        };
        used.borrow_mut()
            .insert(name.to_owned(), Arc::clone(&found));
        Ok(found)
    };
    let made = PlayoutBoard::ALL.map(|board| {
        (
            board,
            Engine::new(board.setup_with(&read).unwrap()).unwrap(),
        )
    });
    if let Some(file) = file.filter(|_| kept.is_empty()) {
        let cards: BTreeMap<_, _> = used
            .borrow()
            .iter()
            .map(|(name, card)| (name.clone(), (**card).clone()))
            .collect();
        std::fs::write(file, serde_json::to_vec(&cards).unwrap()).unwrap();
    }
    made.into()
}

/// Plays `engine` on for `most` answers as a rollout does; every answer with the events that followed.
#[inline(never)]
fn play_on(board: PlayoutBoard, mut engine: Engine, most: usize) -> (Engine, Vec<String>) {
    let seat = PlayerId::from_index(0);
    let mut policy = Search::new(seat, rollout_settings(Weights::NORMAL), 3).judged(true);
    policy.prime(&engine);
    engine.set_reading(Some(reading::rollout(seat)));
    let mut said = Vec::new();
    while said.len() < most
        && !board.is_over(engine.state(), said.len())
        && let Some(decision) = engine.decision().cloned()
    {
        let answer = board
            .scripted(&engine, &decision)
            .unwrap_or_else(|| policy.quick(&engine, &decision));
        let events = apply_answer(&mut engine, &decision, answer.clone()).unwrap();
        said.push(note(&decision, &answer, &events));
    }
    (engine, said)
}

/// What a digest reads of one answer.
#[inline(never)]
fn note(
    decision: &mtg_engine::decision::Decision,
    answer: &mtg_engine::decision::Answer,
    events: &[mtg_engine::Event],
) -> String {
    if std::env::var_os("DIGEST").is_none() {
        return String::new();
    }
    // Why a card cannot be played is told to no playout.
    let mut decision = decision.clone();
    if let mtg_engine::decision::DecisionKind::Priority(options) = &mut decision.kind {
        options.unplayable.clear();
    }
    format!("{decision:?} {answer:?} {events:?}")
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let most = args.iter().find_map(|a| a.parse().ok()).unwrap_or(400);
    let setup_only = args.iter().any(|a| a == "--setup");
    let named = |board: &PlayoutBoard| args.iter().any(|a| a == board.name());
    let all = !PlayoutBoard::ALL.iter().any(&named);
    for (board, engine) in boards() {
        if !all && !named(&board) {
            continue;
        }
        if setup_only {
            continue;
        }
        let started = Instant::now();
        let (engine, said) = play_on(board, engine, most);
        let took = started.elapsed();
        let mut digest = DefaultHasher::new();
        said.hash(&mut digest);
        println!(
            "{}: {} answers to turn {}, {} permanents, {took:.1?}, state {:016x}, digest {:016x}",
            board.name(),
            said.len(),
            engine.state().turn().number(),
            engine
                .state()
                .zone(mtg_engine::zones::Zone::Battlefield)
                .len(),
            engine.state_hash(),
            digest.finish()
        );
    }
}
