//! `same-words`: the drafts with a clause that a `Verified` card words the same and plays by other rules; read-only, no
//! model, no database, and no card changes its state by it.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use mtg_cards::same_words::{SameWords, clauses};
use mtg_cards::support::{Support, support};

use crate::args::SameWordsArgs;
use crate::drafts::DEFAULT_DIR;
use crate::error::CliError;
use crate::semantic_audit::{CORPUS_DIR, CORPUS_FIXTURES, Entry, corpus, drafts, par_map};

/// A clause of a draft whose words stand for other rules on proven cards.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contradiction {
    /// The draft's file name without `.json`.
    pub slug: String,
    /// The clause.
    pub words: String,
    /// The draft's rules in the normal form.
    pub rules: String,
    /// Each form of the rules on proven cards, with one of the cards.
    pub proven: Vec<(String, String)>,
}

/// The clauses of the drafts that proven cards word the same and play by other rules.
pub fn contradictions(proven: &[Entry], drafts: &[Entry]) -> Vec<Contradiction> {
    let caps = mtg_engine::caps();
    let known = par_map(proven, |entry| {
        (support(Some(&entry.card), &entry.printed, &caps).support == Support::Verified)
            .then(|| clauses(&entry.card, &entry.printed))
    });
    let mut same = SameWords::default();
    for (entry, clauses) in proven.iter().zip(known) {
        same.add(&entry.slug, clauses.unwrap_or_default());
    }
    let read = par_map(drafts, |entry| clauses(&entry.card, &entry.printed));
    let mut out = Vec::new();
    for (entry, clauses) in drafts.iter().zip(read) {
        for (words, rules) in clauses {
            let Some(others) = same.others(&words, &rules) else {
                continue;
            };
            let proven = (others.iter())
                .filter_map(|(rules, cards)| Some((cards.first()?.clone(), rules.clone())))
                .collect();
            out.push(Contradiction {
                slug: entry.slug.clone(),
                words,
                rules,
                proven,
            });
        }
    }
    out
}

/// The TSV: the draft, the clause, its rules, and a proven card with its rules for each other form.
pub fn tsv(rows: &[Contradiction]) -> String {
    let mut text = String::from("slug\tclause\trules\tproven\tproven rules\n");
    for row in rows {
        for (card, rules) in &row.proven {
            let words = row.words.replace('\n', " / ");
            let _ = writeln!(
                text,
                "{}\t{words}\t{}\t{card}\t{rules}",
                row.slug, row.rules
            );
        }
    }
    text
}

/// `same-words`: writes the TSV when `--out` names a file; returns the count, with the TSV when it does not.
pub fn same_words(args: &SameWordsArgs) -> Result<String, CliError> {
    let proven = corpus(Path::new(CORPUS_DIR), Path::new(CORPUS_FIXTURES))?;
    let dir = args
        .dir
        .clone()
        .unwrap_or_else(|| PathBuf::from(DEFAULT_DIR));
    let drafts = drafts(&dir)?;
    let rows = contradictions(&proven, &drafts);
    let sum = format!(
        "{} drafts, {} clauses a proven card plays by other rules",
        drafts.len(),
        rows.len()
    );
    let Some(path) = &args.out else {
        return Ok(format!("{}\n{sum}", tsv(&rows)));
    };
    std::fs::write(path, tsv(&rows)).map_err(|source| CliError::io(path, source))?;
    Ok(format!("{sum}\nwritten {}", path.display()))
}
