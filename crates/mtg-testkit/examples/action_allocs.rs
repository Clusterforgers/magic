//! Allocations per action: plays the seeded Commander bot games of `action_cost` under the dhat heap profiler and
//! prints the allocations and bytes per answer and the allocation sites with the most blocks, each by its first three frames
//! in our crates (`docs/performance.md`, Profile): `action_allocs [games] [seats] [first seed] [sites]`. The profile is
//! kept in `dhat-heap.json` for `dh_view.html`.
#![allow(clippy::print_stdout, clippy::unwrap_used, clippy::cast_precision_loss)]

use mtg_testkit::harness::{PlayOptions, play_game_with};
use serde_json::Value;

#[global_allocator]
static ALLOC: dhat::Alloc = dhat::Alloc;

const FILE: &str = "dhat-heap.json";

fn main() {
    let numbers: Vec<u64> = std::env::args()
        .skip(1)
        .filter_map(|a| a.parse().ok())
        .collect();
    let games = numbers.first().copied().unwrap_or(2);
    let seats = usize::try_from(numbers.get(1).copied().unwrap_or(4)).unwrap();
    let first = numbers.get(2).copied().unwrap_or(0);
    let shown = usize::try_from(numbers.get(3).copied().unwrap_or(20)).unwrap();
    // The corpus and the decks are read before the profiler starts, so only the games count.
    let setups: Vec<_> = (first..first + games)
        .map(|seed| {
            (
                seed,
                mtg_testkit::commander_fuzz_setup(seats, seed).unwrap(),
            )
        })
        .collect();
    let options = PlayOptions {
        check_invariants: false,
        auto_pass: true,
        ..PlayOptions::default()
    };
    let profiler = dhat::Profiler::builder()
        .file_name(FILE)
        .trim_backtraces(Some(24))
        .build();
    let mut answers = 0;
    for (seed, setup) in setups {
        match play_game_with(setup, seed, options) {
            Ok(outcome) => answers += outcome.answers,
            Err(failure) => println!("seed {seed}: {}", failure.kind),
        }
    }
    let heap = dhat::HeapStats::get();
    drop(profiler);
    let per = |n: u64| n as f64 / answers.max(1) as f64;
    println!(
        "{games} games of {seats} seats: {answers} answers; {} allocations ({:.0} per answer), {} bytes ({:.0} per answer), \
         peak {} bytes",
        heap.total_blocks,
        per(heap.total_blocks),
        heap.total_bytes,
        per(heap.total_bytes),
        heap.max_bytes
    );
    let profile: Value = serde_json::from_str(&std::fs::read_to_string(FILE).unwrap()).unwrap();
    print_sites(&profile, heap.total_blocks, answers, shown);
}

/// Prints the `shown` allocation sites with the most blocks, merged by their first three frames in our crates.
fn print_sites(profile: &Value, total: u64, answers: usize, shown: usize) {
    let frames: Vec<&str> = profile["ftbl"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f.as_str().unwrap_or(""))
        .collect();
    let mut sites: std::collections::HashMap<String, (u64, u64)> = std::collections::HashMap::new();
    for pp in profile["pps"].as_array().unwrap() {
        let ours: Vec<String> = pp["fs"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|f| frames.get(usize::try_from(f.as_u64()?).ok()?))
            .filter_map(|frame| short(frame))
            .take(3)
            .collect();
        let entry = sites.entry(ours.join(" < ")).or_default();
        entry.0 += pp["tbk"].as_u64().unwrap_or(0);
        entry.1 += pp["tb"].as_u64().unwrap_or(0);
    }
    let mut sites: Vec<_> = sites.into_iter().collect();
    sites.sort_by_key(|(_, (blocks, _))| std::cmp::Reverse(*blocks));
    for (site, (blocks, bytes)) in sites.into_iter().take(shown) {
        println!(
            "{:>5.1}% {:>7.1}/answer {:>8.0} B/answer  {site}",
            blocks as f64 * 100.0 / total.max(1) as f64,
            blocks as f64 / answers.max(1) as f64,
            bytes as f64 / answers.max(1) as f64
        );
    }
}

/// A frame in our crates' sources (`0x…: name<…> (mtg-engine/src/x.rs:12:5)` → `name x.rs:12`), or none; the example's
/// own frames are the root of every site and say nothing.
fn short(frame: &str) -> Option<String> {
    let function = frame.split_once(": ").map_or(frame, |(_, f)| f);
    let (name, place) = function.rsplit_once(" (")?;
    if !place.starts_with("mtg-") || place.contains("/examples/") {
        return None;
    }
    let mut parts = place.split(':');
    let file = parts.next()?.rsplit('/').next()?;
    let line = parts.next()?;
    let name = name.split('<').next().unwrap_or(name);
    Some(format!("{name} {file}:{line}"))
}
