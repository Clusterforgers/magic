//! What a play changes, learned from pairs: `cargo run --release -p mtg-testkit --example pairs --`
//! - `play <duel|pod> <first seed> <games> <threads> <out> [<worlds> [<fresh worlds>]]` plays games of Normal, takes
//!   decisions where the evaluation reads two answers or more as close, and plays each answer to the end of the game by
//!   Normal at every seat in the same redealt worlds (`play.rs`), with `QUICK=1` by the quick policy. The bot's answer
//!   and the other that won most are then played in the fresh worlds, by Normal (`QUICK=all`: by the quick policy).
//!   `DEAR=1` takes the answers the evaluation reads as far apart instead; `MINUTES=<n>` begins no game after so long.
//!   `SHOW=1` prints the table at each attack.
//! - `cross <family,...> <positions>...` fits the linear model to four fifths of the games and judges it on the others.
//! - `test <family,...> <pull> <learnt,...> <positions>...` fits it to some files and judges it on others. `READS=terms`
//!   reads the numbers of the evaluation alone, here and with `cross`.
//! - `table <positions>...` tells how often, by how much and at which kind of question Normal's answer is not the best.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    clippy::pedantic
)]

mod fit;
mod play;
mod rows;
mod table;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |at: usize| args[at].parse::<u64>().unwrap();
    match args.first().map(String::as_str) {
        Some("play") => {
            let or = |at: usize, other: usize| args.get(at).map_or(other, |n| n.parse().unwrap());
            play::play(
                play::mode(&args[1]),
                number(2)..number(2) + number(3),
                number(4),
                args[5].as_ref(),
                [or(6, 24), or(7, 40)],
            );
        }
        Some("table") => table::table(&rows::read(&args[1..])),
        Some("cross") => {
            let families: Vec<&str> = args[1].split(',').collect();
            fit::cross(&rows::read(&args[2..]), &families);
        }
        Some("test") => {
            let pull: f64 = args[2].parse().unwrap();
            let files: Vec<String> = args[3].split(',').map(String::from).collect();
            let learnt = rows::read(&files);
            let held: Vec<_> = rows::read(&args[4..])
                .into_iter()
                .map(rows::Row::settled)
                .collect();
            for family in args[1].split(',') {
                let some = learnt.iter().filter(|row| fit::belongs(row, family));
                let weights = fit::fit(&fit::pairs(some), pull, &fit::read);
                let held: Vec<_> = held
                    .iter()
                    .filter(|row| fit::belongs(row, family))
                    .collect();
                let each = vec![weights.as_slice(); held.len()];
                for more in [0.0, 0.03] {
                    fit::judge(&format!("{family}, margin {more}"), &held, &each, more);
                }
            }
        }
        _ => panic!("play, table, cross or test"),
    }
}
