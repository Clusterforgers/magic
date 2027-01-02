//! The decisions played out and their answers, written one line each: `D` for a decision, `A` for each of its answers,
//! the bot's own first.

use std::io::Write;

/// One answer as it was played out.
#[derive(Debug, Clone, Default)]
pub struct Played {
    /// The answer in words.
    pub words: String,
    /// What kind of move it is beside the bot's own.
    pub kind: String,
    /// What the evaluation makes of the table it leads to, less what the policy charges for it.
    pub score: f64,
    /// Worlds of the first look, and there the games won, the opponents outlasted and the square of the difference in
    /// games won to the bot's own answer.
    pub first: [f64; 4],
    /// The same in worlds of their own, which say what the answer ahead in the first ones is worth.
    pub fresh: [f64; 4],
    /// The numbers read of the table it leads to.
    pub reads: Vec<f32>,
}

impl Played {
    /// The worlds of both looks with the games won there.
    pub fn all(&self) -> [f64; 2] {
        [0, 1].map(|at| self.first[at] + self.fresh[at])
    }
}

/// The answer beside the bot's own that wins most of the first worlds, the first of equals.
pub fn challenger(answers: &[&Played]) -> Option<usize> {
    let wins = |at: &usize| answers[*at].first[1];
    (1..answers.len()).max_by(|a, b| wins(a).total_cmp(&wins(b)).then(b.cmp(a)))
}

/// One decision.
#[derive(Debug, Clone, Default)]
pub struct Row {
    pub mode: String,
    pub seed: u64,
    pub nth: usize,
    /// The sort of question ([`mtg_testkit::overlooked::Sort`]).
    pub sort: String,
    pub turn: u32,
    /// The players left.
    pub sides: usize,
    pub answers: Vec<Played>,
}

impl Row {
    /// The decision as a question between the bot's answer and the one played in the fresh worlds too, told by those
    /// worlds alone; as it is when there are none.
    pub fn settled(mut self) -> Self {
        if self.answers[0].fresh[0] > 0.0 {
            self.answers.retain(|answer| answer.fresh[0] > 0.0);
            for answer in &mut self.answers {
                answer.first = [0.0; 4];
            }
        }
        self
    }
}

/// Writes `row` to `out`.
pub fn write(out: &mut impl Write, row: &Row) {
    let mut text = format!(
        "D\t{}\t{}\t{}\t{}\t{}\t{}\n",
        row.mode, row.seed, row.nth, row.sort, row.turn, row.sides
    );
    let numbers = |some: &[f64]| {
        let some: Vec<String> = some.iter().map(|n| format!("{n}")).collect();
        some.join(" ")
    };
    for answer in &row.answers {
        let reads: Vec<String> = answer.reads.iter().map(|n| format!("{n:.4}")).collect();
        text += &format!(
            "A\t{}\t{}\t{:.3}\t{}\t{}\t{}\n",
            answer.words,
            answer.kind,
            answer.score,
            numbers(&answer.first),
            numbers(&answer.fresh),
            reads.join(" ")
        );
    }
    out.write_all(text.as_bytes()).unwrap();
}

/// The decisions written to `paths`.
pub fn read(paths: &[String]) -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    for path in paths {
        for line in std::fs::read_to_string(path).unwrap().lines() {
            let parts: Vec<&str> = line.split('\t').collect();
            if parts[0] == "D" {
                rows.push(Row {
                    mode: parts[1].into(),
                    seed: parts[2].parse().unwrap(),
                    nth: parts[3].parse().unwrap(),
                    sort: parts[4].into(),
                    turn: parts[5].parse().unwrap(),
                    sides: parts[6].parse().unwrap(),
                    answers: Vec::new(),
                });
                continue;
            }
            let four = |text: &str| -> [f64; 4] {
                let some: Vec<f64> = text.split(' ').map(|n| n.parse().unwrap()).collect();
                some.try_into().unwrap()
            };
            rows.last_mut().unwrap().answers.push(Played {
                words: parts[1].into(),
                kind: parts[2].into(),
                score: parts[3].parse().unwrap(),
                first: four(parts[4]),
                fresh: four(parts[5]),
                reads: parts[6].split(' ').map(|n| n.parse().unwrap()).collect(),
            });
        }
    }
    rows
}
