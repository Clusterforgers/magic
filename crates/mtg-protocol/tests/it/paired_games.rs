//! Goal: two games that differ in nothing but the names of one seat's hidden cards look the same to everybody else: with every corpus card that looks at, searches for, hides or picks cards in secret, played by the same answers in both games, the other seats and a spectator are sent byte for byte the same batches, snapshots, decisions and reasons, and the decision ids, clocks and sizes that follow from them, until a card of the hidden ones is shown to all.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_core::ids::PlayerId;
use mtg_engine::object::GameObject;
use mtg_engine::sight::revealed_hand;
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_engine::{Engine, Event, GameState};
use mtg_protocol::{AskingView, StateView, project_events};
use mtg_testkit::bot::apply_answer;
use mtg_testkit::cards::free_creature;
use mtg_testkit::corpus::{self, corpus};
use mtg_testkit::{Driver, RandomBot, Scenario, ready};

/// The two names that change places; the cards are alike in everything else.
const TWINS: [&str; 2] = ["Amber Twin", "Cobalt Twin"];

const WATCHERS: [PlayerId; 3] = [PlayerId(1), PlayerId(2), PlayerId(3)];

/// Who must not tell the games apart: of a card whose text has an opponent look at the hidden cards, the spectator alone.
fn watchers(card: &CardDefinition) -> &'static [PlayerId] {
    let rules = serde_json::to_string(card).unwrap();
    if rules.contains("PlayerLooksAtTop") {
        &WATCHERS[2..]
    } else {
        &WATCHERS
    }
}

/// What the rules of a card name when it deals in hidden cards.
const SECRETS: &[&str] = &[
    "Look",
    "Search",
    "Scry",
    "Surveil",
    "FaceDown",
    "face_down",
    "Manifest",
    "Cloak",
    "Hideaway",
    "Secret",
    "Discard",
    "Draw",
    "Morph",
    "Foretell",
    "Library",
    "Hand",
];

fn secretive(card: &CardDefinition) -> bool {
    let rules = serde_json::to_string(card).unwrap();
    SECRETS.iter().any(|word| rules.contains(word))
}

/// The game in which seat 0 holds `card`, its hidden cards named by `names` in turn.
fn game(card: &Arc<CardDefinition>, names: [&str; 2], seed: u64) -> Engine {
    let twins = names.map(|name| free_creature(name, 2, 2));
    let lands =
        ["Plains", "Island", "Swamp", "Mountain", "Forest"].map(|n| corpus::card(n).unwrap());
    let mut library: Vec<Arc<CardDefinition>> = Vec::new();
    for at in 0..30 {
        library.push(Arc::clone(&twins[at % 2]));
        if at % 3 == 0 {
            library.push(Arc::clone(&lands[at % 5]));
        }
    }
    let board = (0..20).map(|at| ready(Arc::clone(&lands[at % 5])));
    let mut table = Scenario::new(3)
        .seed(seed)
        .at(5, 0, Step::Main1)
        .hand(
            0,
            [
                Arc::clone(card),
                Arc::clone(&twins[0]),
                Arc::clone(&twins[1]),
            ],
        )
        .battlefield(0, board.chain([ready(free_creature("Own", 3, 3))]))
        .library(0, library);
    for seat in 1..3 {
        table = table
            .hand(seat, vec![free_creature("Theirs in hand", 1, 1); 3])
            .battlefield(seat, [ready(free_creature("Theirs", 2, 2))])
            .library(seat, vec![free_creature("Their card", 1, 1); 30]);
    }
    table.build().unwrap()
}

/// Whether a twin lies in the open: the table may tell the two games apart from here on.
fn shown(state: &GameState, events: &[Event]) -> bool {
    let twin = |object: &GameObject| TWINS.contains(&object.card().name.as_str());
    let open = state.objects().any(|object| {
        twin(object)
            && !matches!(object.zone(), Zone::Library(_) | Zone::Hand(_))
            && object.face_down().is_none()
    });
    // A rule plays the hand or the top card of the library revealed to every seat.
    let owner = PlayerId(0);
    let by_rule = revealed_hand(state, owner)
        .into_iter()
        .chain(state.revealed_top(owner))
        .any(|id| state.object(id).is_some_and(twin));
    open || by_rule
        || events
            .iter()
            .any(|event| matches!(event, Event::Revealed(_) | Event::FirstDrawRevealed { .. }))
}

