//! `refute`: the whole drafts ranked by how likely they are wrong, from three witnesses that do not share a cause: the
//! structural checks of `semantic-audit`, the word model of the proven cards and an explicit map to phase-rs card data.
//! Read-only, no model, no database; a card's state never changes.

pub mod facts;
pub mod words;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;
use std::path::Path;

use mtg_cards::card::ImplStatus;
use mtg_cards::support::PrintedCard;
use serde_json::Value;

use crate::args::RefuteArgs;
use crate::drafts::DEFAULT_DIR;
use crate::error::CliError;
use crate::files::sha256_hex;
use crate::semantic_audit::{CORPUS_DIR, CORPUS_FIXTURES, Entry, audit, corpus, drafts, par_map};
use facts::{Difference, Facts, differences};
use words::Words;

/// How many proven cards are held out to compare the drafts with.
const HELD_OUT: usize = 2000;
/// The likelihood of a witness that has nothing to say.
const SILENT: f64 = 0.5;
/// How many differences of the map count.
const MAPPED: usize = 3;

/// The checks a card fails, with what each says.
type Failed = Vec<(String, String)>;

/// One card as the witnesses read it.
struct Read {
    slug: String,
    failed: Failed,
    phrases: BTreeSet<String>,
    nodes: BTreeSet<String>,
    ours: Facts,
    theirs: Option<(Facts, bool)>,
}

/// A draft with its score: the sum of `-ln p` over the witnesses.
#[derive(Debug, Clone, PartialEq)]
pub struct Suspect {
    /// The draft.
    pub slug: String,
    /// The score; higher is more doubtful.
    pub score: f64,
    /// The share of held-out proven cards at least as doubtful to the checks, the words and the map.
    pub p: [f64; 3],
    /// What each witness says.
    pub reasons: Vec<String>,
}

/// The ranked drafts and what they were compared with.
#[derive(Debug, Clone, PartialEq)]
pub struct Ranking {
    /// The drafts, the most doubtful first.
    pub suspects: Vec<Suspect>,
    /// The score 95% of the held-out proven cards stay below.
    pub threshold: f64,
    /// How many proven cards were learnt from and held out.
    pub proven: (usize, usize),
}

/// The Oracle text of every face.
fn oracle_text(printed: &PrintedCard) -> String {
    let faces: Vec<&str> = printed
        .faces
        .iter()
        .map(|face| face.oracle_text.as_str())
        .collect();
    faces.join("\n")
}

fn read(entry: &Entry, failed: Failed, phase: &HashMap<&str, Vec<&Value>>) -> Read {
    let rules = serde_json::to_value(&entry.card).unwrap_or_default();
    let abilities: Vec<&Value> = rules["faces"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|face| &face["abilities"])
        .collect();
    let name = entry.printed.name.split(" //").next().unwrap_or_default();
    Read {
        slug: entry.slug.clone(),
        failed,
        phrases: words::phrases(&oracle_text(&entry.printed), name),
        nodes: words::nodes(&serde_json::json!(abilities)),
        ours: facts::ours(&rules),
        theirs: phase
            .get(entry.printed.oracle_id.as_str())
            .map(|faces| facts::theirs(faces)),
    }
}

/// The cards of a phase-rs `card-data.json` by Oracle id, one entry per face.
fn by_oracle_id(phase: &Value) -> HashMap<&str, Vec<&Value>> {
    let mut out: HashMap<&str, Vec<&Value>> = HashMap::new();
    for face in phase
        .as_object()
        .into_iter()
        .flat_map(serde_json::Map::values)
    {
        if let Some(id) = face["scryfall_oracle_id"].as_str() {
            out.entry(id).or_default().push(face);
        }
    }
    out
}

/// The entries in a fixed shuffled order, so the held-out cards are the same on every run.
fn shuffled(mut entries: Vec<Read>) -> Vec<Read> {
    let mut seed: u32 = 7;
    let mut keyed: Vec<(u32, Read)> = entries
        .drain(..)
        .map(|entry| {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345) & 0x7fff_ffff;
            (seed, entry)
        })
        .collect();
    keyed.sort_by_key(|(key, _)| *key);
    keyed.into_iter().map(|(_, entry)| entry).collect()
}

/// What the proven cards teach each witness.
struct Learnt {
    checks: HashMap<String, f64>,
    cards: f64,
    words: Words,
    held: HashMap<String, f64>,
    differing: HashMap<Difference, f64>,
}

impl Learnt {
    fn new(held_out: &[Read], train: &[Read]) -> Self {
        let mut checks: HashMap<String, f64> = HashMap::new();
        for read in held_out.iter().chain(train) {
            let failed: BTreeSet<&String> = read.failed.iter().map(|(check, _)| check).collect();
            for check in failed {
                *checks.entry(check.clone()).or_default() += 1.0;
            }
        }
        let mut held: HashMap<String, f64> = HashMap::new();
        let mut differing: HashMap<Difference, f64> = HashMap::new();
        for read in train {
            // A card phase-rs reads only in part teaches nothing about where the two forms differ.
            let Some((theirs, false)) = &read.theirs else {
                continue;
            };
            for fact in read
                .ours
                .keys()
                .chain(theirs.keys())
                .collect::<BTreeSet<_>>()
            {
                *held.entry(fact.clone()).or_default() += 1.0;
            }
            for difference in differences(&read.ours, theirs) {
                *differing.entry(difference).or_default() += 1.0;
            }
        }
        let known: Vec<_> = train
            .iter()
            .map(|read| (read.phrases.clone(), read.nodes.clone()))
            .collect();
        Self {
            checks,
            cards: count(held_out.len() + train.len()),
            words: Words::learn(&known),
            held,
            differing,
        }
    }

