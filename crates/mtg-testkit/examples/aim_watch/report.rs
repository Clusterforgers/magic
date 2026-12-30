//! What the lines of whole pods say: whom the attacks fell on beside chance, how often the later winner was met, which
//! input explains the choice, and the match between two levels. Intervals are 95%, by drawing whole games again.

use std::collections::BTreeMap;
use std::fs::read_to_string;

use mtg_engine::rng::GameRng;
use mtg_testkit::brain::threat::danger_of;
use mtg_testkit::match_stats::Pairs;
use serde_json::Value;

/// What an opponent is described by, as the model of the choice reads it.
const INPUTS: [&str; 10] = [
    "threat", "walls", "untapped", "life", "hand", "mana", "engines", "power", "taken", "to_us",
];
/// Tables drawn again for an interval.
const DRAWS: usize = 300;

/// One attack that had a choice between several opponents: who made it, when, and whom it went at.
struct Attack {
    seat: usize,
    turn: f64,
    at: usize,
    sent: [f64; 4],
    /// Each opponent's seat, score as a target, threat and [`INPUTS`].
    open: Vec<(usize, f64, f64, Vec<f64>)>,
}

/// A harmful target chosen among several opponents'.
struct Aimed {
    seat: usize,
    turn: f64,
    face: bool,
    hit: usize,
    open: Vec<usize>,
}

/// A finished game.
struct Game {
    pod: String,
    seed: u64,
    side: String,
    winner: usize,
    turns: f64,
    roles: Vec<String>,
    levels: Vec<String>,
    /// How long each seat lasted: its place in the order of falling, four for the winner.
    lasted: [usize; 4],
    attacks: Vec<Attack>,
    targets: Vec<Aimed>,
}

fn number(value: &Value) -> f64 {
    value
        .as_f64()
        .unwrap_or_else(|| f64::from(u8::from(value.as_bool() == Some(true))))
}

fn seat(value: &Value) -> usize {
    value.as_u64().unwrap() as usize
}

fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect()
}

fn attack(line: &Value) -> Option<Attack> {
    let numbers =
        |name: &str| -> Vec<f64> { line[name].as_array().unwrap().iter().map(number).collect() };
    let (sent, power) = (numbers("sent"), numbers("power"));
    let open: Vec<_> = line["opponents"]
        .as_array()?
        .iter()
        .map(|o| {
            let inputs = INPUTS.iter().map(|name| number(&o[*name])).collect();
            (
                seat(&o["p"]),
                number(&o["score"]),
                number(&o["threat"]),
                inputs,
            )
        })
        .collect();
    let at = open
        .iter()
        .map(|o| o.0)
        .filter(|p| sent[*p] > 0.0)
        .max_by(|a, b| {
            (power[*a], sent[*a])
                .partial_cmp(&(power[*b], sent[*b]))
                .unwrap()
        })?;
    (open.len() > 1).then(|| Attack {
        seat: seat(&line["seat"]),
        turn: number(&line["turn"]),
        at,
        sent: [sent[0], sent[1], sent[2], sent[3]],
        open,
    })
}

fn target(line: &Value) -> Aimed {
    let seats = |name: &str| {
        line[name]
            .as_array()
            .unwrap()
            .iter()
            .map(seat)
            .collect::<Vec<_>>()
    };
    Aimed {
        seat: seat(&line["seat"]),
        turn: number(&line["turn"]),
        face: line["face"].as_bool().unwrap(),
        hit: seats("hit")[0],
        open: seats("open"),
    }
}

/// The games of `files` that somebody won; a game's lines stand together and end with its result.
fn read(files: &[String]) -> Vec<Game> {
    let (mut games, mut attacks, mut targets) = (Vec::new(), Vec::new(), Vec::new());
    for file in files {
        for line in read_to_string(file).unwrap().lines() {
            let line: Value = serde_json::from_str(line).unwrap();
            match line["kind"].as_str() {
                Some("attack") => attacks.extend(attack(&line)),
                Some("target") => targets.push(target(&line)),
                _ => {
                    let (attacks, targets) =
                        (std::mem::take(&mut attacks), std::mem::take(&mut targets));
                    let Some(winner) = line["winner"].as_u64() else {
                        continue;
                    };
                    let mut lasted = [4; 4];
                    for (place, fall) in line["fell"].as_array().unwrap().iter().enumerate() {
                        lasted[seat(&fall[0])] = place;
                    }
                    games.push(Game {
                        pod: line["pod"].as_str().unwrap().to_owned(),
                        seed: line["seed"].as_u64().unwrap(),
                        side: line["side"].as_str().unwrap().to_owned(),
                        winner: winner as usize,
                        turns: number(&line["turns"]),
                        roles: strings(&line["roles"]),
                        levels: strings(&line["levels"]),
                        lasted,
                        attacks,
                        targets,
                    });
                }
            }
        }
    }
    games
}

