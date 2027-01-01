//! Fits the model of who wins to written positions: the log loss of the winner's chance, every game of equal weight, by
//! Adam on batches of positions, with the weights of the pass that does best on training games kept aside.

use std::collections::HashMap;

use mtg_engine::rng::GameRng;
use mtg_testkit::brain::winner::net::{Model, SEES, SETS, mix, shares, sights};
use mtg_testkit::brain::winner::{READS, Table};

use crate::rows::Row;

/// One position to learn from.
pub struct Lesson {
    table: Table,
    won: usize,
    weight: f32,
}

/// How a model is fitted.
#[derive(Clone, Copy)]
pub struct Plan {
    /// Hidden units; none for the linear model.
    pub units: usize,
    pub passes: usize,
    pub rate: f32,
    /// What pulls each weight to zero.
    pub decay: f32,
}

/// The positions of `rows` with every game counting the same.
pub fn lessons<'a>(rows: impl Iterator<Item = &'a Row> + Clone) -> Vec<Lesson> {
    let mut each: HashMap<u64, f32> = HashMap::new();
    for row in rows.clone() {
        *each.entry(row.seed).or_default() += 1.0;
    }
    let all: f32 = each.values().sum();
    let mean = all / each.len().max(1) as f32;
    rows.map(|row| Lesson {
        table: row.table(),
        won: row.won(),
        weight: mean / each[&row.seed],
    })
    .collect()
}

/// The parameters of `model` in one row.
fn flat(model: &Model) -> Vec<f32> {
    [&model.linear[..], &model.hidden, &model.out].concat()
}

fn shaped(flat: &[f32], units: usize) -> Model {
    let (linear, rest) = flat.split_at(SETS * READS);
    let (hidden, out) = rest.split_at(units * SEES);
    Model {
        linear: linear.to_vec(),
        hidden: hidden.to_vec(),
        out: out.to_vec(),
    }
}

/// Adds the slope of the loss of `lesson` to `slope` and gives the loss.
fn learn(model: &Model, lesson: &Lesson, slope: &mut [f32]) -> f32 {
    let chances = shares(&model.scores(&lesson.table));
    let mix = mix(&lesson.table);
    let (linear, rest) = slope.split_at_mut(SETS * READS);
    let (hidden, out) = rest.split_at_mut(model.hidden.len());
    let seen = (!model.out.is_empty()).then(|| sights(&lesson.table));
    for (at, side) in lesson.table.sides.iter().enumerate() {
        let hit = f64::from(u8::from(at == lesson.won));
        let miss = lesson.weight * (chances[at] - hit) as f32;
        for (set, share) in linear.as_chunks_mut::<READS>().0.iter_mut().zip(mix) {
            if share != 0.0 {
                for (slope, read) in set.iter_mut().zip(&side.reads) {
                    *slope += miss * share * read;
                }
            }
        }
        if let Some(seen) = &seen {
            let sight = &seen[at];
            let units = model.hidden.as_chunks::<SEES>().0.iter().zip(&model.out);
            let slopes = hidden
                .as_chunks_mut::<SEES>()
                .0
                .iter_mut()
                .zip(out.iter_mut());
            for ((unit, weight), (into, out)) in units.zip(slopes) {
                let lit: f32 = unit.iter().zip(sight).map(|(a, b)| a * b).sum();
                if lit > 0.0 {
                    *out += miss * lit;
                    for (slope, read) in into.iter_mut().zip(sight) {
                        *slope += miss * weight * read;
                    }
                }
            }
        }
    }
    -lesson.weight * chances[lesson.won].max(1e-9).ln() as f32
}

/// The mean loss of `model` over `lessons`.
pub fn loss(model: &Model, lessons: &[Lesson]) -> f64 {
    let each = |lesson: &Lesson| {
        let chance = model.chances(&lesson.table)[lesson.won].max(1e-9);
        f64::from(lesson.weight) * -chance.ln()
    };
    let part = lessons.len().div_ceil(4).max(1);
    let all: f64 = std::thread::scope(|scope| {
        let parts: Vec<_> = lessons
            .chunks(part)
            .map(|part| scope.spawn(move || part.iter().map(each).sum::<f64>()))
            .collect();
        parts.into_iter().map(|part| part.join().unwrap()).sum()
    });
    all / lessons.len().max(1) as f64
}

/// The positions of a batch.
const BATCH: usize = 512;

/// The model that `plan` fits to `train`, the best of its passes on `aside`, with its loss there.
pub fn fit(train: &[Lesson], aside: &[Lesson], plan: Plan, seed: u64) -> (Model, f64) {
    let mut rng = GameRng::substream(seed, 9_812);
    let mut weights = vec![0.0_f32; SETS * READS + plan.units * (SEES + 1)];
    let mut draw = || (rng.index(2_001) as f32 / 1_000.0 - 1.0) * 0.1;
    for weight in weights.iter_mut().skip(SETS * READS) {
        *weight = draw();
    }
    let mut order: Vec<usize> = (0..train.len()).collect();
    let (mut first, mut second) = (vec![0.0_f32; weights.len()], vec![0.0_f32; weights.len()]);
    let mut best = (shaped(&weights, plan.units), f64::MAX);
    let mut step = 0;
    for pass in 0..plan.passes {
        rng.shuffle(&mut order);
        let rate = plan.rate * (1.0 - pass as f32 / plan.passes as f32).max(0.05);
        for batch in order.chunks(BATCH) {
            let model = shaped(&weights, plan.units);
            let size = weights.len();
            let slopes: Vec<Vec<f32>> = std::thread::scope(|scope| {
                let parts: Vec<_> = batch
                    .chunks(BATCH / 4)
                    .map(|part| {
                        let model = &model;
                        scope.spawn(move || {
                            let mut slope = vec![0.0; size];
                            for at in part {
                                learn(model, &train[*at], &mut slope);
                            }
                            slope
                        })
                    })
                    .collect();
                parts.into_iter().map(|part| part.join().unwrap()).collect()
            });
            step += 1;
            let (warm, warmer) = (1.0 - 0.9_f32.powi(step), 1.0 - 0.999_f32.powi(step));
            for at in 0..size {
                let all: f32 = slopes.iter().map(|slope| slope[at]).sum();
                let slope = all / batch.len() as f32;
                first[at] = 0.9 * first[at] + 0.1 * slope;
                second[at] = 0.999 * second[at] + 0.001 * slope * slope;
                let pull = (first[at] / warm) / ((second[at] / warmer).sqrt() + 1e-8);
                weights[at] -= rate * (pull + plan.decay * weights[at]);
            }
        }
        let model = shaped(&weights, plan.units);
        let held = loss(&model, aside);
        if held < best.1 {
            best = (model, held);
        }
    }
    debug_assert_eq!(flat(&best.0).len(), weights.len());
    best
}
