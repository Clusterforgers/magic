//! The model of who wins: each side gets a score from its own numbers and those of the others, and the chances are the
//! scores' shares as in a softmax, so no seat counts for more than another. The score is linear in what [`super::read`]
//! reads, with weights that shift with the round and the kind of table, and a small layer of rectified units on top.
//! `examples/who_wins` fits the weights and writes them.

use super::read::{NAMES, READS, Table};

/// The sets of linear weights: at any table, by the round, in a duel without commanders, with more than two sides left.
pub const SETS: usize = 4;
/// What the hidden units see of the table beside the sides: the round, no commanders, more than two sides left, one.
const ABOUT: usize = 4;
/// What each hidden unit reads: the side, the mean of the others, the table.
pub const SEES: usize = 2 * READS + ABOUT;

/// The model's weights.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Model {
    /// The linear weights, one set after the other, each in the order of [`NAMES`].
    pub linear: Vec<f32>,
    /// The hidden units' weights, one unit after the other, [`SEES`] each.
    pub hidden: Vec<f32>,
    /// What each hidden unit adds to the score.
    pub out: Vec<f32>,
}

/// How much each set of linear weights counts at `table`.
pub fn mix(table: &Table) -> [f32; SETS] {
    let round = f32::from(u16::try_from(table.round.min(20)).unwrap_or(20)) / 10.0;
    [
        1.0,
        round,
        f32::from(u8::from(!table.commanders)),
        f32::from(u8::from(table.sides.len() > 2)),
    ]
}

/// The sum of the products of `a` and `b`.
fn dot(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}

/// What the hidden units read of each side of `table`.
pub fn sights(table: &Table) -> Vec<[f32; SEES]> {
    let sides = &table.sides;
    let others = f32::from(u8::try_from(sides.len().saturating_sub(1).max(1)).unwrap_or(1));
    let mut all = [0.0_f32; READS];
    for side in sides {
        for (sum, read) in all.iter_mut().zip(&side.reads) {
            *sum += read;
        }
    }
    let [one, round, bare, many] = mix(table);
    let about = [round, bare, many, one];
    let sight = |side: &super::read::Side| {
        let mut sight = [0.0; SEES];
        let rest = all.iter().zip(&side.reads).map(|(a, r)| (a - r) / others);
        let seen = side.reads.iter().copied().chain(rest).chain(about);
        for (slot, value) in sight.iter_mut().zip(seen) {
            *slot = value;
        }
        sight
    };
    sides.iter().map(sight).collect()
}

impl Model {
    /// The score of each side of `table`; the difference of two is the logarithm of how much likelier one wins.
    pub fn scores(&self, table: &Table) -> Vec<f32> {
        let mix = mix(table);
        let mut weights = [0.0_f32; READS];
        for (set, share) in self.linear.as_chunks::<READS>().0.iter().zip(mix) {
            for (weight, part) in weights.iter_mut().zip(set) {
                *weight += share * part;
            }
        }
        let mut scores: Vec<f32> = table
            .sides
            .iter()
            .map(|side| dot(&weights, &side.reads))
            .collect();
        if !self.out.is_empty() {
            for (score, sight) in scores.iter_mut().zip(sights(table)) {
                for (unit, out) in self.hidden.as_chunks::<SEES>().0.iter().zip(&self.out) {
                    *score += out * dot(unit, &sight).max(0.0);
                }
            }
        }
        scores
    }

    /// The chance of each side of `table` to win.
    pub fn chances(&self, table: &Table) -> Vec<f64> {
        shares(&self.scores(table))
    }

    /// The model `text` holds ([`Model::written`]); none when it does not fit the numbers read today.
    pub fn from_text(text: &str) -> Option<Model> {
        let mut model = Model {
            linear: vec![0.0; SETS * READS],
            ..Model::default()
        };
        let mut named = 0;
        for line in text.lines().filter(|line| !line.starts_with('#')) {
            let mut words = line.split_whitespace();
            let first = words.next()?;
            let numbers: Option<Vec<f32>> = words.map(|word| word.parse().ok()).collect();
            let numbers = numbers?;
            if first == "unit" {
                let (out, unit) = numbers.split_first()?;
                if unit.len() != SEES {
                    return None;
                }
                model.out.push(*out);
                model.hidden.extend(unit);
            } else {
                if NAMES.get(named) != Some(&first) || numbers.len() != SETS {
                    return None;
                }
                for (set, number) in numbers.iter().enumerate() {
                    *model.linear.get_mut(set * READS + named)? = *number;
                }
                named += 1;
            }
        }
        (named == READS).then_some(model)
    }

