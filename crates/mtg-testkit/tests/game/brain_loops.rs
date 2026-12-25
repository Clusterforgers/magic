//! Goal: a bot that finds a loop that grows without end runs it once a turn, a hundred times, and then lets it end: it neither runs it again when it is offered anew nor keeps making the choice that drives it, in play and in the games it plays out in its head.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use mtg_engine::Event;
use mtg_engine::decision::{Answer, DecisionKind, PriorityAction};
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_testkit::bot::apply_answer;
use mtg_testkit::brain::{Horizon, Level, Search, Settings, brain, paced_brain};
use mtg_testkit::cards::{forest, plains};
use mtg_testkit::corpus::card;
use mtg_testkit::loop_answer::GROWING;
use mtg_testkit::{Scenario, ready};
use rstest::rstest;

use crate::common::pid;

/// Most answers the table takes to the end of the turn: a hundred iterations are one answer.
const ANSWERS: usize = 400;

/// A table of `seats` whose seat 0 can start a loop a "may" drives: Enchanted Evening makes Ondu Spiritdancer an
/// enchantment, so each copy it makes copies itself; two Felidar Guardians blink each other for nothing.
fn table(seats: usize, starts: &str, beside: &str) -> Scenario {
    let mut mine = vec![ready(card(beside).unwrap())];
    mine.extend((0..8).map(|_| ready(plains())));
    mine.extend((0..8).map(|_| ready(forest())));
    let mut scenario = Scenario::new(seats)
        .at(5, 0, Step::Main1)
        .hand(0, [card(starts).unwrap()])
        .battlefield(0, mine);
    for seat in 0..seats {
        scenario = scenario.library(seat, (0..20).map(|_| forest()));
    }
    scenario
}

#[rstest]
fn a_bot_runs_a_growing_loop_once_and_lets_it_end(
    #[values(Level::Easy, Level::Normal, Level::Hard)] level: Level,
    #[values(
        ("Ondu Spiritdancer", "Enchanted Evening"),
        ("Felidar Guardian", "Felidar Guardian")
    )]
    cards: (&str, &str),
    #[values(2, 4)] seats: usize,
    #[values(1, 2)] seed: u64,
) {
    let mut table = table(seats, cards.0, cards.1).build().unwrap();
    let mut bots: Vec<_> = (0..seats)
        .map(|seat| match level {
            Level::Hard => paced_brain(level, seed, pid(seat)),
            _ => brain(level, seed, pid(seat), false),
        })
        .collect();
    let mut answers = 0;
    while let Some(decision) = table.decision().cloned() {
        if table.state().turn().number() != 5 {
            break;
        }
        let answer = bots[decision.player.index()].choose(&decision, Some(&table));
        apply_answer(&mut table, &decision, answer).unwrap();
        answers += 1;
        let permanents = table.state().zone(Zone::Battlefield).len();
        assert!(
            answers < ANSWERS && permanents < 150,
            "{answers} answers, {permanents} permanents"
        );
    }
    let run: Vec<u32> = table
        .events()
        .iter()
        .filter_map(|event| match event {
            Event::LoopRepeated(summary) => Some(summary.iterations),
            _ => None,
        })
        .collect();
    assert!(
        run.len() <= 1 && run.iter().all(|times| *times <= GROWING),
        "{run:?}"
    );
    if level != Level::Easy && cards.0 == "Ondu Spiritdancer" {
        assert_eq!(run, [GROWING]);
    }
}

/// A loop played out in a simulation is cut short: a few rounds show what it is worth.
#[rstest]
fn a_simulated_loop_makes_few_tokens(
    #[values(Settings::NORMAL, Settings::HARD)] settings: Settings,
    #[values(1, 2, 3)] seed: u64,
) {
    let table = table(2, "Ondu Spiritdancer", "Enchanted Evening")
        .build()
        .unwrap();
    let mut search = Search::new(pid(0), settings.untimed(), seed);
    let DecisionKind::Priority(options) = &table.decision().unwrap().kind else {
        panic!("{:?}", table.decision());
    };
    let cast = Answer::Priority(PriorityAction::CastSpell(options.castable[0]));
    let (_, after) = search
        .play_out(table.clone(), cast, Horizon::Settle)
        .unwrap();
    let permanents = after.state().zone(Zone::Battlefield).len();
    assert!((20..60).contains(&permanents), "{permanents} permanents");
}
