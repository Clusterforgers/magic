//! The model of who wins (`brain/winner`), made and judged: `cargo run --release -p mtg-testkit --example who_wins --`
//! - `play <first seed> <games> <threads> <out>` plays bot games of every kind of table (`games.rs`) and writes positions.
//! - `same <first seed> <games> <threads>` plays each game alone and after others and names those that differ.
//! - `fit <positions> <weights> [<units> [<passes> [<decay>]]]` fits the model to them and writes its weights.
//! - `make <threads> <folder>` does both for the weights of the repository, with the positions in a folder outside it.
//! - `cross <positions> [<units> [<passes> [<decay>]]]` judges models fitted to four fifths of the games on the others.
//! - `judge <weights> <positions it learnt from> <held-out positions>` holds it against the evaluation and the danger.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    clippy::print_stderr,
    clippy::pedantic
)]

#[allow(dead_code)]
#[path = "../config/mod.rs"]
mod config;
#[allow(dead_code)]
#[path = "../aim_watch/decks.rs"]
mod decks;
mod fit;
mod games;
mod judge;
mod rows;

use std::path::Path;

use mtg_testkit::brain::winner::Model;

use rows::Row;

/// The seeds of the games the weights of the repository are fitted to.
const LEARNT: std::ops::Range<u64> = 2_030_000..2_031_550;
/// The parts of the games that `cross` holds out in turn.
const FOLDS: u64 = 5;

/// The plan `args` ask for: the hidden units, the passes and the pull to zero.
fn plan(args: &[String]) -> fit::Plan {
    let or = |at: usize, other: f32| args.get(at).map_or(other, |n| n.parse().unwrap());
    fit::Plan {
        units: or(0, 0.0) as usize,
        passes: or(1, 20.0) as usize,
        rate: 0.003,
        decay: or(2, 0.5),
    }
}

/// The model fitted to `rows`; every tenth game tells which of its passes is the best.
fn fitted(rows: &[&Row], plan: fit::Plan) -> Model {
    let aside = |row: &&Row| row.seed % 10 == 7;
    let of = |held: bool| rows.iter().copied().filter(move |row| aside(row) == held);
    let (train, held) = (fit::lessons(of(false)), fit::lessons(of(true)));
    let (model, lost) = fit::fit(&train, &held, plan, 1);
    println!(
        "{} positions, loss {:.4}; {} aside, {lost:.4}",
        train.len(),
        fit::loss(&model, &train),
        held.len()
    );
    model
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |at: usize| args[at].parse::<u64>().unwrap();
    match args.first().map(String::as_str) {
        Some("play") => games::play(
            number(1)..number(1) + number(2),
            number(3),
            args[4].as_ref(),
        ),
        Some("same") => games::same(number(1)..number(1) + number(2), number(3)),
        Some("fit") => {
            let rows = rows::rows(args[1].as_ref());
            let model = fitted(&rows.iter().collect::<Vec<_>>(), plan(&args[3..]));
            std::fs::write(&args[2], model.written()).unwrap();
        }
        Some("make") => {
            let positions = Path::new(&args[2]).join("learnt.bin");
            games::play(LEARNT, number(1), &positions);
            let rows = rows::rows(&positions);
            let model = fitted(&rows.iter().collect::<Vec<_>>(), plan(&[]));
            let weights = concat!(env!("CARGO_MANIFEST_DIR"), "/src/brain/winner/weights.txt");
            std::fs::write(weights, model.written()).unwrap();
        }
        Some("cross") => {
            let rows = rows::rows(args[1].as_ref());
            let plan = plan(&args[2..]);
            let mut told = Vec::new();
            for part in 0..FOLDS {
                let (held, learnt): (Vec<&Row>, Vec<&Row>) =
                    rows.iter().partition(|row| row.seed / 11 % FOLDS == part);
                told.extend(judge::told(&fitted(&learnt, plan), &learnt, &held));
            }
            judge::judge(&told);
        }
        Some("judge") => {
            let text = std::fs::read_to_string(&args[1]).unwrap();
            let model = Model::from_text(&text).expect("weights for the numbers read today");
            let [learnt, held] = [2, 3].map(|at| rows::rows(args[at].as_ref()));
            let [learnt, held] = [&learnt, &held].map(|rows| rows.iter().collect::<Vec<_>>());
            judge::judge(&judge::told(&model, &learnt, &held));
        }
        _ => panic!("play, fit, make, cross or judge"),
    }
}
