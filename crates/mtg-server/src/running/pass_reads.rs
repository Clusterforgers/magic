//! Goal: the passes for seats read the name and words of the ability on top of the stack and the names of the triggers' sources alone: in seeded four-seat bot games of Commander decks and of triggered abilities, where every seat yields to each ability it meets on the stack and holds a rule for each question about its own triggers, the runs of passes pass for yields and build no object view and work out no stack forecast.

use mtg_core::ids::PlayerId;
use mtg_engine::setup::GameSetup;
use mtg_engine::{Answer, Decision, DecisionKind, Engine, Event, GameState};
use mtg_protocol::{AutoSkip, AutoYield, forecasts_worked_out, object_views_built};
use mtg_testkit::RandomBot;
use rstest::rstest;

use super::Running;
use crate::pace::Pace;
use crate::stops::Stops;
use crate::yields::Yields;
use crate::{auto_skips, auto_yields};

/// Seats at the table.
const SEATS: usize = 4;

/// The answers a game is played for at least: a Commander game would take thousands to finish.
const ANSWERS: usize = 200;

/// The most answers a game is played for while it waits for a pass by a yield, as new corpus cards reshuffle its decks.
const MOST_ANSWERS: usize = 2_000;

/// What the runs of passes of one game did.
#[derive(Debug, Default)]
struct Tally {
    /// Runs of passes.
    runs: usize,
    /// Priority passes in them.
    passes: usize,
    /// Object views the runs built.
    views: u64,
    /// Stack forecasts the runs worked out.
    forecasts: u64,
    /// Yields and rules the seats took on.
    held: usize,
    /// Runs that began with a pass for a yield to the ability on top.
    by_yield: usize,
    /// Runs that began with an answer by a rule, which no game needs to have.
    by_rule: usize,
}

/// Takes on what the seats would ask for by "always" when `decision` is asked: every seat yields to each ability on the
/// stack, and the holder keeps the answer it gives about its own trigger and the order it gives its triggers. How many
/// yields and rules it took on.
fn take_on(stops: &mut Stops, state: &GameState, decision: &Decision, answer: &Answer) -> usize {
    let mut held = 0;
    for key in state
        .stack()
        .iter()
        .filter_map(|id| AutoYield::of(state, *id))
    {
        for seat in (0..SEATS).map(PlayerId::from_index) {
            if !stops.yields_to(seat, &key) {
                stops.set_auto_yield(seat, key.clone(), true);
                held += 1;
            }
        }
    }
    let seat = decision.player;
    match (&decision.kind, answer) {
        (DecisionKind::YesNo(_), Answer::YesNo(yes)) => {
            let Some(ability) = state
                .resolving()
                .and_then(|resolving| AutoYield::of(state, resolving.object()))
            else {
                return held;
            };
            stops.set_auto_skip(
                seat,
                AutoSkip::Answer {
                    ability,
                    yes: yes.0,
                },
            );
        }
        (DecisionKind::OrderTriggers(options), _) => {
            let Some(mut triggers) = options
                .triggers
                .iter()
                .map(|entry| auto_skips::trigger_key(entry, state))
                .collect::<Option<Vec<_>>>()
            else {
                return held;
            };
            triggers.sort();
            stops.set_auto_skip(seat, AutoSkip::Order { triggers });
        }
        _ => return held,
    }
    held + 1
}

/// Plays the seeded game of `setup` through the table with random bots for at most [`ANSWERS`] answers, the table
/// passing for the seats it does not ask after each.
fn play(setup: GameSetup, seed: u64) -> Tally {
    let pace = Pace {
        auto_pass: true,
        ..Pace::MANUAL
    };
    let mut running = Running::new(Engine::new(setup).expect("engine starts"), pace);
    let (mut stops, mut yields) = (Stops::new(SEATS), Yields::new(SEATS));
    let mut bots: Vec<RandomBot> = (0u64..)
        .take(SEATS)
        .map(|seat| RandomBot::new(seed, seat))
        .collect();
    let mut tally = Tally::default();
    for answered in 0..MOST_ANSWERS {
        if answered >= ANSWERS && tally.by_yield > 0 {
            break;
        }
        let (views, forecasts) = (object_views_built(), forecasts_worked_out());
        if let Some(decision) = running.engine.decision() {
            let state = running.engine.state();
            tally.by_yield += usize::from(auto_yields::passes_for(decision, &stops, state));
            tally.by_rule += usize::from(auto_skips::answer(decision, &stops, state).is_some());
        }
        let mut events = Vec::new();
        running
            .skip_idle(&mut events, &mut stops, &mut yields)
            .expect("the passes apply");
        tally.views += object_views_built() - views;
        tally.forecasts += forecasts_worked_out() - forecasts;
        tally.runs += 1;
        tally.passes += events
            .iter()
            .filter(|event| matches!(event, Event::PriorityPassed { .. }))
            .count();
        let Some(decision) = running.engine.decision().cloned() else {
            break;
        };
        let answer = bots[decision.player.index()].choose(&decision);
        tally.held += take_on(&mut stops, running.engine.state(), &decision, &answer);
        running.engine.apply(answer).expect("bot answers are legal");
    }
    tally
}

/// A family of seeded four-seat tables.
type Family = fn(u64) -> GameSetup;

fn commander(seed: u64) -> GameSetup {
    mtg_testkit::commander_fuzz_setup(SEATS, seed).expect("the corpus builds the decks")
}

fn triggered(seed: u64) -> GameSetup {
    mtg_testkit::triggered_fuzz_setup(SEATS, seed).expect("the corpus builds the decks")
}

#[rstest]
#[case::commander(commander, 2)]
#[case::triggered(triggered, 2)]
fn the_passes_read_keys_and_names_without_a_view(#[case] family: Family, #[case] seed: u64) {
    let tally = play(family(seed), seed);
    assert!(
        tally.runs > 50 && tally.passes > 50 && tally.by_yield > 0,
        "seed {seed}: the passes went by no yield: {tally:?}"
    );
    assert_eq!(
        (tally.views, tally.forecasts),
        (0, 0),
        "seed {seed}: the passes built views or forecasts: {tally:?}"
    );
}
