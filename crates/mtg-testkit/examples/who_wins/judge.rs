//! Holds the model of who wins against what the bots judge a table by without it, on games none of them was fitted to:
//! `eval::evaluate` and `threat::danger`, each turned into chances the best way it allows, by constants of its own for
//! every kind of table, number of sides left and stretch of the game, fitted to the games the model learnt from.

use std::collections::{BTreeMap, BTreeSet};

use mtg_testkit::brain::winner::Model;

use crate::rows::{Kind, Row};

/// The stretches of a game in rounds, by their last one.
pub const STRETCHES: [(u32, &str); 5] = [
    (3, "1-3"),
    (6, "4-6"),
    (9, "7-9"),
    (13, "10-13"),
    (u32::MAX, "14-"),
];

/// The place of `round` among [`STRETCHES`].
fn stretch(round: u32) -> usize {
    STRETCHES
        .iter()
        .position(|(last, _)| round <= *last)
        .unwrap()
}

/// What tables share the constants of a yardstick: with commanders or not, the sides left, the stretch.
type Bin = (bool, usize, usize);

fn bin(row: &Row) -> Bin {
    (row.commanders, row.sides.len(), stretch(row.round))
}

fn sigmoid(x: f64) -> f64 {
    1.0 / (1.0 + (-x).exp())
}

fn loss(chance: f64, won: bool) -> f64 {
    let chance = chance.clamp(1e-6, 1.0 - 1e-6);
    -if won { chance } else { 1.0 - chance }.ln()
}

/// The shares of `dangers` where `keen` points make a side as likely again, `lean` added to the one at `own`.
fn by_danger(row: &Row, keen: f64, lean: f64) -> Vec<f64> {
    let own = row.own();
    let score = |(at, side): (usize, &(u8, f32, _))| {
        keen * f64::from(side.1) + if at == own { lean } else { 0.0 }
    };
    let scores: Vec<f64> = row.sides.iter().enumerate().map(score).collect();
    let most = scores.iter().copied().fold(f64::MIN, f64::max);
    let odds: Vec<f64> = scores.iter().map(|s| (s - most).exp()).collect();
    let all: f64 = odds.iter().sum();
    odds.into_iter().map(|odd| odd / all).collect()
}

/// The pair of constants with the least of `loss`, by halving steps around the best so far.
fn least(loss: impl Fn(f64, f64) -> f64, steps: [f64; 2]) -> (f64, f64) {
    let (mut best, mut step) = ((0.0, 0.0), steps);
    let mut found = loss(0.0, 0.0);
    while step[0] > steps[0] / 200.0 {
        let around = [
            (step[0], 0.0),
            (-step[0], 0.0),
            (0.0, step[1]),
            (0.0, -step[1]),
        ];
        let tried = around.map(|(a, b)| (best.0 + a, best.1 + b));
        let better = tried
            .into_iter()
            .map(|pair| (loss(pair.0, pair.1), pair))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap();
        if better.0 < found - 1e-9 {
            (found, best) = better;
        } else {
            step = step.map(|step| step / 2.0);
        }
    }
    best
}

/// The constants of the yardsticks for every bin.
pub struct Yardsticks {
    evaluation: BTreeMap<Bin, (f64, f64)>,
    danger: BTreeMap<Bin, (f64, f64)>,
}

impl Yardsticks {
    /// Those that suit `rows` best, every game of a bin counting the same.
    pub fn of(rows: &[&Row]) -> Yardsticks {
        let mut bins: BTreeMap<Bin, Vec<&Row>> = BTreeMap::new();
        for row in rows.iter().copied() {
            bins.entry(bin(row)).or_default().push(row);
        }
        let mut found = Yardsticks {
            evaluation: BTreeMap::new(),
            danger: BTreeMap::new(),
        };
        for (bin, rows) in bins {
            let mut each: BTreeMap<u64, f64> = BTreeMap::new();
            for row in &rows {
                *each.entry(row.seed).or_default() += 1.0;
            }
            let mean = |chance: &dyn Fn(&Row) -> f64| {
                let lost = |row: &&Row| loss(chance(row), row.winner == row.seat) / each[&row.seed];
                rows.iter().map(lost).sum::<f64>()
            };
            let by_evaluation = |keen: f64, lean: f64| {
                mean(&|row| sigmoid(keen * f64::from(row.evaluation) + lean))
            };
            let by_danger =
                |keen: f64, lean: f64| mean(&|row| by_danger(row, keen, lean)[row.own()]);
            let constants = (
                least(by_evaluation, [0.05, 1.0]),
                least(by_danger, [0.1, 0.5]),
            );
            found.evaluation.insert(bin, constants.0);
            found.danger.insert(bin, constants.1);
        }
        found
    }

