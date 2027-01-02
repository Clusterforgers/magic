//! What a Very Hard bot's thought costs: collects decisions worth a search from seeded four-seat Commander games of
//! Normal bots, has the Very Hard brain answer each and prints its rollouts and applied answers with a digest of the
//! answers, which a change that only makes the thought faster keeps (`docs/performance.md`, Bot thought):
//! `thought_cost [games] [positions a game] [first seed] [iterations] [--setup] [--timed SHARE]`. `--setup` thinks
//! nothing (the cost to subtract), `LEVEL=normal` has Normal answer decisions of every kind instead, `SENSE=n` thinks
//! with the common-sense rules up to n alone (`Knobs::sense`), `WITHOUT=n` without the rule n, `WITH=n` with the rule n
//! on trial, `COMBAT=1` with attacks and blocks compared by playing them on and `COMBAT=0` nowhere, `WINNER=n` and
//! `WINNER_AIM=1` judge by the model of who wins (`Knobs::winner`), `--timed` gives each thought that share of the live
//! clock instead of counting iterations. `TIMES=n` thinks everything n times and tells the shortest time; the mean and the
//! longest answer are of the shortest time of each.
#![allow(clippy::print_stdout, clippy::unwrap_used, clippy::cast_precision_loss)]

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::time::Instant;

use mtg_core::ids::PlayerId;
use mtg_engine::Engine;
use mtg_testkit::bot::{applied, apply_answer};
use mtg_testkit::brain::knobs::{knobs, on_trial, with_knobs};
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

/// The answer of `bot` to the decision pending in `engine`.
#[inline(never)]
fn thought(engine: &Engine, bot: &mut HeuristicBot, share: f64) -> String {
    let decision = engine.decision().unwrap();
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
    if let Ok(on) = std::env::var("COMBAT") {
        settings.combat_search = on == "1";
        settings.melee = on == "1";
    }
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
    if let Ok(with) = std::env::var("WITH") {
        rules.trial |= on_trial(with.parse().unwrap());
    }
    if let Ok(winner) = std::env::var("WINNER") {
        rules.winner = winner.parse().unwrap();
    }
    if let Ok(aim) = std::env::var("WINNER_AIM") {
        rules.winner_aim = aim.parse().unwrap();
    }
    let repeats = std::env::var("TIMES").map_or(1, |n| n.parse().unwrap());
    let (mut digest, mut secs, mut done) = (DefaultHasher::new(), f64::MAX, 0);
    let mut each = vec![f64::MAX; taken.len()];
    for _ in 0..repeats {
        digest = DefaultHasher::new();
        deep::reset_tally();
        let (from, started) = (applied(), Instant::now());
        // Normal's are the decisions of whole games: a seat keeps its bot through each, as at a table.
        let mut bots: Vec<(PlayerId, HeuristicBot)> = Vec::new();
        let mut turn = 0;
        for (engine, least) in taken.iter().zip(&mut each) {
            let seat = engine.decision().unwrap().player;
            let before = std::mem::replace(&mut turn, engine.state().turn().number());
            if !normal() || turn < before {
                bots.clear();
            }
            let at = bots.iter().position(|(player, _)| *player == seat);
            let at = at.unwrap_or_else(|| {
                bots.push((seat, HeuristicBot::new(7, seat, settings)));
                bots.len() - 1
            });
            let bot = &mut bots[at].1;
            let asked = Instant::now();
            let answer = with_knobs(rules, || thought(engine, bot, timed.unwrap_or(1.0)));
            *least = least.min(1000.0 * asked.elapsed().as_secs_f64());
            if args.iter().any(|a| a == "--show") {
                println!("{answer}");
            }
            answer.hash(&mut digest);
        }
        secs = secs.min(started.elapsed().as_secs_f64());
        done = applied() - from;
    }
    println!(
        "{} rollouts, {} answers applied, {secs:.4} s: {:.1} rollouts and {:.0} answers a second; digest {:016x}",
        deep::iterations(),
        done,
        deep::iterations() as f64 / secs,
        done as f64 / secs,
        digest.finish()
    );
    println!(
        "{:.3} ms an answer, {:.1} ms the longest",
        each.iter().sum::<f64>() / each.len().max(1) as f64,
        each.iter().copied().fold(0.0, f64::max)
    );
}
