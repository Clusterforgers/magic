//! Asks the writer toward a clause again about the open clauses `draft_gaps` listed (`mtg-cli`), without the checker
//! around it, and prints which of them it says now and where it stops in the others.
//!
//! `clause_walk FILE [--out FILE] [--only WORDS] [SLUG...]`: FILE is the output of `draft_gaps`; `--only` keeps the
//! clauses that hold the words. The time of every clause over two seconds goes to the error output.
#![allow(
    clippy::print_stdout,
    clippy::print_stderr,
    clippy::unwrap_used,
    clippy::expect_used
)]

use std::fmt::Write as _;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use mtg_cards::ability::Ability;
use mtg_cards::compile::clx_walk;

/// One open clause: the draft, the clause and its ability.
struct Open {
    slug: String,
    clause: String,
    ability: String,
}

/// The line of one clause.
fn line(open: &Open) -> Option<String> {
    let ability: Ability = serde_json::from_str(&open.ability).ok()?;
    let started = Instant::now();
    let bare = open.clause.split_once(" \u{2014} ").map(|(_, bare)| bare);
    let walks = [Some(open.clause.as_str()), bare]
        .into_iter()
        .flatten()
        .map(|text| clx_walk(&ability, text));
    let (says, reach) = walks.max_by_key(|(says, reach)| (*says, reach.whole, reach.far))?;
    let spent = started.elapsed();
    if spent.as_secs() >= 2 {
        eprintln!("{}\t{} ms", open.slug, spent.as_millis());
    }
    let words = |from: usize, to: usize| {
        let to = to.min(reach.words.len());
        reach.words[from.min(to)..to].join(" ")
    };
    let mut out = String::new();
    let _ = write!(
        out,
        "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
        open.slug,
        if says { "says" } else { "stops" },
        words(0, reach.whole),
        words(reach.whole, reach.far),
        words(reach.far, reach.words.len()),
        reach.next,
        open.clause.replace('\n', "\\n"),
        open.ability,
    );
    Some(out)
}

fn main() {
    let mut args = std::env::args().skip(1);
    let (mut file, mut out, mut only, mut slugs) = (None, None, None, Vec::new());
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--out" => out = args.next(),
            "--only" => only = args.next(),
            _ if file.is_none() => file = Some(arg),
            _ => slugs.push(arg),
        }
    }
    let text = std::fs::read_to_string(file.expect("the output of draft_gaps")).unwrap();
    let mut open: Vec<Open> = Vec::new();
    for row in text.lines() {
        let fields: Vec<&str> = row.split('\t').collect();
        if fields.len() < 6 || !matches!(fields[2], "Differs" | "Unwritten") || fields[0].is_empty()
        {
            continue;
        }
        let kept = (slugs.is_empty() || slugs.iter().any(|slug| slug == fields[0]))
            && only.as_ref().is_none_or(|words| fields[3].contains(words));
        if !kept {
            continue;
        }
        let (slug, clause) = (fields[0].to_owned(), fields[3].replace("\\n", "\n"));
        // The clauses of one spell are its sentences: the walk takes them together.
        if fields[5].starts_with("{\"Spell\"")
            && let Some(last) = open.last_mut()
            && last.slug == slug
            && last.ability == fields[5]
        {
            last.clause.push('\n');
            last.clause.push_str(&clause);
            continue;
        }
        open.push(Open {
            slug,
            clause,
            ability: fields[5].to_owned(),
        });
    }
    let next = AtomicUsize::new(0);
    let found: Mutex<Vec<(usize, String)>> = Mutex::default();
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while let at = next.fetch_add(1, Ordering::Relaxed)
                    && let Some(one) = open.get(at)
                {
                    if let Some(line) = line(one) {
                        found.lock().unwrap().push((at, line));
                    }
                }
            });
        }
    });
    let mut found = found.into_inner().unwrap();
    found.sort();
    let text: String = found
        .into_iter()
        .fold(String::new(), |mut text, (_, line)| {
            text.push_str(&line);
            text.push('\n');
            text
        });
    match out {
        Some(file) => std::fs::write(file, text).unwrap(),
        None => print!("{text}"),
    }
}