    /// The chances of every side by danger, and the seat's own by the evaluation.
    fn chances(&self, row: &Row) -> (Vec<f64>, f64) {
        let none = (0.0, 0.0);
        let (keen, lean) = self.danger.get(&bin(row)).copied().unwrap_or(none);
        let danger = by_danger(row, keen, lean);
        let (keen, lean) = self.evaluation.get(&bin(row)).copied().unwrap_or(none);
        (danger, sigmoid(keen * f64::from(row.evaluation) + lean))
    }
}

/// A position with the chances the three give it: of every side by the model and by danger, the seat's own by the
/// evaluation.
pub struct Told<'a> {
    row: &'a Row,
    model: Vec<f64>,
    danger: Vec<f64>,
    evaluation: f64,
}

/// What `model`, and the yardsticks fitted to `learnt`, tell of each of `held`.
pub fn told<'a>(model: &Model, learnt: &[&Row], held: &[&'a Row]) -> Vec<Told<'a>> {
    let yard = Yardsticks::of(learnt);
    let each = |row: &&'a Row| {
        let (danger, evaluation) = yard.chances(row);
        Told {
            row,
            model: model.chances(&row.table()),
            danger,
            evaluation,
        }
    };
    held.iter().map(each).collect()
}

/// What the three make of one position: the log loss of the seat's own chance and whether it falls on the right side of
/// even, by model, evaluation and danger; whether model and danger name the winner.
struct Marks {
    lost: [f64; 3],
    right: [f64; 3],
    named: [f64; 2],
}

fn marks(told: &Told<'_>) -> Marks {
    let row = told.row;
    let own = row.own();
    let won = row.winner == row.seat;
    let each = [told.model[own], told.evaluation, told.danger[own]];
    let first = |chances: &[f64]| {
        let best = (0..chances.len()).max_by(|a, b| chances[*a].total_cmp(&chances[*b]));
        f64::from(u8::from(best == Some(row.won())))
    };
    Marks {
        lost: each.map(|chance| loss(chance, won)),
        right: each.map(|chance| f64::from(u8::from((chance > 0.5) == won))),
        named: [first(&told.model), first(&told.danger)],
    }
}

/// The mean of `values` over the games `rows` are of, each game counting its own mean, with half its 95% interval.
fn by_game(rows: &[(&Row, Marks)], value: impl Fn(&Marks) -> f64) -> (f64, f64) {
    let mut games: BTreeMap<u64, (f64, f64)> = BTreeMap::new();
    for (row, marks) in rows {
        let game = games.entry(row.seed).or_default();
        game.0 += value(marks);
        game.1 += 1.0;
    }
    let means: Vec<f64> = games.values().map(|(sum, n)| sum / n).collect();
    let n = means.len().max(1) as f64;
    let mean = means.iter().sum::<f64>() / n;
    let spread = means.iter().map(|m| (m - mean).powi(2)).sum::<f64>() / (n - 1.0).max(1.0);
    (mean, 1.96 * (spread / n).sqrt())
}

