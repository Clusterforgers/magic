//! Do the axes of the playing style measure what they say? `cargo run --release -p mtg-stats --example style_axes --
//! [games] [first seed] [3|4 seats] [contrast]` lets pairs of bots that differ in one habit play the same deals side by side
//! and prints per axis the mean reading of each, how far apart they are in standard errors, and how often two halves of one
//! bot's games of the given number lie on the same side of the middle between the two bots.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    clippy::pedantic
)]

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use contrasts::{contrasts, error, halves, mean, play, readings};
use mtg_protocol::rest::StyleKey;

#[path = "../tests/it/contrasts.rs"]
mod contrasts;

fn main() {
    let args: Vec<u64> = std::env::args()
        .skip(1)
        .map(|arg| arg.parse().unwrap())
        .collect();
    let games = args.first().copied().unwrap_or(60);
    let first = args.get(1).copied().unwrap_or(1);
    let seats = usize::try_from(args.get(2).copied().unwrap_or(4)).unwrap();
    let mut last: Option<(&str, Vec<contrasts::Played>)> = None;
    let only = args.get(3).map(|at| usize::try_from(*at).unwrap());
    for (at, (name, axis, low, high)) in contrasts().into_iter().enumerate() {
        if only.is_some_and(|only| only != at) {
            continue;
        }
        if last.as_ref().is_none_or(|(played, _)| *played != name) {
            let next = AtomicU64::new(0);
            let done = Mutex::new(Vec::new());
            let cores = std::thread::available_parallelism().map_or(1, usize::from);
            std::thread::scope(|scope| {
                for _ in 0..cores {
                    scope.spawn(|| {
                        loop {
                            let at = next.fetch_add(1, Ordering::Relaxed);
                            if at >= games {
                                return;
                            }
                            let game = play(&low, &high, first + at, seats);
                            done.lock().unwrap().push((at, game));
                        }
                    });
                }
            });
            let mut done = done.into_inner().unwrap();
            done.sort_by_key(|(at, _)| *at);
            last = Some((name, done.into_iter().map(|(_, game)| game).collect()));
            println!("{name}: {games} games of {seats}");
            let (_, played) = last.as_ref().unwrap();
            for axis in [
                StyleKey::Attack,
                StyleKey::Pace,
                StyleKey::Focus,
                StyleKey::Answers,
                StyleKey::Size,
            ] {
                let (low, high) = readings(axis, played);
                let apart = (mean(&high) - mean(&low)) / error(&high).hypot(error(&low));
                println!(
                    "    {axis:?}: {:+.2} {:+.2}, {apart:+.1} errors apart",
                    mean(&low),
                    mean(&high)
                );
            }
        }
        let (_, played) = last.as_ref().unwrap();
        let (low, high) = readings(axis, played);
        let cut = (mean(&low) + mean(&high)) / 2.0;
        for block in [10, 20, 40] {
            let (a, b) = (halves(&low, cut, block), halves(&high, cut, block));
            println!(
                "  {axis:?}: halves of {block} games agree {} of {}",
                a.0 + b.0,
                a.1 + b.1
            );
        }
    }
}
