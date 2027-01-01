//! A linear model of what a play changes: the numbers of the table it leads to less those of the table the bot's own answer
//! leads to, each with a weight, tell the difference in games won. Ridge regression over the worlds played out, every
//! number in units of its own spread; whole games stay on one side of every split.

use mtg_testkit::brain::winner;

use crate::rows::Row;

/// The parts of the games held out in turn.
const FOLDS: u64 = 5;

/// The pairs of a decision: the numbers of one answer less those of the bot's own, the difference in games won and how
/// much it counts.
pub struct Pair {
    pub differ: Vec<f64>,
    pub gain: f64,
    pub weight: f64,
}

/// The sorts of question called `family`.
pub fn belongs(row: &Row, family: &str) -> bool {
    match family {
        "all" => true,
        "play" => matches!(row.sort.as_str(), "Main" | "Reply" | "Other"),
        "combat" => matches!(row.sort.as_str(), "Attack" | "Siege" | "Block"),
        "attack" => matches!(row.sort.as_str(), "Attack" | "Siege"),
        other => row.sort.to_lowercase() == other,
    }
}

/// What is read of `row`'s answer `at`, the evaluation's word with its costs last, and all again by how late it is.
pub fn sight(row: &Row, at: usize) -> Vec<f64> {
    let answer = &row.answers[at];
    let mut reads: Vec<f64> = answer.reads.iter().map(|n| f64::from(*n)).collect();
    if let Some(score) = reads.last_mut() {
        *score = answer.score.clamp(-400.0, 400.0);
    }
    reads
}

/// The pairs of `rows`.
pub fn pairs<'a>(rows: impl Iterator<Item = &'a Row>) -> Vec<Pair> {
    let mut pairs = Vec::new();
    for row in rows {
        let own = sight(row, 0);
        for at in 1..row.answers.len() {
            let other = &row.answers[at];
            let [worlds, won] = other.all();
            if worlds < 1.0 {
                continue;
            }
            let base = row.answers[0].all()[1];
            let differ: Vec<f64> = sight(row, at)
                .iter()
                .zip(&own)
                .map(|(a, b)| a - b)
                .collect();
            if differ.iter().all(|d| d.abs() < 1e-9) {
                continue;
            }
            pairs.push(Pair {
                differ,
                gain: (won - base) / worlds,
                weight: worlds / (row.answers.len() - 1) as f64,
            });
        }
    }
    pairs
}

