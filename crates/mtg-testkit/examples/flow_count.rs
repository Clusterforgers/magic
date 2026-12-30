//! Counts the questions one play asks: seeded bot games favour each card, and every cast, activation and resolution of it
//! is one flow. Prints a tab-separated line per card and flow with how often it was seen, the most and the usual number
//! of questions and the longest run of kinds: `flow_count <file with one card name per line> [seeds]`
//! (`docs/ui-measure.md`, How many questions a play asks). A question with one legal answer in sight counts as `auto`,
//! since the table answers it.
#![allow(clippy::print_stdout, clippy::unwrap_used)]

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use mtg_core::ids::ObjectId;
use mtg_engine::Engine;
use mtg_engine::choose::sole_answer;
use mtg_engine::decision::{Answer, Decision, DecisionKind, PriorityAction};
use mtg_engine::state::GameState;
use mtg_testkit::bot::apply_answer;
use mtg_testkit::harness::{PlayOptions, bots_for};
use mtg_testkit::smoke::smoke_setup;

/// Answers after which a game is left: one play is wanted, not a whole game.
const MOST_ANSWERS: usize = 700;

/// The flows seen of one card: per flow (`cast`, `activate 2`, `resolve`) the kinds asked, run by run.
type Seen = BTreeMap<String, Vec<Vec<String>>>;

fn main() {
    let mut args = std::env::args().skip(1);
    let list = args.next().unwrap();
    let seeds: u64 = args.next().map_or(3, |seeds| seeds.parse().unwrap());
    let names: Vec<String> = std::fs::read_to_string(list)
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect();
    let next = AtomicUsize::new(0);
    let print = Mutex::new(());
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism().map_or(2, usize::from) {
            scope.spawn(|| {
                while let Some(name) = names.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let seen = play(name, seeds);
                    let _line = print.lock().unwrap();
                    report(name, &seen);
                }
            });
        }
    });
}

/// Plays the card at two and at four seats for each seed and gathers its flows.
fn play(name: &str, seeds: u64) -> Seen {
    let mut seen = Seen::new();
    let Ok(card) = mtg_testkit::corpus::card(name) else {
        println!("{name}\tnot in the corpus");
        return seen;
    };
    for seed in 0..seeds {
        let seats = if seed % 2 == 0 { 2 } else { 4 };
        let options = PlayOptions {
            time_limit: Some(Duration::from_secs(10)),
            ..PlayOptions::default()
        };
        let mut bots: Vec<_> = bots_for(seats, seed, options)
            .into_iter()
            .map(|bot| bot.favouring(name))
            .collect();
        let Ok(mut engine) = Engine::new(smoke_setup(&card, seats, seed)) else {
            continue;
        };
        let mut flow: Option<(String, Vec<String>)> = None;
        for _ in 0..MOST_ANSWERS {
            let Some(decision) = engine.decision().cloned() else {
                break;
            };
            let answer = bots[decision.player.index()].choose_in(&decision, engine.state());
            if let Answer::Priority(action) = &answer {
                keep(&mut seen, flow.take());
                flow = begun(engine.state(), action, name).map(|what| (what, Vec::new()));
            } else if let Some((_, kinds)) = &mut flow {
                kinds.push(kind(engine.state(), &decision));
            }
            if apply_answer(&mut engine, &decision, answer).is_err() {
                break;
            }
        }
        keep(&mut seen, flow);
    }
    seen
}

/// The flow `action` begins when it is about the card `name`: a pass resolves the top of the stack.
fn begun(state: &GameState, action: &PriorityAction, name: &str) -> Option<String> {
    let is = |id: ObjectId| {
        state
            .object(id)
            .is_some_and(|object| object.card().name == name)
    };
    let source = |id: ObjectId| {
        state
            .object(id)
            .and_then(|object| object.ability())
            .map(|ability| ability.source().id)
    };
    match action {
        PriorityAction::Pass => {
            let top = *state.stack().last()?;
            (is(top) || source(top).is_some_and(is)).then(|| "resolve".to_owned())
        }
        PriorityAction::CastSpell(object) => is(*object).then(|| "cast".to_owned()),
        PriorityAction::Activate(ability) => {
            is(ability.object).then(|| format!("activate {}", ability.ability))
        }
        _ => None,
    }
}

fn keep(seen: &mut Seen, flow: Option<(String, Vec<String>)>) {
    if let Some((what, kinds)) = flow {
        seen.entry(what).or_default().push(kinds);
    }
}

/// The kind of `decision` in a word, `auto` for one the table answers by itself.
fn kind(state: &GameState, decision: &Decision) -> String {
    if sole_answer(state, decision).is_some() {
        return "auto".to_owned();
    }
    match &decision.kind {
        DecisionKind::ChooseCards(_) => "Cards".to_owned(),
        other => {
            let text = format!("{other:?}");
            let end = text.find(['(', ' ', '{']).unwrap_or(text.len());
            text[..end].trim_start_matches("Choose").to_owned()
        }
    }
}

/// One line per flow: card, flow, times seen, the usual and the most questions, the longest run.
fn report(name: &str, seen: &Seen) {
    for (what, runs) in seen {
        let asked = |run: &Vec<String>| run.iter().filter(|kind| *kind != "auto").count();
        let mut counts: Vec<usize> = runs.iter().map(asked).collect();
        counts.sort_unstable();
        let longest = runs
            .iter()
            .max_by_key(|run| asked(run))
            .cloned()
            .unwrap_or_default();
        println!(
            "{name}\t{what}\t{}\t{}\t{}\t{}",
            runs.len(),
            counts[counts.len() / 2],
            counts.last().copied().unwrap_or_default(),
            longest.join(" ")
        );
    }
}