    /// The failed checks, each weighed by how seldom a proven card fails it.
    fn checks(&self, read: &Read) -> (f64, Vec<String>) {
        let names: BTreeSet<&String> = read.failed.iter().map(|(check, _)| check).collect();
        let weight = names
            .into_iter()
            .map(|check| {
                let failing = self.checks.get(check).copied().unwrap_or(0.0);
                -((failing + 0.5) / (self.cards + 1.0)).ln()
            })
            .sum();
        let said = read
            .failed
            .iter()
            .map(|(check, note)| format!("check {check}: {note}"))
            .collect();
        (weight, said)
    }

    /// The rarest differences from phase-rs, each weighed by how seldom a proven card with the fact differs so.
    fn map(&self, read: &Read) -> Option<(f64, Vec<String>)> {
        let (theirs, unread) = read.theirs.as_ref()?;
        let mut found: Vec<(f64, String)> = differences(&read.ours, theirs)
            .into_iter()
            .filter(|difference| !(*unread && difference.how.ours_has_more()))
            .map(|difference| {
                let differing = self.differing.get(&difference).copied().unwrap_or(0.0);
                let held = self.held.get(&difference.fact).copied().unwrap_or(0.0);
                let weight = -((differing + 1.0) / (held + 2.0)).ln();
                (
                    weight,
                    format!("map {} {}", difference.fact, difference.how.words()),
                )
            })
            .collect();
        found.sort_by(|a, b| b.0.total_cmp(&a.0));
        found.truncate(MAPPED);
        let weight = found.iter().map(|(weight, _)| weight).sum();
        Some((weight, found.into_iter().map(|(_, said)| said).collect()))
    }
}

/// A number of cards for a ratio.
fn count(cards: usize) -> f64 {
    f64::from(u32::try_from(cards).unwrap_or(u32::MAX))
}

/// The share of the held-out values at least as large as `value`, itself counted.
pub fn p_value(held_out: &[f64], value: f64) -> f64 {
    let above = held_out
        .iter()
        .filter(|held| **held >= value - 1e-9)
        .count();
    (count(above) + 1.0) / (count(held_out.len()) + 1.0)
}

/// How doubtful each witness finds a card: the checks, unexplained and missing nodes, and the map when phase-rs has the
/// card.
struct Weighed {
    checks: f64,
    unexplained: f64,
    missing: f64,
    map: Option<f64>,
    reasons: Vec<String>,
}

fn weigh(learnt: &Learnt, read: &Read) -> Weighed {
    let (checks, mut reasons) = learnt.checks(read);
    let doubt = learnt.words.doubt(&read.phrases, &read.nodes);
    if doubt.unexplained.0 > 0.0 {
        reasons.push(format!("words no phrase explains {}", doubt.unexplained.1));
    }
    if doubt.missing.0 > 0.0 {
        reasons.push(format!("words {}", doubt.missing.1));
    }
    let map = learnt.map(read).map(|(weight, said)| {
        reasons.extend(said);
        weight
    });
    Weighed {
        checks,
        unexplained: doubt.unexplained.0,
        missing: doubt.missing.0,
        map,
        reasons,
    }
}

/// Ranks the drafts: every witness is measured against held-out proven cards, `held_out` of them.
fn rank(proven: Vec<Read>, drafts: &[Read], held_out: usize) -> Ranking {
    let mut held = shuffled(proven);
    let train = held.split_off(held_out.min(held.len() / 2));
    let learnt = Learnt::new(&held, &train);
    let base: Vec<Weighed> = par_map(&held, |read| weigh(&learnt, read));
    let of = |part: fn(&Weighed) -> f64| base.iter().map(part).collect::<Vec<f64>>();
    let (checks, unexplained, missing) = (
        of(|card| card.checks),
        of(|card| card.unexplained),
        of(|card| card.missing),
    );
    let maps: Vec<f64> = base.iter().filter_map(|card| card.map).collect();
    let judge = |card: &Weighed| {
        let words =
            p_value(&unexplained, card.unexplained).min(p_value(&missing, card.missing)) * 2.0;
        [
            p_value(&checks, card.checks),
            words.min(1.0),
            card.map.map_or(SILENT, |map| p_value(&maps, map)),
        ]
    };
    let score = |p: [f64; 3]| p.iter().map(|p| -p.ln()).sum::<f64>();
    let mut proven_scores: Vec<f64> = base.iter().map(|card| score(judge(card))).collect();
    proven_scores.sort_by(f64::total_cmp);
    let threshold = proven_scores
        .get(proven_scores.len() * 95 / 100)
        .copied()
        .unwrap_or(0.0);
    let mut suspects: Vec<Suspect> = par_map(drafts, |read| {
        let card = weigh(&learnt, read);
        let p = judge(&card);
        Suspect {
            slug: read.slug.clone(),
            score: score(p),
            p,
            reasons: card.reasons,
        }
    });
    suspects.sort_by(|a, b| b.score.total_cmp(&a.score).then(a.slug.cmp(&b.slug)));
    Ranking {
        suspects,
        threshold,
        proven: (train.len(), held.len()),
    }
}

