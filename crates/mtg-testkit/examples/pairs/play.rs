//! Games of Normal, the decisions in them where the evaluation reads another answer as close to the bot's, and each
//! answer played on to the end of the game in the same redealt worlds.

use std::io::Write;
use std::ops::Range;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use mtg_core::ids::PlayerId;
use mtg_engine::decision::{Answer, DecisionKind, PriorityAction};
use mtg_engine::zones::Zone;
use mtg_engine::{Decision, Engine};
use mtg_testkit::brain::eval::{Weights, evaluate_with, facing, terms};
use mtg_testkit::brain::windows::Windows;
use mtg_testkit::brain::{
    HeuristicBot, Horizon, Level, Search, SeatBrain, Seen, Settings, brain, deep, winner,
};
use mtg_testkit::overlooked::judge::redealt;
use mtg_testkit::overlooked::playout::{Ended, play_on};
use mtg_testkit::overlooked::sample::{Limits, sample};
use mtg_testkit::overlooked::{Bounds, Policy, Sort, Spot, kinds, show};
use mtg_testkit::sense::decks::{Mode, table};

use crate::rows::{Played, Row, challenger, write};

/// The points of the evaluation within which another answer is close to the bot's: a card and a half with its body.
const CLOSE: f64 = 12.0;
/// The answers compared with the bot's at most, the closest ones.
const OTHERS: usize = 3;
/// The fresh worlds are counted from here.
const FRESH: usize = 1 << 20;
/// Where a game played on stops.
const BOUNDS: Bounds = Bounds {
    answers: 6_000,
    turns: 80,
    permanents: 160,
};

/// The mode called `name`.
pub fn mode(name: &str) -> Mode {
    match name {
        "duel" => Mode::Duel,
        "pod" => Mode::Pod,
        other => panic!("unknown mode {other}"),
    }
}

/// How far the table an answer is judged by lies ahead.
pub fn horizon(decision: &Decision) -> Horizon {
    match decision.kind {
        DecisionKind::DeclareAttackers(_) | DecisionKind::DeclareBlockers(_) => {
            Horizon::EndOfCombat
        }
        _ => Horizon::Settle,
    }
}

/// The table `answer` leads to in `world`, for `seat`.
fn led_to(world: &Engine, decision: &Decision, answer: &Answer, key: u64) -> Option<Engine> {
    let pass = *answer == Answer::Priority(PriorityAction::Pass);
    if pass && world.state().stack().is_empty() {
        return Some(world.clone());
    }
    Search::new(decision.player, Settings::NORMAL.untimed(), key)
        .play_out(world.clone(), answer.clone(), horizon(decision))
        .map(|(_, after)| *after)
}

/// The numbers read of the table `seen`: each of the model of who wins for the seat, then their mean over its
/// opponents, then those of the likeliest to win, then the terms of the evaluation and what it makes of them.
pub fn reads(seen: &Seen<'_>) -> Vec<f32> {
    let bodies = seen.bodies();
    let sides = winner::read(seen, &bodies).sides;
    let scores = winner::dangers(seen, &bodies);
    let mut own = vec![0.0; winner::READS];
    let (mut mean, mut first) = (own.clone(), own.clone());
    let (mut others, mut most) = (0.0_f32, f64::MIN);
    for (side, (_, danger)) in sides.iter().zip(&scores) {
        if seen.is_teammate(side.player) {
            own = side.reads.to_vec();
            continue;
        }
        others += 1.0;
        for (sum, read) in mean.iter_mut().zip(&side.reads) {
            *sum += read;
        }
        if *danger > most {
            (most, first) = (*danger, side.reads.to_vec());
        }
    }
    for sum in &mut mean {
        *sum /= others.max(1.0);
    }
    let terms = terms(seen);
    let sum = |of: &dyn Fn(&mtg_testkit::brain::eval::TeamTerms) -> f64| {
        terms.others.iter().map(of).sum::<f64>()
    };
    let threats = |of: &dyn Fn(&mtg_testkit::brain::eval::Threats) -> f64| {
        terms.threats.iter().map(of).sum::<f64>()
    };
    let yes = |it: bool| f64::from(u8::from(it));
    let more = [
        terms.own.cards,
        terms.own.board,
        terms.own.early,
        terms.own.late,
        terms.own.life,
        terms.own.fixed,
        sum(&|t| t.cards),
        sum(&|t| t.board),
        sum(&|t| t.early),
        sum(&|t| t.late),
        sum(&|t| t.life),
        sum(&|t| t.fixed),
        terms.held,
        threats(&|t| t.against),
        threats(&|t| yes(t.against_lethal)),
        threats(&|t| t.ours),
        threats(&|t| yes(t.ours_lethal)),
        yes(terms.decided == Some(true)),
        yes(terms.decided == Some(false)),
        if terms.decided.is_some() {
            0.0
        } else {
            terms.score(&Weights::NORMAL)
        },
    ];
    [own, mean, first, more.map(|n| n as f32).to_vec()].concat()
}