/// A count and what it is measured against, added up over games: their ratio is the measure.
type Share = (f64, f64);

/// Prints the ratio of the sums of `of` over `games` with its interval.
fn ratio(name: &str, games: &[Game], of: impl Fn(&Game) -> Share) {
    let shares: Vec<Share> = games.iter().map(of).collect();
    let sum = |picked: &mut dyn Iterator<Item = usize>| {
        let (a, b) = picked.fold((0.0, 0.0), |(a, b), at| {
            (a + shares[at].0, b + shares[at].1)
        });
        a / b
    };
    let whole = sum(&mut (0..shares.len()));
    let mut rng = GameRng::substream(1, 33);
    let mut drawn: Vec<f64> = (0..DRAWS)
        .map(|_| sum(&mut (0..shares.len()).map(|_| rng.index(shares.len()))))
        .filter(|value| value.is_finite())
        .collect();
    drawn.sort_by(f64::total_cmp);
    if drawn.is_empty() {
        return;
    }
    let at = |part: f64| drawn[((drawn.len() - 1) as f64 * part) as usize];
    println!("{name:<62} {whole:.2} [{:.2}, {:.2}]", at(0.025), at(0.975));
}

/// The bots' attacks at the two people while both live: creatures or declarations at the precon player and at both.
fn people(game: &Game, creatures: bool) -> Share {
    let role = |name: &str| game.roles.iter().position(|role| role == name);
    let (Some(precon), Some(tuned)) = (role("p"), role("t")) else {
        return (0.0, 0.0);
    };
    let both = |attack: &&Attack| {
        let open = |p| attack.open.iter().any(|o| o.0 == p);
        game.roles[attack.seat] == "b" && open(precon) && open(tuned)
    };
    let count = |at: usize| -> f64 {
        let sent = game
            .attacks
            .iter()
            .filter(both)
            .map(|attack| attack.sent[at]);
        if creatures {
            sent.sum()
        } else {
            sent.map(|n| f64::from(u8::from(n > 0.0))).sum()
        }
    };
    (count(precon), count(precon) + count(tuned))
}

/// How often the attacks others make in the part of the game before `until` go at the later winner, beside chance.
fn winner_met(game: &Game, from: f64, until: f64) -> Share {
    let now = |turn: f64| (from..until).contains(&(turn / game.turns));
    game.attacks
        .iter()
        .filter(|attack| attack.seat != game.winner && now(attack.turn))
        .fold((0.0, 0.0), |(met, chance), attack| {
            let hit = f64::from(u8::from(attack.at == game.winner));
            (met + hit, chance + 1.0 / attack.open.len() as f64)
        })
}

/// The attacks on the seat attacked most while all four live, beside what as many attacks by chance give it.
fn uneven(game: &Game) -> Share {
    let open: Vec<&Attack> = game.attacks.iter().filter(|a| a.open.len() == 3).collect();
    if open.len() < 4 {
        return (0.0, 0.0);
    }
    let most = |at: &mut dyn FnMut(&Attack) -> usize| {
        let mut hit = [0.0; 4];
        for attack in &open {
            hit[at(attack)] += 1.0;
        }
        hit.into_iter().fold(0.0, f64::max)
    };
    let mut rng = GameRng::substream(game.seed, 34);
    let chance: f64 = (0..50).map(|_| most(&mut |a| a.open[rng.index(3)].0)).sum();
    (most(&mut |a| a.at), chance / 50.0)
}

/// How near the opponent described by `inputs` is to winning ([`danger_of`]); the threat less what it counts of cards,
/// mana and life is the worth of the board.
fn danger(inputs: &[f64]) -> f64 {
    let of = |name: &str| inputs[INPUTS.iter().position(|input| *input == name).unwrap()];
    let (cards, mana, life) = (of("hand").min(8.0), of("mana"), of("life"));
    let board = of("threat") - 2.2 * cards - 0.8 * mana - 0.25 * life.max(0.0);
    danger_of(board, cards, mana, life as i32)
}