/// What `viewer` is sent for `events`, and what it reads of the game after them.
fn told(before: &GameState, events: &[Event], engine: &Engine, viewer: PlayerId) -> Vec<String> {
    let batches = project_events(before, events, &[viewer], 0).unwrap();
    let mut out = vec![
        serde_json::to_string(&batches[0]).unwrap(),
        serde_json::to_string(&StateView::for_player(engine.state(), viewer)).unwrap(),
    ];
    if let Some(decision) = engine.decision().filter(|d| d.player == viewer) {
        out.push(serde_json::to_string(decision).unwrap());
        let asking = AskingView::in_game(engine, viewer, decision);
        out.push(serde_json::to_string(&asking).unwrap());
    }
    out
}

/// The steps compared, or where the two games differ for a watcher.
fn compare(card: &Arc<CardDefinition>, seed: u64, answers: usize) -> Result<usize, String> {
    let [one, two] = TWINS;
    let mut games = vec![game(card, [one, two], seed), game(card, [two, one], seed)];
    let mut bot = RandomBot::new(seed, 0).favouring(card.name.clone());
    for step in 0..answers {
        let Some(decision) = games[0].decision().cloned() else {
            return Ok(step);
        };
        let answer = bot.choose_in(&decision, games[0].state());
        let befores = [games[0].state().clone(), games[1].state().clone()];
        let mut logs = Vec::new();
        for engine in &mut games {
            let same = engine.decision().cloned().unwrap();
            let events = apply_answer(engine, &same, answer.clone()).or_else(|_| {
                let passive = Driver::passive_answer(&same);
                apply_answer(engine, &same, passive)
            });
            // An answer no game takes ends the pair here; both refuse it or it is a difference.
            logs.push(events.map_err(|error| error.to_string()));
        }
        let (first, second) = (&logs[0], &logs[1]);
        let (Ok(first), Ok(second)) = (first, second) else {
            return if first.is_err() && first.as_ref().err() == second.as_ref().err() {
                Ok(step)
            } else {
                Err(format!("step {step}: {answer:?}: only one game takes it"))
            };
        };
        if shown(games[0].state(), first) || shown(games[1].state(), second) {
            return Ok(step);
        }
        for &viewer in watchers(card) {
            let left = told(&befores[0], first, &games[0], viewer);
            let right = told(&befores[1], second, &games[1], viewer);
            if left != right {
                let at = left
                    .iter()
                    .zip(&right)
                    .find(|(a, b)| a != b)
                    .map(|(a, b)| difference(a, b));
                return Err(format!("step {step}, {viewer:?}, after {answer:?}: {at:?}"));
            }
        }
    }
    Ok(answers)
}

/// The text around the first place where `a` and `b` differ.
fn difference(a: &str, b: &str) -> String {
    let at = a.bytes().zip(b.bytes()).take_while(|(x, y)| x == y).count();
    let from = at.saturating_sub(120);
    a.chars().skip(from).take(220).collect()
}

#[test]
fn nobody_else_can_tell_two_games_apart_by_a_hidden_card() {
    let slice: usize = std::env::var("MTG_PAIRED_CARDS")
        .ok()
        .and_then(|text| text.parse().ok())
        .unwrap_or(150);
    let names: Vec<String> = corpus().unwrap().names().map(str::to_owned).collect();
    let cards: Vec<Arc<CardDefinition>> = names
        .iter()
        .filter_map(|name| corpus::card(name).ok())
        .filter(|card| secretive(card))
        .collect();
    assert!(
        cards.len() > 500,
        "the corpus deals in secrets: {}",
        cards.len()
    );
    let every = (cards.len() / slice).max(1);
    let picked: Vec<_> = cards.iter().step_by(every).collect();
    let workers = std::thread::available_parallelism().map_or(2, usize::from);
    let results: Vec<(String, Result<usize, String>)> = std::thread::scope(|scope| {
        let running: Vec<_> = (0..workers)
            .map(|worker| {
                let picked = &picked;
                scope.spawn(move || {
                    picked
                        .iter()
                        .skip(worker)
                        .step_by(workers)
                        .map(|card| (card.name.clone(), compare(card, 11, 40)))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        running
            .into_iter()
            .flat_map(|w| w.join().unwrap())
            .collect()
    });
    let steps: usize = results.iter().filter_map(|(_, r)| r.as_ref().ok()).sum();
    let told_apart: Vec<_> = results.iter().filter(|(_, r)| r.is_err()).collect();
    assert!(
        told_apart.is_empty(),
        "{} cards: {told_apart:#?}",
        told_apart.len()
    );
    assert!(steps > results.len() * 5, "{steps} steps compared");
}