/// The answers to the decision of `spot` within [`CLOSE`] of the bot's own (`DEAR=1`: beyond), which comes first, each with what it leads to.
fn close(spot: &Spot, key: u64) -> Vec<(Answer, Played)> {
    let Some(decision) = spot.engine.decision().cloned() else {
        return Vec::new();
    };
    let seat = decision.player;
    let world = redealt(&spot.engine, seat, key, 0);
    let settings = Settings::NORMAL.untimed();
    let listed = deep::candidates(
        &world,
        seat,
        &decision,
        &[],
        settings.forecasts,
        settings.targets,
    );
    if listed.is_empty() {
        return Vec::new();
    }
    let mut answers = vec![spot.chosen.clone()];
    answers.extend(listed.into_iter().chain(spot.tried.iter().cloned()));
    let answers = deep::distinct(&world, answers);
    let costs = HeuristicBot::new(key, seat, settings).costs(&world, &answers, key);
    let before = Seen::new(world.state(), seat);
    let mut judged: Vec<(Answer, Played)> = Vec::new();
    for (at, answer) in answers.iter().enumerate() {
        let after = led_to(&world, &decision, answer, key);
        let Some(after) = after else {
            if at == 0 {
                return Vec::new();
            }
            continue;
        };
        let (score, reads) = facing(&before, false, || {
            let seen = Seen::new(after.state(), seat);
            (evaluate_with(&seen, Weights::NORMAL), reads(&seen))
        });
        let played = Played {
            words: show::words(&spot.engine, answer).replace(['\t', '\n'], " "),
            kind: kinds::kind(&spot.engine, &decision, &spot.chosen, answer),
            score: score - costs[at],
            reads,
            ..Played::default()
        };
        judged.push((answer.clone(), played));
    }
    let own = judged[0].1.score;
    let far = |score: f64| (score - own).abs();
    let mut rest = judged.split_off(1);
    let dear = std::env::var("DEAR").is_ok();
    rest.retain(|(_, played)| (far(played.score) > CLOSE) == dear);
    rest.sort_by(|a, b| far(a.1.score).total_cmp(&far(b.1.score)));
    rest.truncate(OTHERS);
    judged.extend(rest);
    judged
}

/// Normal at every seat.
const NORMAL: Policy = Policy::Bots(Settings::NORMAL.untimed());