    /// The model as text: a line for each number read with its weight in each set, and a line for each hidden unit with
    /// what it adds and its own weights.
    pub fn written(&self) -> String {
        let show = |number: &f32| format!("{number:.4}");
        let mut lines = Vec::new();
        for (at, name) in NAMES.iter().enumerate() {
            let sets = self.linear.iter().skip(at).step_by(READS).map(show);
            lines.push(format!("{name} {}\n", sets.collect::<Vec<_>>().join(" ")));
        }
        for (unit, out) in self.hidden.as_chunks::<SEES>().0.iter().zip(&self.out) {
            let weights: Vec<String> = unit.iter().map(show).collect();
            lines.push(format!("unit {} {}\n", show(out), weights.join(" ")));
        }
        lines.concat()
    }
}

/// The share of each of `scores` as in a softmax.
pub fn shares(scores: &[f32]) -> Vec<f64> {
    let most = scores.iter().copied().fold(f32::MIN, f32::max);
    let odds: Vec<f64> = scores.iter().map(|s| f64::from(s - most).exp()).collect();
    let all: f64 = odds.iter().sum();
    odds.into_iter().map(|odd| odd / all).collect()
}

#[cfg(test)]
mod tests {
    //! Goal: the chances are shares of one that follow the sides wherever they sit, and a model survives being written.
    #![allow(clippy::unwrap_used)]
    use mtg_core::ids::PlayerId;
    use proptest::prelude::*;

    use super::super::read::Side;
    use super::*;

    /// A model with two hidden units and weights that are all different.
    fn made() -> Model {
        let some = |n: usize, by: f32| {
            (0..n).map(move |at| (f32::from(u8::try_from(at * 7 % 13).unwrap()) - 6.0) * by)
        };
        Model {
            linear: some(SETS * READS, 0.01).collect(),
            hidden: some(2 * SEES, 0.02).collect(),
            out: vec![0.5, -0.25],
        }
    }

    fn table(sides: &[Vec<f32>], round: u32, commanders: bool) -> Table {
        let side = |(at, reads): (usize, &Vec<f32>)| Side {
            player: PlayerId::from_index(at),
            reads: reads.clone().try_into().unwrap(),
        };
        Table {
            sides: sides.iter().enumerate().map(side).collect(),
            round,
            commanders,
        }
    }

    #[test]
    fn the_bots_have_a_model() {
        assert!(Model::from_text(include_str!("weights.txt")).is_some());
        assert!(Model::from_text("life 1 2 3 4").is_none());
    }

    #[test]
    fn a_written_model_is_the_same() {
        let read = Model::from_text(&made().written()).unwrap();
        let off = |a: &[f32], b: &[f32]| {
            assert_eq!(a.len(), b.len());
            a.iter()
                .zip(b)
                .map(|(a, b)| (a - b).abs())
                .fold(0.0, f32::max)
        };
        assert!(off(&read.linear, &made().linear) < 1e-4);
        assert!(off(&read.hidden, &made().hidden) < 1e-4);
        assert!(off(&read.out, &made().out) < 1e-4);
    }

    proptest! {
        #[test]
        fn chances_follow_the_sides(
            sides in prop::collection::vec(prop::collection::vec(0.0_f32..2.0, READS), 1..6),
            round in 1_u32..30,
            commanders: bool,
        ) {
            let here = made().chances(&table(&sides, round, commanders));
            prop_assert!((here.iter().sum::<f64>() - 1.0).abs() < 1e-9);
            let mut turned = sides.clone();
            turned.rotate_left(1);
            let mut there = made().chances(&table(&turned, round, commanders));
            there.rotate_right(1);
            for (one, other) in here.iter().zip(there) {
                prop_assert!((one - other).abs() < 1e-3);
            }
        }
    }
}
