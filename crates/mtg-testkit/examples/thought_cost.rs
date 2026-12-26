//! What a Very Hard bot's thought costs: collects decisions worth a search from seeded four-seat Commander games of
//! Normal bots, has the Very Hard brain answer each and prints its rollouts and applied answers with a digest of the
//! answers, which a change that only makes the thought faster keeps (`docs/performance.md`, Bot thought):
//! `thought_cost [games] [positions a game] [first seed] [iterations] [--setup] [--timed SHARE]`. `--setup` thinks
//! nothing (the cost to subtract), `LEVEL=normal` has Normal answer decisions of every kind instead, `SENSE=n` thinks
//! with the common-sense rules up to n alone (`Knobs::sense`), `WITHOUT=n` without the rule n, `--timed` gives each thought that share of the live clock instead of counting
//! iterations.
#![allow(clippy::print_stdout, clippy::unwrap_used, clippy::cast_precision_loss)]

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::time::Instant;

use mtg_engine::Engine;
use mtg_testkit::bot::{applied, apply_answer};
use mtg_testkit::brain::knobs::{knobs, with_knobs};
use mtg_testkit::brain::{HeuristicBot, Level, SeatBrain, Settings, brain, deep};

/// The first turn whose decisions are taken: every seat has had two.
const FROM_TURN: u32 = 9;

/// Every how many decisions worth a search one is taken.
const STRIDE: usize = 5;

/// Whether Normal's answers are counted instead of Very Hard's.
fn normal() -> bool {
    std::env::var("LEVEL").is_ok_and(|level| level == "normal")
}

/// Up to `most` decisions worth a search of the game `seed`.
fn positions(seed: u64, most: usize) -> Vec<Engine> {
    let setup = mtg_testkit::commander_fuzz_setup(4, seed).unwrap();
    let mut engine = Engine::new(setup).unwrap();
    let mut brains: Vec<_> = engine
        .state()
        .players()
        .iter()
        .map(|player| brain(Level::Normal, seed, player.id(), false))
        .collect();
    let (mut found, mut met) = (Vec::new(), 0);
    while found.len() < most {
        let Some(decision) = engine.decision().cloned() else {
            break;
        };
        let turn = engine.state().turn().number();
        if turn > 40 {
            break;
        }
        if turn >= FROM_TURN
            && (normal()
                || !deep::candidates(&engine, decision.player, &decision, &[], 40, 4).is_empty())
        {
            // Normal's are cheap and most ask for nothing: each one counts.
            let stride = if normal() { 1 } else { STRIDE };
            if met % stride == 0 {
                found.push(engine.clone());
            }
            met += 1;
        }
        let answer = brains[decision.player.index()].choose(&decision, Some(&engine));
        apply_answer(&mut engine, &decision, answer).unwrap();
    }
    found
}

/// The Very Hard answer to the decision pending in `engine`.
#[inline(never)]
fn thought(engine: &Engine, settings: Settings, share: f64) -> String {
    let decision = engine.decision().unwrap();
    let mut bot = HeuristicBot::new(7, decision.player, settings);
    bot.set_budget(share);
    format!("{:?}", bot.choose(decision, Some(engine)))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let numbers: Vec<u64> = args.iter().filter_map(|a| a.parse().ok()).collect();
    let number = |at: usize, default: u64| numbers.get(at).copied().unwrap_or(default);
    let (games, most, first) = (number(0, 4), number(1, 4), number(2, 0));
    let timed = args
        .iter()
        .position(|a| a == "--timed")
        .and_then(|at| args.get(at + 1))
        .and_then(|share| share.parse::<f64>().ok());
    let mut settings = if normal() {
        Settings::NORMAL
    } else {
        Settings::VERY_HARD
    };
    if timed.is_none() {
        settings = settings.untimed();
        if let Some(deep) = settings.deep.as_mut() {
            deep.iterations = u32::try_from(number(3, 48)).unwrap();
        }
    }
    let taken: Vec<Engine> = (first..first + games)
        .flat_map(|seed| positions(seed, usize::try_from(most).unwrap()))
        .collect();
    let permanents: usize = taken
        .iter()
        .map(|e| e.state().zone(mtg_engine::zones::Zone::Battlefield).len())
        .sum();
    println!(
        "{} positions, {:.0} permanents each",
        taken.len(),
        permanents as f64 / taken.len().max(1) as f64
    );
    if args.iter().any(|a| a == "--setup") {
        return;
    }
    let mut rules = knobs();
    if let Ok(sense) = std::env::var("SENSE") {
        rules.sense = sense.parse().unwrap();
    }
    if let Ok(without) = std::env::var("WITHOUT") {
        rules.without = without.parse().unwrap();
    }
    let mut digest = DefaultHasher::new();
    deep::reset_tally();
    let (from, started) = (applied(), Instant::now());
    for engine in &taken {
        let answer = with_knobs(rules, || thought(engine, settings, timed.unwrap_or(1.0)));
        if args.iter().any(|a| a == "--show") {
            println!("{answer}");
        }
        answer.hash(&mut digest);
    }
    let secs = started.elapsed().as_secs_f64();
    println!(
        "{} rollouts, {} answers applied, {secs:.2} s: {:.1} rollouts and {:.0} answers a second; digest {:016x}",
        deep::iterations(),
        applied() - from,
        deep::iterations() as f64 / secs,
        (applied() - from) as f64 / secs,
        digest.finish()
    );
}