/// Plays the answers `who` in `worlds`, counted from `from`, and adds the results to the look `into` picks.
fn race(
    spot: &Spot,
    answers: &mut [(Answer, Played)],
    who: &[usize],
    worlds: Range<usize>,
    key: u64,
    policy: Policy,
    into: fn(&mut Played) -> &mut [f64; 4],
) {
    let Some(seat) = spot.engine.decision().map(|decision| decision.player) else {
        return;
    };
    let won = |ended: &Ended| f64::from(u8::from(ended.won));
    for world in worlds {
        let table = redealt(&spot.engine, seat, key, world);
        let luck = key ^ (world as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let ends: Vec<Option<Ended>> = who
            .iter()
            .map(|at| {
                play_on(
                    table.clone(),
                    answers[*at].0.clone(),
                    seat,
                    policy,
                    luck,
                    BOUNDS,
                )
            })
            .collect();
        // A world counts only when every answer was taken there.
        if ends.iter().any(Option::is_none) {
            continue;
        }
        let ends: Vec<Ended> = ends.into_iter().flatten().collect();
        for (at, end) in who.iter().zip(&ends) {
            let look = into(&mut answers[*at].1);
            look[0] += 1.0;
            look[1] += won(end);
            look[2] += end.share;
            look[3] += (won(end) - won(&ends[0])).powi(2);
        }
    }
}

/// The table of the game `seed` at a decision, as the seat that decides sees it.
fn board(engine: &Engine, seed: u64) -> String {
    let Some(seat) = engine.decision().map(|decision| decision.player) else {
        return String::new();
    };
    let (state, seen) = (engine.state(), Seen::new(engine.state(), seat));
    let mut text = format!("deal {seed}, turn {}", state.turn().number());
    let named = |id| seen.card(id).map_or("?", |card| card.name.as_str());
    for player in state.alive_players() {
        let life = state.player(player).map_or(0, |p| p.life());
        let hand = state.zone(Zone::Hand(player));
        let who = if player == seat { "it" } else { "other" };
        text += &format!("\n  {who}: {life} life, {} in hand", hand.len());
        if player == seat {
            let cards: Vec<&str> = hand.iter().map(|id| named(*id)).collect();
            text += &format!(" ({})", cards.join(", "));
        }
        let bodies = seen.bodies();
        for body in bodies.iter().filter(|body| body.controller == player) {
            let tapped = if body.tapped { ", tapped" } else { "" };
            let name = named(body.id);
            text += &if body.chars.is_creature() {
                format!("; {name} {}/{}{tapped}", body.power(), body.toughness())
            } else {
                format!("; {name}{tapped}")
            };
        }
    }
    text
}

/// Plays the games of `seeds` in `mode` and writes their close decisions to `out`.
pub fn play(mode: Mode, seeds: Range<u64>, threads: u64, out: &Path, worlds: [usize; 2]) {
    let file = Mutex::new(std::io::BufWriter::new(std::fs::File::create(out).unwrap()));
    let next = AtomicU64::new(seeds.start);
    let begun = Instant::now();
    let quick = std::env::var("QUICK");
    let first = if quick.is_ok() { Policy::Quick } else { NORMAL };
    let fresh = if quick.is_ok_and(|all| all == "all") {
        Policy::Quick
    } else {
        NORMAL
    };
    let most = std::env::var("MINUTES").map_or(f64::MAX, |n| n.parse::<f64>().unwrap() * 60.0);
    let (name, seats) = match mode {
        Mode::Duel => ("duel", 2),
        _ => ("pod", 4),
    };
    let quota = match mode {
        Mode::Duel => vec![
            (Sort::Main, 3.0),
            (Sort::Attack, 2.0),
            (Sort::Block, 1.0),
            (Sort::Target, 1.0),
            (Sort::Reply, 1.0),
            (Sort::Other, 1.0),
        ],
        _ => vec![
            (Sort::Main, 2.0),
            (Sort::Attack, 2.0),
            (Sort::Block, 1.0),
            (Sort::Target, 1.0),
            (Sort::Reply, 1.0),
        ],
    };
    let tally = Mutex::new((0, 0, 0));
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while begun.elapsed().as_secs_f64() < most {
                    let seed = next.fetch_add(1, Ordering::SeqCst);
                    if seed >= seeds.end {
                        break;
                    }
                    let mut brains: Vec<Box<dyn SeatBrain>> = (0..seats)
                        .map(|seat| brain(Level::Normal, seed, PlayerId::from_index(seat), false))
                        .collect();
                    let limits = Limits {
                        answers: 20_000,
                        windows: Windows::Live,
                        from_turn: seats as u32 + 1,
                    };
                    let setup = table(mode, seed).unwrap();
                    let Some(game) = sample(setup, &mut brains, &quota, limits, seed) else {
                        continue;
                    };
                    for spot in game.spots {
                        let key = seed.wrapping_mul(0x517C_C1B7_2722_0A95) ^ spot.nth as u64;
                        let mut answers = close(&spot, key);
                        if answers.len() < 2 {
                            continue;
                        }
                        let all: Vec<usize> = (0..answers.len()).collect();
                        race(
                            &spot,
                            &mut answers,
                            &all,
                            1..worlds[0] + 1,
                            key,
                            first,
                            |p| &mut p.first,
                        );
                        let played: Vec<&Played> = answers.iter().map(|(_, p)| p).collect();
                        if let Some(at) = challenger(&played).filter(|_| worlds[1] > 0) {
                            let more = FRESH..FRESH + worlds[1];
                            race(&spot, &mut answers, &[0, at], more, key, fresh, |p| {
                                &mut p.fresh
                            });
                        }
                        if std::env::var("SHOW").is_ok() && spot.sort == Sort::Attack {
                            println!("{}", board(&spot.engine, seed));
                        }
                        let row = Row {
                            mode: name.into(),
                            seed,
                            nth: spot.nth,
                            sort: format!("{:?}", spot.sort),
                            turn: spot.engine.state().turn().number(),
                            sides: spot.engine.state().alive_players().count(),
                            answers: answers.into_iter().map(|(_, played)| played).collect(),
                        };
                        let games = row.answers.iter().map(|a| a.all()[0]).sum::<f64>() as usize;
                        let mut file = file.lock().unwrap();
                        write(&mut *file, &row);
                        file.flush().unwrap();
                        let mut tally = tally.lock().unwrap();
                        tally.0 += 1;
                        tally.1 += row.answers.len();
                        tally.2 += games;
                        if tally.0 % 50 == 0 {
                            println!(
                                "{} decisions, {} answers, {} games played on, {:.0} s",
                                tally.0,
                                tally.1,
                                tally.2,
                                begun.elapsed().as_secs_f64()
                            );
                        }
                    }
                }
            });
        }
    });
    let (decisions, answers, games) = *tally.lock().unwrap();
    println!(
        "{decisions} decisions, {answers} answers, {games} games played on up to seed {}, {:.0} s",
        next.load(Ordering::SeqCst).min(seeds.end),
        begun.elapsed().as_secs_f64()
    );
}