/// The findings of a `semantic-audit` TSV by source and slug.
pub fn failed_checks(tsv: &str) -> BTreeMap<(String, String), Failed> {
    let mut out: BTreeMap<(String, String), Failed> = BTreeMap::new();
    for line in tsv.lines().skip(1) {
        let cols: Vec<&str> = line.split('\t').collect();
        let [slug, check, _, note, ..] = cols[..] else {
            continue;
        };
        // The note ends in "(source, rank N)".
        let Some((note, source)) = note.rsplit_once(" (") else {
            continue;
        };
        let source = source.split(',').next().unwrap_or_default();
        out.entry((source.to_owned(), slug.to_owned()))
            .or_default()
            .push((check.to_owned(), note.to_owned()));
    }
    out
}

/// Ranks `drafts` against the proven cards of `corpus`; `checked` holds the findings of an earlier audit, which is run
/// anew when there is none.
pub fn refute(
    corpus: &[Entry],
    drafts: &[Entry],
    phase: &Value,
    checked: Option<&BTreeMap<(String, String), Failed>>,
    held_out: usize,
) -> Ranking {
    let phase = by_oracle_id(phase);
    let one = |entry: &&Entry| {
        let failed = match checked {
            Some(found) => found
                .get(&(entry.source.to_owned(), entry.slug.clone()))
                .cloned()
                .unwrap_or_default(),
            None => audit(&entry.card, &entry.printed)
                .into_iter()
                .map(|finding| (finding.check.to_owned(), finding.note))
                .collect(),
        };
        read(entry, failed, &phase)
    };
    let proven: Vec<&Entry> = corpus
        .iter()
        .filter(|entry| {
            entry.card.impl_status == ImplStatus::Full
                && entry
                    .card
                    .faces
                    .iter()
                    .any(|face| !face.abilities.is_empty())
        })
        .collect();
    let drafts: Vec<&Entry> = drafts.iter().collect();
    rank(par_map(&proven, one), &par_map(&drafts, one), held_out)
}

/// The table: slug, score, the likelihood of each witness and the reasons.
pub fn table(suspects: &[Suspect]) -> String {
    let mut text = String::from("slug\tscore\tchecks\twords\tmap\treasons\n");
    for suspect in suspects {
        let [checks, words, map] = suspect.p;
        let reasons = suspect.reasons.join("; ").replace(['\t', '\n'], " ");
        let _ = writeln!(
            text,
            "{}\t{:.2}\t{checks:.4}\t{words:.4}\t{map:.4}\t{reasons}",
            suspect.slug, suspect.score
        );
    }
    text
}

/// `refute`: ranks the drafts, writes the table and returns the counts.
pub fn command(args: &RefuteArgs) -> Result<String, CliError> {
    let text =
        |path: &Path| std::fs::read_to_string(path).map_err(|source| CliError::io(path, source));
    let (phase, pinned) = match &args.phase {
        Some(path) => {
            let data = text(path)?;
            let parsed = serde_json::from_str(&data)
                .map_err(|error| CliError::Config(format!("{}: {error}", path.display())))?;
            (parsed, format!("sha256 {}", sha256_hex(data.as_bytes())))
        }
        None => (Value::Null, "none".to_owned()),
    };
    let checked = match &args.audit {
        Some(path) => Some(failed_checks(&text(path)?)),
        None => None,
    };
    let proven = corpus(Path::new(CORPUS_DIR), Path::new(CORPUS_FIXTURES))?;
    let entries = drafts(Path::new(DEFAULT_DIR))?;
    let ranking = refute(&proven, &entries, &phase, checked.as_ref(), HELD_OUT);
    let doubtful = ranking
        .suspects
        .iter()
        .filter(|suspect| suspect.score > ranking.threshold)
        .count();
    let summary = format!(
        "drafts {}, above the 95% line of the proven cards ({:.2}): {doubtful}\nproven cards learnt from {}, held out {}\nphase-rs data {pinned}",
        ranking.suspects.len(),
        ranking.threshold,
        ranking.proven.0,
        ranking.proven.1,
    );
    let shown = args.top.unwrap_or(ranking.suspects.len());
    let table = table(&ranking.suspects[..shown.min(ranking.suspects.len())]);
    let Some(path) = &args.out else {
        return Ok(format!("{table}\n{summary}"));
    };
    std::fs::write(path, table).map_err(|source| CliError::io(path, source))?;
    Ok(format!("{summary}\nwritten {}", path.display()))
}