/// Solves `a x = b` for a symmetric positive matrix, by Cholesky.
fn solved(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Vec<f64> {
    let n = b.len();
    for j in 0..n {
        for k in 0..j {
            let by = a[j][k];
            for row in &mut a[j..n] {
                row[j] -= row[k] * by;
            }
        }
        let root = a[j][j].max(1e-12).sqrt();
        for row in &mut a[j..n] {
            row[j] /= root;
        }
    }
    for i in 0..n {
        for k in 0..i {
            b[i] -= a[i][k] * b[k];
        }
        b[i] /= a[i][i];
    }
    for i in (0..n).rev() {
        for k in i + 1..n {
            b[i] -= a[k][i] * b[k];
        }
        b[i] /= a[i][i];
    }
    b
}

/// The weights fitted to `pairs` with `pull` to zero, in the units of the numbers; `kept` names the numbers used.
pub fn fit(pairs: &[Pair], pull: f64, kept: &dyn Fn(usize) -> bool) -> Vec<f64> {
    let Some(n) = pairs.first().map(|pair| pair.differ.len()) else {
        return Vec::new();
    };
    let all: f64 = pairs.iter().map(|pair| pair.weight).sum();
    let spread: Vec<f64> = (0..n)
        .map(|at| {
            let sum: f64 = pairs.iter().map(|p| p.weight * p.differ[at].powi(2)).sum();
            (sum / all).sqrt()
        })
        .collect();
    let used: Vec<usize> = (0..n)
        .filter(|at| spread[*at] > 1e-4 && kept(*at))
        .collect();
    let m = used.len();
    let mut a = vec![vec![0.0; m]; m];
    let mut b = vec![0.0; m];
    for pair in pairs {
        let x: Vec<f64> = used
            .iter()
            .map(|at| (pair.differ[*at] / spread[*at]).clamp(-6.0, 6.0))
            .collect();
        for i in 0..m {
            if x[i] == 0.0 {
                continue;
            }
            let by = pair.weight * x[i] / all;
            b[i] += by * pair.gain;
            for (j, other) in x[..=i].iter().enumerate() {
                a[i][j] += by * other;
            }
        }
    }
    for i in 0..m {
        // The evaluation's own word is the last of the numbers and is pulled least.
        a[i][i] += if used[i] + 1 == n { pull / 100.0 } else { pull };
        for j in 0..i {
            a[j][i] = a[i][j];
        }
    }
    let found = solved(a, b);
    let mut weights = vec![0.0; n];
    for (at, weight) in used.iter().zip(found) {
        weights[*at] = weight / spread[*at];
    }
    weights
}

/// The answer of `row` that `worth` likes best; the bot's own until another is `more` better.
pub fn pick(row: &Row, more: f64, worth: impl Fn(usize) -> f64) -> usize {
    let own = worth(0) + more;
    let best = (1..row.answers.len()).map(|at| (at, worth(at)));
    best.filter(|(_, w)| *w > own)
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map_or(0, |(at, _)| at)
}

/// A mean over games with its 95% interval: `each` holds a game's seed and a number of one of its decisions.
pub fn told(each: &[(u64, f64)]) -> (f64, f64) {
    let n = each.len().max(1) as f64;
    let mean = each.iter().map(|(_, v)| v).sum::<f64>() / n;
    let mut by: std::collections::BTreeMap<u64, f64> = std::collections::BTreeMap::new();
    for (seed, value) in each {
        *by.entry(*seed).or_default() += value - mean;
    }
    let spread = by.values().map(|sum| sum * sum).sum::<f64>().sqrt() / n;
    (mean, 1.96 * spread)
}

/// Judges `weights` of each row (by its index) on `rows`, which the weights have not seen.
pub fn judge(name: &str, rows: &[&Row], weights: &[&[f64]], more: f64) {
    let worth = |row: &Row, weights: &[f64], at: usize| -> f64 {
        let (own, other) = (sight(row, 0), sight(row, at));
        other
            .iter()
            .zip(&own)
            .zip(weights)
            .map(|((a, b), w)| w * (a - b).clamp(-1e3, 1e3))
            .sum()
    };
    let (mut right, mut gains) = (
        [Vec::new(), Vec::new(), Vec::new()],
        [Vec::new(), Vec::new()],
    );
    let mut changed = 0;
    for (row, weights) in rows.iter().zip(weights) {
        let truth = |at: usize| {
            let answer = &row.answers[at];
            (answer.all()[1] - row.answers[0].all()[1]) / answer.all()[0].max(1.0)
        };
        // Two answers, one of them the bot's: does each judge name the one that wins more?
        for at in 1..row.answers.len() {
            let gain = truth(at);
            let error = ((row.answers[at].first[3] + row.answers[at].fresh[3]).max(1.0)).sqrt()
                / row.answers[at].all()[0].max(1.0);
            if gain.abs() < 2.0 * error {
                continue;
            }
            let model = worth(row, weights, at);
            let score = row.answers[at].score - row.answers[0].score;
            let hit = |told: f64| f64::from(u8::from(told * gain > 0.0));
            right[0].push((row.seed, hit(model)));
            right[1].push((row.seed, hit(score)));
            right[2].push((row.seed, hit(model) - hit(score)));
        }
        let chosen = pick(row, more, |at| worth(row, weights, at));
        changed += usize::from(chosen != 0);
        gains[0].push((row.seed, truth(chosen)));
        gains[1].push((row.seed, truth(pick(row, 0.0, |at| row.answers[at].score))));
    }
    let show = |each: &[(u64, f64)]| {
        let (mean, half) = told(each);
        format!("{:.1} ± {:.1}", 100.0 * mean, 100.0 * half)
    };
    println!(
        "{name}: {} decisions; of {} clear pairs the model names the better {}%, the evaluation {}%, difference {}; changes {:.0}%, points a decision over the bot {}, the evaluation's best {}",
        rows.len(),
        right[0].len(),
        show(&right[0]),
        show(&right[1]),
        show(&right[2]),
        100.0 * changed as f64 / rows.len().max(1) as f64,
        show(&gains[0]),
        show(&gains[1]),
    );
}

/// Which of the numbers the model reads: with `READS=terms` those of the evaluation alone, else all.
pub fn read(at: usize) -> bool {
    std::env::var("READS").map_or(true, |reads| reads != "terms") || at >= 3 * winner::READS
}

/// Fits to four fifths of the games and judges on the others, for several pulls, by family of questions.
pub fn cross(rows: &[Row], families: &[&str]) {
    for family in families {
        let some: Vec<&Row> = rows.iter().filter(|row| belongs(row, family)).collect();
        for pull in [0.01, 0.1, 1.0, 10.0] {
            let fitted: Vec<Vec<f64>> = (0..FOLDS)
                .map(|part| {
                    let learnt = some.iter().copied().filter(|row| row.seed % FOLDS != part);
                    fit(&pairs(learnt), pull, &read)
                })
                .collect();
            let weights: Vec<&[f64]> = some
                .iter()
                .map(|row| fitted[(row.seed % FOLDS) as usize].as_slice())
                .collect();
            for more in [0.0, 0.03] {
                judge(
                    &format!("{family}, pull {pull}, margin {more}"),
                    &some,
                    &weights,
                    more,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    //! Goal: the fit finds the weights that made the games, pulls them to zero as it is told, and a pick and a mean are
    //! those of their rows.
    use super::*;
    use crate::rows::Played;

    /// Pairs whose gain is twice the first number less the second; the third is never read.
    fn made() -> Vec<Pair> {
        (0..60)
            .map(|n| {
                let differ = vec![f64::from(n % 7) - 3.0, f64::from(n % 5) - 2.0, 0.0];
                let gain = 2.0 * differ[0] - differ[1];
                Pair {
                    differ,
                    gain,
                    weight: 1.0 + f64::from(n % 3),
                }
            })
            .collect()
    }

    #[test]
    fn the_fit_finds_the_weights_that_made_the_games() {
        let found = fit(&made(), 1e-9, &|_| true);
        for (weight, real) in found.iter().zip([2.0, -1.0, 0.0]) {
            assert!((weight - real).abs() < 1e-5, "{found:?}");
        }
        let pulled = fit(&made(), 10.0, &|_| true);
        assert!(pulled[0] > 0.0 && pulled[0] < 1.0, "{pulled:?}");
        let alone = fit(&made(), 1e-9, &|at| at == 1);
        assert!(alone[0] == 0.0 && alone[1] != 0.0, "{alone:?}");
    }

    #[test]
    fn a_pick_leaves_the_bots_answer_for_a_clearly_better_one_alone() {
        let row = Row {
            answers: vec![Played::default(); 3],
            ..Row::default()
        };
        let worth = [0.0, 0.02, 0.05];
        assert_eq!(pick(&row, 0.0, |at| worth[at]), 2);
        assert_eq!(pick(&row, 0.03, |at| worth[at]), 2);
        assert_eq!(pick(&row, 0.06, |at| worth[at]), 0);
    }

    #[test]
    fn decisions_of_one_game_count_together() {
        let apart: Vec<(u64, f64)> = (0..100).map(|n| (n, f64::from(n as u32 % 2))).collect();
        let together: Vec<(u64, f64)> = apart.iter().map(|(n, v)| (n % 2, *v)).collect();
        let (one, other) = (told(&apart), told(&together));
        assert!((one.0 - 0.5).abs() < 1e-9 && (other.0 - 0.5).abs() < 1e-9);
        assert!(other.1 > 5.0 * one.1, "{one:?} {other:?}");
    }
}