/// How often the attacks go at the opponent `rank` puts first, beside chance.
fn first_by(game: &Game, rank: impl Fn(&[f64]) -> f64) -> Share {
    game.attacks
        .iter()
        .fold((0.0, 0.0), |(met, chance), attack| {
            let first = (attack.open.iter())
                .max_by(|a, b| rank(&a.3).total_cmp(&rank(&b.3)))
                .map(|open| open.0);
            let hit = f64::from(u8::from(first == Some(attack.at)));
            (met + hit, chance + 1.0 / attack.open.len() as f64)
        })
}

/// How often the opponent likeliest to win as an attack is made wins the game, beside chance.
fn foretold(game: &Game) -> Share {
    (game.attacks.iter())
        .filter(|attack| attack.open.iter().any(|open| open.0 == game.winner))
        .fold((0.0, 0.0), |(met, chance), attack| {
            let first = (attack.open.iter())
                .max_by(|a, b| danger(&a.3).total_cmp(&danger(&b.3)))
                .map(|open| open.0);
            let hit = f64::from(u8::from(first == Some(game.winner)));
            (met + hit, chance + 1.0 / attack.open.len() as f64)
        })
}

/// How often an attack goes where the last one went, beside chance: the seat's own last one, or another seat's.
fn again(game: &Game, own: bool) -> Share {
    let mut last: BTreeMap<usize, usize> = BTreeMap::new();
    let mut before: Option<(usize, usize)> = None;
    let mut share = (0.0, 0.0);
    for attack in &game.attacks {
        let asked = if own {
            last.get(&attack.seat).copied()
        } else {
            before
                .filter(|(seat, _)| *seat != attack.seat)
                .map(|(_, at)| at)
        };
        if let Some(at) = asked.filter(|at| attack.open.iter().any(|o| o.0 == *at)) {
            share.0 += f64::from(u8::from(attack.at == at));
            share.1 += 1.0 / attack.open.len() as f64;
        }
        last.insert(attack.seat, attack.at);
        before = Some((attack.seat, attack.at));
    }
    share
}

/// How often the opponent a number names is the one the attack goes at, beside all attacks.
fn named(game: &Game, number: impl Fn(&(usize, f64, f64, Vec<f64>)) -> f64) -> Share {
    let best = |attack: &Attack| {
        attack
            .open
            .iter()
            .max_by(|a, b| number(a).total_cmp(&number(b)))
            .unwrap()
            .0
    };
    let hits = game
        .attacks
        .iter()
        .filter(|attack| best(attack) == attack.at)
        .count();
    (hits as f64, game.attacks.len() as f64)
}

/// How often harmful targets are the later winner's in the first three quarters, beside chance.
fn winner_hit(game: &Game, face: bool) -> Share {
    let held = game.targets.iter().filter(|target| {
        target.face == face
            && target.seat != game.winner
            && target.open.contains(&game.winner)
            && target.turn < 0.75 * game.turns
    });
    held.fold((0.0, 0.0), |(hit, chance), target| {
        let is = f64::from(u8::from(target.hit == game.winner));
        (hit + is, chance + 1.0 / target.open.len() as f64)
    })
}

/// The share of the doubt about whom an attack goes at that input `at` alone takes away, and its sign: a choice among
/// the opponents by one weighed number, fitted by Newton's steps.
fn explained(games: &[Game], at: usize) -> (f64, f64) {
    let choices: Vec<(Vec<f64>, usize)> = games
        .iter()
        .flat_map(|game| &game.attacks)
        .map(|attack| {
            let own = attack.open.iter().map(|o| o.3[at]).collect();
            (
                own,
                attack.open.iter().position(|o| o.0 == attack.at).unwrap(),
            )
        })
        .collect();
    let (mut weight, mut gained) = (0.0_f64, 0.0);
    let blind: f64 = choices
        .iter()
        .map(|(own, _)| -(own.len() as f64).ln())
        .sum();
    for _ in 0..25 {
        let (mut slope, mut bend) = (0.0, 1e-9);
        gained = 0.0;
        for (own, chosen) in &choices {
            let most = own.iter().map(|x| weight * x).fold(f64::MIN, f64::max);
            let odds: Vec<f64> = own.iter().map(|x| (weight * x - most).exp()).collect();
            let all: f64 = odds.iter().sum();
            let mean: f64 = own.iter().zip(&odds).map(|(x, o)| x * o / all).sum();
            let square: f64 = own.iter().zip(&odds).map(|(x, o)| x * x * o / all).sum();
            slope += own[*chosen] - mean;
            bend += square - mean * mean;
            gained += (odds[*chosen] / all).ln();
        }
        weight += slope / bend;
    }
    (1.0 - gained / blind, weight.signum())
}

