//! How much there is to gain: where Normal's answer is not the best, by kind of question.

use std::collections::BTreeMap;

use crate::rows::{Row, challenger};

/// The answer ahead of the bot's in the first worlds: its place, and its gain in the fresh ones with the standard error.
fn ahead(row: &Row) -> Option<(usize, f64, f64)> {
    let answers: Vec<_> = row.answers.iter().collect();
    let at = challenger(&answers).filter(|at| row.answers[*at].fresh[0] > 0.0)?;
    let (own, other) = (&row.answers[0], &row.answers[at]);
    let n = other.fresh[0];
    let mean = (other.fresh[1] - own.fresh[1]) / n;
    // A few equal worlds prove little: one that differs by half counts beside them.
    let spread = ((other.fresh[3] + 0.25) / n - mean * mean).max(0.0) / n;
    Some((at, mean, spread.sqrt()))
}

/// What the move of `row` at `at` asks beside the bot's own.
fn question(row: &Row, at: usize) -> String {
    let passes = |at: usize| row.answers[at].words == "(Pass)";
    match row.sort.as_str() {
        "Attack" | "Siege" => "attack".into(),
        "Block" => "block".into(),
        "Target" => "target".into(),
        sort => {
            let play = match (passes(0), passes(at)) {
                (true, _) => "holds, could play",
                (_, true) => "plays, could hold",
                _ => "which play",
            };
            let place = match sort {
                "Main" => "main phase",
                "Reply" => "reply",
                _ => "combat or end step",
            };
            format!("{place}: {play}")
        }
    }
}

/// A line of the table: the decisions `some`.
fn line(name: &str, some: &[&Row]) {
    let found: Vec<(usize, f64, f64)> = some.iter().filter_map(|row| ahead(row)).collect();
    let n = some.len().max(1) as f64;
    let clear = |sign: f64| {
        let of = found
            .iter()
            .filter(|(_, mean, error)| sign * mean > 1.96 * error);
        of.count() as f64
    };
    // Half the looks at chance alone: those ahead in the first worlds are taken at what the fresh ones say of them.
    let first = |row: &&&Row| {
        let best = row.answers[1..]
            .iter()
            .map(|a| a.first[1])
            .fold(0.0, f64::max);
        best > row.answers[0].first[1]
    };
    let gains: Vec<f64> = some
        .iter()
        .map(|row| match ahead(row) {
            Some((_, mean, _)) if first(&row) => mean,
            _ => 0.0,
        })
        .collect();
    let mean = gains.iter().sum::<f64>() / n;
    let error = (gains.iter().map(|g| (g - mean).powi(2)).sum::<f64>()).sqrt() / n;
    let better: Vec<f64> = found
        .iter()
        .filter(|(_, mean, error)| *mean > 1.96 * error)
        .map(|(_, mean, _)| *mean)
        .collect();
    let size = better.iter().sum::<f64>() / better.len().max(1) as f64;
    println!(
        "| {name} | {} | {:.1}% | {:.1}% | {:.1} | {:.1} ± {:.1} |",
        some.len(),
        100.0 * clear(1.0) / n,
        100.0 * clear(-1.0) / n,
        100.0 * size,
        100.0 * mean,
        196.0 * error,
    );
}

/// Prints the table of `rows` for each mode.
pub fn table(rows: &[Row]) {
    for mode in ["duel", "pod"] {
        let some: Vec<&Row> = rows.iter().filter(|row| row.mode == mode).collect();
        if some.is_empty() {
            continue;
        }
        println!("\n{mode}: {} decisions", some.len());
        println!(
            "| Question | Decisions | The other clearly better | clearly worse | Points where better | Points a decision from taking the other when it was ahead |"
        );
        println!("| --- | --- | --- | --- | --- | --- |");
        let mut by: BTreeMap<String, Vec<&Row>> = BTreeMap::new();
        let mut kinds: BTreeMap<String, Vec<&Row>> = BTreeMap::new();
        for row in &some {
            if let Some((at, ..)) = ahead(row) {
                by.entry(question(row, at)).or_default().push(row);
                kinds
                    .entry(row.answers[at].kind.clone())
                    .or_default()
                    .push(row);
            }
        }
        for (name, some) in &by {
            line(name, some);
        }
        line("all", &some);
        println!("\nby kind of move, 15 decisions or more:");
        for (name, some) in kinds.iter().filter(|(_, some)| some.len() >= 15) {
            line(name, some);
        }
        println!("\nwhere the other is clearly better:");
        for row in some {
            let Some((at, mean, _)) = ahead(row).filter(|(_, mean, error)| *mean > 1.96 * error)
            else {
                continue;
            };
            println!(
                "deal {}, turn {}, {}: {} instead of {}, +{:.0}",
                row.seed,
                row.turn,
                question(row, at),
                row.answers[at].words,
                row.answers[0].words,
                100.0 * mean
            );
        }
    }
}