/// Prints a line for the positions of `rows` that `takes` holds for.
fn line(name: &str, all: &[Told<'_>], takes: &dyn Fn(&Row) -> bool) {
    let some: Vec<(&Row, Marks)> = all
        .iter()
        .filter(|told| takes(told.row))
        .map(|told| (told.row, marks(told)))
        .collect();
    let games: BTreeSet<u64> = some.iter().map(|(row, _)| row.seed).collect();
    if games.len() < 10 {
        return;
    }
    let mean = |value: &dyn Fn(&Marks) -> f64| by_game(&some, value).0;
    let gain = |value: &dyn Fn(&Marks) -> f64, scale: f64| {
        let (mean, half) = by_game(&some, value);
        format!("{:+.*} ± {:.*}", 3, scale * mean, 3, scale * half)
    };
    println!(
        "{name:<16} {:>5} games | loss {:.3} {:.3} {:.3} | less than evaluation {} than danger {} | right {:.1} {:.1} \
         {:.1} | more than evaluation {} than danger {} | names {:.1} {:.1}, more {}",
        games.len(),
        mean(&|m| m.lost[0]),
        mean(&|m| m.lost[1]),
        mean(&|m| m.lost[2]),
        gain(&|m| m.lost[0] - m.lost[1], 1.0),
        gain(&|m| m.lost[0] - m.lost[2], 1.0),
        100.0 * mean(&|m| m.right[0]),
        100.0 * mean(&|m| m.right[1]),
        100.0 * mean(&|m| m.right[2]),
        gain(&|m| m.right[0] - m.right[1], 100.0),
        gain(&|m| m.right[0] - m.right[2], 100.0),
        100.0 * mean(&|m| m.named[0]),
        100.0 * mean(&|m| m.named[1]),
        gain(&|m| m.named[0] - m.named[1], 100.0),
    );
}

/// Prints how often sides given a chance won, by tenths of the chance.
fn calibration(all: &[Told<'_>], duel: bool) {
    let mut tenths = [(0.0, 0.0, 0.0); 10];
    for told in all.iter().filter(|told| told.row.kind.duel() == duel) {
        for (at, chance) in told.model.iter().enumerate() {
            let tenth = &mut tenths[((10.0 * chance) as usize).min(9)];
            tenth.0 += chance;
            tenth.1 += f64::from(u8::from(at == told.row.won()));
            tenth.2 += 1.0;
        }
    }
    let all: f64 = tenths.iter().map(|tenth| tenth.2).sum();
    let off: f64 = tenths.iter().map(|tenth| (tenth.0 - tenth.1).abs()).sum();
    print!("{} foretold/won:", if duel { "duels" } else { "pods" });
    for (sum, won, n) in tenths.iter().filter(|tenth| tenth.2 > 0.0) {
        print!(" {:.0}/{:.0}", 100.0 * sum / n, 100.0 * won / n);
    }
    println!(", off by {:.1} points on average", 100.0 * off / all);
}

/// Prints the chance the pilots that won were given so many rounds before the end, and those that did not win.
fn pilots(all: &[Told<'_>], duel: bool) {
    for won in [true, false] {
        for before in 0..=5 {
            let mut games: BTreeMap<u64, [f64; 4]> = BTreeMap::new();
            for told in all.iter().filter(|told| told.row.kind.duel() == duel) {
                let row = told.row;
                let Some(pilot) = row.pilot.filter(|pilot| (*pilot == row.winner) == won) else {
                    continue;
                };
                let seats = if duel { 2 } else { 4 };
                let alive = row.sides.iter().any(|side| side.0 == pilot);
                // As another seat reads it.
                if !alive || pilot == row.seat || (row.turns - row.turn) / seats != before {
                    continue;
                }
                let at = row.place(pilot);
                let game = games.entry(row.seed).or_default();
                game[0] += told.model[at];
                game[1] += told.danger[at];
                game[2] += (1.0 - told.evaluation) / (row.sides.len() - 1) as f64;
                game[3] += 1.0;
            }
            let n = games.len().max(1) as f64;
            let mean = |at: usize| 100.0 * games.values().map(|g| g[at] / g[3]).sum::<f64>() / n;
            println!(
                "{} pilot {} {before} rounds before the end, {} games: model {:.0}, danger {:.0}, evaluation {:.0}",
                if duel { "duels" } else { "pods" },
                if won { "wins" } else { "does not win" },
                games.len(),
                mean(0),
                mean(1),
                mean(2),
            );
        }
    }
}

/// Prints how the model does on the positions of `held` beside the yardsticks.
pub fn judge(held: &[Told<'_>]) {
    println!("each: model, evaluation, danger");
    for duel in [true, false] {
        let name = if duel { "duels" } else { "pods" };
        let of = |row: &Row| row.kind.duel() == duel;
        let say = |what: &str, takes: &dyn Fn(&Row) -> bool| {
            line(&format!("{name} {what}"), held, &|row| {
                of(row) && takes(row)
            });
        };
        say("all", &|_| true);
        for (at, (_, rounds)) in STRETCHES.iter().enumerate() {
            say(rounds, &|row| stretch(row.round) == at);
        }
        say("lists known", &|row| row.open);
        say("lists hidden", &|row| !row.open);
        say("no pilot", &|row| row.pilot.is_none());
        for kind in Kind::ALL.into_iter().filter(|kind| kind.duel() == duel) {
            say(&format!("{kind:?}"), &|row| row.kind == kind);
        }
        for (level, called) in crate::games::LEVELS.iter().enumerate() {
            say(called, &|row| usize::from(row.level) == level);
        }
        calibration(held, duel);
        pilots(held, duel);
    }
}