/// The match between two levels: the games won and the opponents outlasted by the first named, over the deals played
/// both ways.
fn matched(games: &[Game]) {
    let Some(first) = games.iter().find(|game| game.side == "a") else {
        return;
    };
    let both = |game: &&Game| game.levels.iter().any(|level| *level != game.levels[0]);
    let mut deals: BTreeMap<(&str, u64), Vec<(f64, f64)>> = BTreeMap::new();
    let ours = first.levels.iter().min_by_key(|level| level.len()).unwrap();
    for game in games.iter().filter(both) {
        let (own, others): (Vec<usize>, Vec<usize>) =
            (0..4).partition(|seat| game.levels[*seat] == *ours);
        let met = own.iter().flat_map(|a| others.iter().map(move |b| (a, b)));
        let outlasted = met
            .filter(|(a, b)| game.lasted[**a] > game.lasted[**b])
            .count();
        let won = f64::from(u8::from(own.contains(&game.winner)));
        deals
            .entry((&game.pod, game.seed))
            .or_default()
            .push((won, outlasted as f64 / 4.0));
    }
    let (mut won, mut outlasted) = (Pairs::default(), Pairs::default());
    for deal in deals.values().filter(|deal| deal.len() == 2) {
        won.add(0.5 * (deal[0].0 + deal[1].0));
        outlasted.add(0.5 * (deal[0].1 + deal[1].1));
    }
    if won.deals() > 1 {
        let ((w, wide), (o, half)) = (won.score(), outlasted.score());
        println!(
            "{ours}: {} deals both ways, won {:.1} ± {:.1}%, outlasts {:.1} ± {:.1}%",
            won.deals(),
            100.0 * w,
            100.0 * wide,
            100.0 * o,
            100.0 * half
        );
    }
}

/// Prints the report of the games in `files`.
pub fn print(files: &[String]) {
    let games = read(files);
    println!("{} games", games.len());
    matched(&games);
    for role in ["p", "t", "b"] {
        let won = games
            .iter()
            .filter(|game| game.roles[game.winner] == role)
            .count();
        println!("won by {role}: {won}");
    }
    ratio(
        "bots' attacks: the precon player's share of both people's",
        &games,
        |g| people(g, false),
    );
    ratio("bots' creatures: the precon player's share", &games, |g| {
        people(g, true)
    });
    for (name, from, until) in [
        ("first third", 0.0, 1.0 / 3.0),
        ("second third", 1.0 / 3.0, 2.0 / 3.0),
        ("last third", 2.0 / 3.0, 1.1),
        ("first three quarters", 0.0, 0.75),
    ] {
        let label = format!("attacks at the later winner / chance, {name}");
        ratio(&label, &games, |g| winner_met(g, from, until));
    }
    ratio("attacks on the seat attacked most / chance", &games, uneven);
    ratio(
        "attacks where the seat's own last one went / chance",
        &games,
        |g| again(g, true),
    );
    ratio(
        "attacks where another seat's last one went / chance",
        &games,
        |g| again(g, false),
    );
    ratio("attacks at the likeliest to win / chance", &games, |g| {
        first_by(g, danger)
    });
    ratio("attacks at the least likely to win / chance", &games, |g| {
        first_by(g, |inputs| -danger(inputs))
    });
    ratio("attacks at the lowest life / chance", &games, |g| {
        first_by(g, |inputs| -inputs[3])
    });
    ratio(
        "the likeliest to win is the later winner / chance",
        &games,
        foretold,
    );
    ratio("attacks at the opponent the aim names", &games, |g| {
        named(g, |o| o.1)
    });
    ratio("attacks at the opponent of the most threat", &games, |g| {
        named(g, |o| o.2)
    });
    ratio(
        "harmed permanents of the later winner / chance",
        &games,
        |g| winner_hit(g, false),
    );
    ratio("harmed faces of the later winner / chance", &games, |g| {
        winner_hit(g, true)
    });
    let mut read: Vec<(f64, f64, &str)> = (0..INPUTS.len())
        .map(|at| {
            let (share, sign) = explained(&games, at);
            (share, sign, INPUTS[at])
        })
        .collect();
    read.sort_by(|a, b| b.0.total_cmp(&a.0));
    println!(
        "doubt about whom an attack goes at that one input takes away, more (+) or less (-) of it drawing attacks:"
    );
    for (share, sign, name) in read {
        println!(
            "  {name:<10} {}{:.1}%",
            if sign < 0.0 { '-' } else { '+' },
            100.0 * share
        );
    }
}
