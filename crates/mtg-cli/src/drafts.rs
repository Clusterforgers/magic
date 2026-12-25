//! Drafts of the read tier in this crate: the whole rules files under `drafts/` that `promote --draft` writes, embedded
//! at build time; whether one fits its stored card, the smoke gate on one, and the store `compile` keeps in `card_drafts`
//! (`docs/cards-dsl.md`, Proposals and drafts, Drafts).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::panic::resume_unwind;
use std::sync::atomic::{AtomicUsize, Ordering};

use mtg_cards::card::Card;
use mtg_cards::compile::compile;
use mtg_cards::load::{Library, LoadError};
use mtg_cards::proposal::partial::{LedgerLine, PartialProof};
use mtg_cards::support::{Support, drifted_support, read_hash, support, written_read_hash};
use mtg_cards::{Caps, CardDefinition, DraftRules, PrintedCard, ReadState};
use mtg_db::{Database, DraftKey, NewDraft};
use mtg_import::ids::OracleId;
use mtg_testkit::smoke::{DEFAULT_SEEDS, SmokeFailure, SmokeReport, smoke_card};

use crate::compile::Invalid;
use crate::error::CliError;
use crate::status::missing_table;

/// Every file under `drafts/` with its slug (the file name without `.json`), by slug.
const FILES: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/draft_files.rs"));

/// Every file under `drafts/meta/` with its slug, by slug.
const META: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/draft_meta.rs"));

/// The folder of the drafts' metadata below the drafts directory.
pub const META_DIR: &str = "meta";

/// Where `promote --draft` writes, seen from the repository root.
pub const DEFAULT_DIR: &str = "crates/mtg-cli/drafts";

/// The folder of the cards' Scryfall records below the drafts directory.
pub const FIXTURES: &str = "fixtures";

/// How many drafts the compile report lists as invalid.
const INVALID_SHOWN: usize = 20;

/// The embedded draft files: slug and text, by slug.
pub fn embedded() -> &'static [(&'static str, &'static str)] {
    FILES
}

/// The embedded metadata files: slug and text, by slug.
pub fn embedded_meta() -> &'static [(&'static str, &'static str)] {
    META
}

/// The lowercase card and face names of the embedded drafts; a draft that does not parse names nothing.
pub fn names() -> &'static BTreeSet<String> {
    static NAMES: std::sync::OnceLock<BTreeSet<String>> = std::sync::OnceLock::new();
    NAMES.get_or_init(|| {
        FILES
            .iter()
            .filter_map(|(_, text)| serde_json::from_str::<Card>(text).ok())
            .flat_map(|card| {
                let faces: Vec<String> = card.faces.iter().map(|f| f.name.to_lowercase()).collect();
                std::iter::once(card.name.to_lowercase()).chain(faces)
            })
            .collect()
    })
}

/// Where a draft came from, which `drafts/meta/<slug>.json` and a proposal's `meta/<slug>.json` say; a draft without
/// a file is a sweep draft whose text was not matched.
#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct DraftMeta {
    /// Who wrote it: `sweep` or `forge`; none leaves the choice to the caller.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// The source's Oracle text equals the printed text after normalising; an absent key is false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub oracle_matches: bool,
    /// The constructs a translator could not express; a card with any is never a draft.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gaps: Vec<String>,
    /// The script lines of a Forge translation and what became of each, which the proof of a partial draft reads.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lines: Vec<LedgerLine>,
    /// The proof that lets the by-hand lines of a partial draft stand; none for a whole draft.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proof: Option<PartialProof>,
    /// A clause of the whole draft reads back as other text than the card (`readback:Differs`): it runs on a player's
    /// read alone, never on the Forge trust.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub differs: bool,
}

impl DraftMeta {
    /// The metadata a file holds; anything unreadable is the default (a sweep draft).
    pub fn parse(text: &str) -> DraftMeta {
        serde_json::from_str(text).unwrap_or_default()
    }

    /// The source the draft is stored with: the file's, else `fallback`, else `sweep`.
    pub fn source_or(&self, fallback: Option<&str>) -> String {
        self.source
            .as_deref()
            .or(fallback)
            .unwrap_or(mtg_db::SOURCE_SWEEP)
            .to_owned()
    }
}

/// Why a draft does not stand for its stored card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Misfit {
    /// The rules fail a check of the loader or are not whole (a status other than `full`, a `Manual` ability).
    Unloadable(String),
    /// Written for another text and not playable on it: the card's faces changed, or the draft is partial.
    Stale,
    /// A `Verified` reading, or a rules file the draft does not outrank, already runs the card.
    Outranked,
}

impl Misfit {
    /// The reason in a few words.
    pub fn reason(&self) -> String {
        match self {
            Misfit::Unloadable(message) => format!("not a loadable whole draft: {message}"),
            Misfit::Stale => "written for another text".into(),
            Misfit::Outranked => "the card runs without it".into(),
        }
    }
}

/// The row a library takes for a draft, with the read state it should have; a draft with a proof is a trusted Forge
/// translation, and a whole draft whose clauses read back as other text is marked so (it runs on a read alone).
fn row(
    printed: &PrintedCard,
    card: &Card,
    proof: Option<&PartialProof>,
    read: ReadState,
) -> DraftRules {
    DraftRules {
        differs: proof.is_none() && !mtg_cards::proposal::differing(card, printed).is_empty(),
        ..loading_row(printed, card, proof, read)
    }
}

/// [`row`] without the read-back mark: whether a library loads a draft never depends on it, and reading every clause
/// back is the costliest part of a row.
fn loading_row(
    printed: &PrintedCard,
    card: &Card,
    proof: Option<&PartialProof>,
    read: ReadState,
) -> DraftRules {
    DraftRules {
        oracle_id: printed.oracle_id.clone(),
        read_hash: read_hash(printed, card),
        rules: serde_json::to_value(card).unwrap_or_default(),
        read,
        forge: proof.is_some(),
        proof: proof.cloned(),
        differs: false,
    }
}

/// A draft to check: the card it is for, its rules and the proof of its by-hand lines, if any.
pub type DraftItem<'a> = (&'a PrintedCard, &'a Card, Option<&'a PartialProof>);

fn unproved<'a>(items: &[(&'a PrintedCard, &'a Card)]) -> Vec<DraftItem<'a>> {
    items.iter().map(|(p, c)| (*p, *c, None)).collect()
}

/// The first problem of each row the library left out, by oracle id.
fn broken_rows(left_out: &[LoadError]) -> BTreeMap<&str, String> {
    let mut broken = BTreeMap::new();
    for error in left_out {
        if let Some(id) = error.file.strip_prefix("card_drafts/") {
            broken
                .entry(id)
                .or_insert_with(|| format!("{}: {}", error.path, error.message));
        }
    }
    broken
}

/// Whether the card's rules file decides it before a draft: always unless it is `Partial`, `Manual` or `Stale` and
/// the draft is whole.
pub fn corpus_outranks(library: &Library, printed: &PrintedCard, caps: &Caps, whole: bool) -> bool {
    library.card(&printed.oracle_id).is_some_and(|rules| {
        !(whole
            && support(Some(rules), printed, caps)
                .support
                .yields_to_whole_draft())
    })
}

/// Whether each draft fits its stored card, in the order of `items`: it loads as a draft (a whole rules file), is
/// written for the stored text (a whole one may be for an older text of the same faces), and no `Verified` reading or
/// rules file ([`corpus_outranks`]) runs the card without it.
pub fn misfits(
    library: &Library,
    caps: &Caps,
    items: &[(&PrintedCard, &Card)],
) -> Vec<Option<Misfit>> {
    misfits_proved(library, caps, &unproved(items))
}

/// [`misfits`] for drafts that may carry a proof: a partial draft loads when its proof backs its by-hand lines.
pub fn misfits_proved(library: &Library, caps: &Caps, items: &[DraftItem]) -> Vec<Option<Misfit>> {
    // Whether a draft loads reads its structure and its proof, never what it reads back as, so the rows skip the
    // read-back and are checked one at a time.
    let left_out = library.drafts_left_out(
        items
            .iter()
            .map(|(printed, card, proof)| loading_row(printed, card, *proof, ReadState::Pending)),
    );
    let broken = broken_rows(&left_out);
    // Each draft compiles its printed card again: the drafts share the cores.
    par_map(items, |(printed, card, proof)| {
        if let Some(message) = broken.get(printed.oracle_id.as_str()) {
            return Some(Misfit::Unloadable(message.clone()));
        }
        // A whole draft outlives a change of the text (`Draft::drifted`), whatever the engine lacks today.
        let drifted = support(Some(card), printed, caps).support == Support::Stale;
        if drifted
            && (proof.is_some() || drifted_support(card, printed, &Caps::everything()).is_none())
        {
            return Some(Misfit::Stale);
        }
        let compiled = compile(printed).card;
        let verified = support(compiled.as_ref(), printed, caps).support == Support::Verified;
        // A rules file that itself plays on for the older text goes before such a draft.
        let file_plays = drifted
            && library
                .card(&printed.oracle_id)
                .is_some_and(|rules| drifted_support(rules, printed, caps).is_some());
        (verified || file_plays || corpus_outranks(library, printed, caps, proof.is_none()))
            .then_some(Misfit::Outranked)
    })
}

/// `f` over `items` on every core, in the order of `items`; a panic in `f` is raised again in the caller. Each core takes
/// the next item when it is done with one: a few drafts take a thousand times as long as most.
pub fn par_map<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let next = AtomicUsize::new(0);
    let mut done: Vec<(usize, R)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads.min(items.len()).max(1))
            .map(|_| {
                scope.spawn(|| {
                    let mut out = Vec::new();
                    loop {
                        let index = next.fetch_add(1, Ordering::Relaxed);
                        let Some(item) = items.get(index) else {
                            break out;
                        };
                        out.push((index, f(item)));
                    }
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| worker.join().unwrap_or_else(|panic| resume_unwind(panic)))
            .collect()
    });
    done.sort_unstable_by_key(|(index, _)| *index);
    done.into_iter().map(|(_, result)| result).collect()
}

/// The definition the engine runs for each draft once a player approved it, in the order of `items`, or why the engine
/// would not run it as `Read` (the loader refuses it, a primitive it lacks, a card it knows better).
pub fn read_definitions(
    library: &Library,
    caps: &Caps,
    items: &[(&PrintedCard, &Card)],
) -> Vec<Result<CardDefinition, String>> {
    read_definitions_proved(library, caps, &unproved(items))
}

/// [`read_definitions`] for drafts that may carry a proof: a partial draft runs as `Partial` on a read.
pub fn read_definitions_proved(
    library: &Library,
    caps: &Caps,
    items: &[DraftItem],
) -> Vec<Result<CardDefinition, String>> {
    // A row reads its draft back (`differing`): the drafts share the cores.
    let rows: Vec<DraftRules> = par_map(items, |(printed, card, proof)| {
        row(printed, card, *proof, ReadState::Approved)
    });
    let (library, left_out) = library.with_drafts(&rows);
    let broken = broken_rows(&left_out);
    items
        .iter()
        .map(|(printed, _, proof)| {
            if let Some(message) = broken.get(printed.oracle_id.as_str()) {
                return Err(message.clone());
            }
            let assembled = library.assemble(printed, caps);
            match assembled.support.support {
                Support::Read if proof.is_none() => Ok(assembled.definition),
                Support::Partial if proof.is_some() && assembled.definition.read => {
                    Ok(assembled.definition)
                }
                state => Err(format!("the engine runs it as {state:?}, not Read")),
            }
        })
        .collect()
}

/// How a draft failed the smoke gate, without the game it failed in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SmokeKind {
    /// An invariant of the engine broke.
    Invariant,
    /// The engine refused an answer or failed internally.
    Engine,
    /// A game did not end.
    Stuck,
    /// A game ended in an inconsistent way.
    BadEnding,
    /// The engine panicked.
    Panicked,
    /// No game used the card.
    NeverSeen,
}

impl SmokeKind {
    /// The kind of a failure.
    pub fn of(failure: &SmokeFailure) -> SmokeKind {
        match failure {
            SmokeFailure::Invariant { .. } => SmokeKind::Invariant,
            SmokeFailure::Engine { .. } => SmokeKind::Engine,
            SmokeFailure::Stuck { .. } => SmokeKind::Stuck,
            SmokeFailure::BadEnding { .. } => SmokeKind::BadEnding,
            SmokeFailure::Panicked { .. } => SmokeKind::Panicked,
            SmokeFailure::NeverSeen { .. } => SmokeKind::NeverSeen,
        }
    }

    /// The kind in a word.
    pub fn word(self) -> &'static str {
        match self {
            SmokeKind::Invariant => "invariant",
            SmokeKind::Engine => "engine error",
            SmokeKind::Stuck => "stuck",
            SmokeKind::BadEnding => "bad ending",
            SmokeKind::Panicked => "panic",
            SmokeKind::NeverSeen => "never seen",
        }
    }
}

/// Plays the draft in the bot games of the gate (the default seeds, at two and four seats): the failure's kind and its
/// first game, or the report of a draft that passes.
pub fn smoke(definition: &CardDefinition) -> Result<SmokeReport, (SmokeKind, String)> {
    let report = smoke_card(definition, &DEFAULT_SEEDS);
    match &report.failure {
        Some(failure) => Err((SmokeKind::of(failure), failure.to_string())),
        None => Ok(report),
    }
}

/// What `compile` did with the drafts the build embeds.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DraftCounts {
    /// Draft files in the build.
    pub embedded: usize,
    /// Drafts stored that were not before.
    pub new: usize,
    /// Drafts stored and retired that are current again.
    pub revived: usize,
    /// Drafts that were stored and current already.
    pub unchanged: usize,
    /// Drafts stored and current with the same rules whose meta (source, match, `differs` mark, proof) changed, now
    /// rewritten: the server reads the meta, so a mark added to a draft must reach the database.
    pub updated: usize,
    /// Stored current drafts the build no longer holds, now retired.
    pub retired: usize,
    /// Drafts of a card that is not stored.
    pub no_card: usize,
    /// Drafts written for another text than the stored card's.
    pub stale: usize,
    /// Drafts of a card that is `Verified` without them.
    pub outranked: usize,
    /// Drafts that do not parse or load as a whole draft.
    pub invalid: Vec<Invalid>,
}

impl DraftCounts {
    /// The counts as text.
    pub fn render(&self) -> String {
        let mut text = format!(
            "  drafts: {} in the build: {} new, {} revived, {} updated, {} unchanged, {} retired\n  not stored: {} no stored card, {} written for another text, {} Verified without them, {} invalid",
            self.embedded,
            self.new,
            self.revived,
            self.updated,
            self.unchanged,
            self.retired,
            self.no_card,
            self.stale,
            self.outranked,
            self.invalid.len()
        );
        for card in self.invalid.iter().take(INVALID_SHOWN) {
            let _ = write!(text, "\n    {}: {}", card.card, card.problems.join("; "));
        }
        if self.invalid.len() > INVALID_SHOWN {
            let _ = write!(
                text,
                "\n    and {} more",
                self.invalid.len() - INVALID_SHOWN
            );
        }
        text
    }
}

/// The drafts of the build that fit a stored card, as rows to store, with the counts of those left out.
pub fn fitting(
    files: &[(&str, &str)],
    meta: &[(&str, &str)],
    library: &Library,
    caps: &Caps,
    cards: &[PrintedCard],
) -> (Vec<NewDraft>, DraftCounts) {
    let by_id: BTreeMap<&str, &PrintedCard> = cards
        .iter()
        .map(|card| (card.oracle_id.as_str(), card))
        .collect();
    let mut counts = DraftCounts {
        embedded: files.len(),
        ..DraftCounts::default()
    };
    let metas: BTreeMap<&str, DraftMeta> = meta
        .iter()
        .map(|(slug, text)| (*slug, DraftMeta::parse(text)))
        .collect();
    let mut parsed: Vec<(&PrintedCard, Card, &str)> = Vec::new();
    for (slug, text) in files {
        match serde_json::from_str::<Card>(text) {
            Err(error) => counts.invalid.push(Invalid {
                card: (*slug).to_owned(),
                problems: vec![error.to_string()],
            }),
            Ok(card) => match by_id.get(card.oracle_id.as_str()) {
                Some(printed) => parsed.push((printed, card, slug)),
                None => counts.no_card += 1,
            },
        }
    }
    // Only a trusted Forge translation may carry a proof.
    let proofs: Vec<Option<&PartialProof>> = parsed
        .iter()
        .map(|(_, _, slug)| {
            let meta = metas.get(slug)?;
            (meta.source.as_deref() == Some(mtg_db::SOURCE_FORGE) && meta.oracle_matches)
                .then_some(meta.proof.as_ref())
                .flatten()
        })
        .collect();
    let items: Vec<DraftItem> = parsed
        .iter()
        .zip(&proofs)
        .map(|((p, c, _), proof)| (*p, c, *proof))
        .collect();
    let mut put = BTreeMap::new();
    for (((printed, card, slug), misfit), proof) in parsed
        .iter()
        .zip(misfits_proved(library, caps, &items))
        .zip(&proofs)
    {
        match misfit {
            Some(Misfit::Stale) => counts.stale += 1,
            Some(Misfit::Outranked) => counts.outranked += 1,
            Some(Misfit::Unloadable(message)) => counts.invalid.push(Invalid {
                card: (*slug).to_owned(),
                problems: vec![message],
            }),
            None => {
                let meta = metas.get(slug).cloned().unwrap_or_default();
                let draft = NewDraft {
                    oracle_id: OracleId(printed.oracle_id.clone()),
                    // The hash it was written with, so a draft and its verdicts outlive a change of the text.
                    read_hash: written_read_hash(card),
                    rules: serde_json::to_value(card).unwrap_or_default(),
                    source: meta.source_or(None),
                    oracle_matches: meta.oracle_matches,
                    differs: meta.differs,
                    proof: proof.and_then(|proof| serde_json::to_value(proof).ok()),
                };
                put.insert(draft.oracle_id.clone(), draft);
            }
        }
    }
    (put.into_values().collect(), counts)
}

/// What a run writes to `card_drafts`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DraftChange {
    /// Drafts to make current: new ones and retired ones that return.
    pub put: Vec<NewDraft>,
    /// Stored current drafts the build does not hold.
    pub retire: Vec<DraftKey>,
}

/// What a stored draft holds besides its key and rules: whether it is retired and its meta.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct StoredMeta {
    /// The draft is retired.
    pub retired: bool,
    /// Where the draft came from.
    pub source: String,
    /// Its source's Oracle text matched the card's.
    pub oracle_matches: bool,
    /// It is marked as reading back as other text.
    pub differs: bool,
    /// The proof of a partial draft.
    pub proof: Option<serde_json::Value>,
}

impl StoredMeta {
    /// The meta of a stored draft.
    pub fn of(draft: &mtg_db::StoredDraft) -> Self {
        Self {
            retired: draft.retired,
            source: draft.source.clone(),
            oracle_matches: draft.oracle_matches,
            differs: draft.differs,
            proof: draft.proof.clone(),
        }
    }

    /// Whether the build's draft of the same key carries this meta.
    fn same_as(&self, draft: &NewDraft) -> bool {
        self.source == draft.source
            && self.oracle_matches == draft.oracle_matches
            && self.differs == draft.differs
            && self.proof == draft.proof
    }
}

/// Sorts the drafts the build holds against the stored ones: `stored` maps each key already stored (retired or not) to
/// its meta, `current` lists the keys that are not retired. Fills the counts of the sorting.
pub fn plan_changes(
    held: Vec<NewDraft>,
    stored: &BTreeMap<DraftKey, StoredMeta>,
    current: &[DraftKey],
    counts: &mut DraftCounts,
) -> DraftChange {
    let mut change = DraftChange::default();
    let mut keys = BTreeSet::new();
    for draft in held {
        let key = DraftKey {
            oracle_id: draft.oracle_id.clone(),
            read_hash: draft.read_hash.clone(),
        };
        match stored.get(&key) {
            Some(meta) if meta.retired => {
                counts.revived += 1;
                change.put.push(draft);
            }
            Some(meta) if meta.same_as(&draft) => counts.unchanged += 1,
            Some(_) => {
                counts.updated += 1;
                change.put.push(draft);
            }
            None => {
                counts.new += 1;
                change.put.push(draft);
            }
        }
        keys.insert(key);
    }
    change.retire = current
        .iter()
        .filter(|key| !keys.contains(*key))
        .cloned()
        .collect();
    counts.retired = change.retire.len();
    change
}

/// Makes the drafts of the build that fit the stored `cards` the current drafts in `card_drafts` (the card's other
/// current draft is retired, a retired draft of the same hash is current again) and retires the stored current drafts the
/// build no longer holds. Rows are never deleted.
pub async fn store(
    db: &Database,
    library: &Library,
    caps: &Caps,
    cards: &[PrintedCard],
) -> Result<DraftCounts, CliError> {
    store_files(db, embedded(), embedded_meta(), library, caps, cards).await
}

/// [`store`] for these draft files (slug and text) instead of the embedded ones.
pub async fn store_files(
    db: &Database,
    files: &[(&str, &str)],
    meta: &[(&str, &str)],
    library: &Library,
    caps: &Caps,
    cards: &[PrintedCard],
) -> Result<DraftCounts, CliError> {
    let (held, mut counts) = fitting(files, meta, library, caps, cards);
    let repo = db.drafts();
    let missing = |error: mtg_db::DbError| {
        if missing_table(&error) {
            CliError::Config("the schema is not applied yet; `mtg-cli ingest` applies it".into())
        } else {
            CliError::Db(error)
        }
    };
    let keys: Vec<DraftKey> = held
        .iter()
        .map(|draft| DraftKey {
            oracle_id: draft.oracle_id.clone(),
            read_hash: draft.read_hash.clone(),
        })
        .collect();
    let stored: BTreeMap<DraftKey, StoredMeta> = repo
        .get(&keys)
        .await
        .map_err(missing)?
        .iter()
        .map(|draft| (draft.key(), StoredMeta::of(draft)))
        .collect();
    let current: Vec<DraftKey> = repo
        .current()
        .await?
        .iter()
        .map(mtg_db::StoredDraft::key)
        .collect();
    let change = plan_changes(held, &stored, &current, &mut counts);
    repo.insert(&change.put).await?;
    repo.retire(&change.retire).await?;
    Ok(counts)
}

#[cfg(test)]
mod tests {
    //! Goal: the build's drafts sort against the stored ones into new, revived, updated (same rules, changed meta) and
    //! unchanged, a stored current draft the build lacks is retired, and a card that appears in two ways keeps one draft.
    use rstest::rstest;
    use serde_json::json;

    use super::*;

    fn draft(id: &str, hash: &str) -> NewDraft {
        NewDraft {
            oracle_id: OracleId(id.into()),
            read_hash: hash.into(),
            rules: json!({}),
            source: "sweep".into(),
            oracle_matches: false,
            differs: false,
            proof: None,
        }
    }

    fn key(id: &str, hash: &str) -> DraftKey {
        DraftKey {
            oracle_id: OracleId(id.into()),
            read_hash: hash.into(),
        }
    }

    /// Counts as (new, revived, updated, unchanged, retired) and the keys put and retired.
    type Outcome = (
        (usize, usize, usize, usize, usize),
        Vec<&'static str>,
        Vec<&'static str>,
    );

    #[rstest]
    #[case::empty(&[], &[], ((0, 0, 0, 0, 0), vec![], vec![]))]
    #[case::new(&[("a", "h1")], &[], ((1, 0, 0, 0, 0), vec!["h1"], vec![]))]
    #[case::unchanged(&[("a", "h1")], &[("a", "h1", false)], ((0, 0, 0, 1, 0), vec![], vec![]))]
    #[case::revived(&[("a", "h1")], &[("a", "h1", true), ("a", "h2", false)], ((0, 1, 0, 0, 1), vec!["h1"], vec!["h2"]))]
    #[case::replaced(&[("a", "h2")], &[("a", "h1", false)], ((1, 0, 0, 0, 1), vec!["h2"], vec!["h1"]))]
    #[case::gone(&[], &[("a", "h1", false)], ((0, 0, 0, 0, 1), vec![], vec!["h1"]))]
    fn the_build_is_sorted_against_the_stored_drafts(
        #[case] held: &[(&str, &str)],
        #[case] stored: &[(&str, &str, bool)],
        #[case] expected: Outcome,
    ) {
        let held: Vec<NewDraft> = held.iter().map(|(id, hash)| draft(id, hash)).collect();
        let stored_map: BTreeMap<DraftKey, StoredMeta> = stored
            .iter()
            .map(|(id, hash, retired)| {
                let meta = StoredMeta {
                    retired: *retired,
                    source: "sweep".into(),
                    ..StoredMeta::default()
                };
                (key(id, hash), meta)
            })
            .collect();
        let current: Vec<DraftKey> = stored
            .iter()
            .filter(|(_, _, retired)| !retired)
            .map(|(id, hash, _)| key(id, hash))
            .collect();
        let mut counts = DraftCounts::default();

        let change = plan_changes(held, &stored_map, &current, &mut counts);

        let counted = (
            counts.new,
            counts.revived,
            counts.updated,
            counts.unchanged,
            counts.retired,
        );
        let put: Vec<&str> = change.put.iter().map(|d| d.read_hash.as_str()).collect();
        let retire: Vec<&str> = change.retire.iter().map(|k| k.read_hash.as_str()).collect();
        assert_eq!((counted, put, retire), (expected.0, expected.1, expected.2));
    }

    /// A stored current draft whose rules are the build's but whose meta is not is rewritten (End the Festivities was
    /// marked `differs` after it was stored, and the server kept reading it unmarked).
    #[rstest]
    #[case::differs_mark(|meta: &mut StoredMeta| meta.differs = true)]
    #[case::source(|meta: &mut StoredMeta| meta.source = "forge".into())]
    #[case::oracle_match(|meta: &mut StoredMeta| meta.oracle_matches = true)]
    #[case::proof(|meta: &mut StoredMeta| meta.proof = Some(json!({"rows": []})))]
    fn a_changed_meta_rewrites_the_stored_draft(#[case] change_meta: fn(&mut StoredMeta)) {
        let mut stored = StoredMeta {
            source: "sweep".into(),
            ..StoredMeta::default()
        };
        change_meta(&mut stored);
        let stored_map = BTreeMap::from([(key("a", "h1"), stored)]);
        let mut counts = DraftCounts::default();

        let change = plan_changes(
            vec![draft("a", "h1")],
            &stored_map,
            &[key("a", "h1")],
            &mut counts,
        );

        assert_eq!(
            (counts.updated, counts.unchanged, counts.retired),
            (1, 0, 0)
        );
        assert_eq!(change.put, vec![draft("a", "h1")]);
        assert_eq!(change.retire, Vec::<DraftKey>::new());
    }

    #[test]
    fn the_counts_render_every_figure() {
        let counts = DraftCounts {
            embedded: 9,
            new: 3,
            revived: 1,
            updated: 8,
            unchanged: 2,
            retired: 4,
            no_card: 5,
            stale: 6,
            outranked: 7,
            invalid: vec![Invalid {
                card: "x".into(),
                problems: vec!["bad".into()],
            }],
        };
        let text = counts.render();
        for part in [
            "9 in the build",
            "3 new",
            "1 revived",
            "8 updated",
            "2 unchanged",
            "4 retired",
            "5 no stored card",
            "6 written for another text",
            "7 Verified without them",
            "1 invalid",
            "x: bad",
        ] {
            assert!(text.contains(part), "{part} in {text}");
        }
    }
}

#[cfg(test)]
mod loading_tests {
    //! Goal: whether a library loads a draft does not depend on its read-back mark, so the rows `misfits` loads leave the
    //! costly read-back out: a library leaves out the same drafts either way, for drafts that read back as other text too.
    use super::*;

    /// The first `count` drafts whose record marks them `differs`, whichever wait for a reader now.
    fn marked(count: usize) -> Vec<&'static str> {
        embedded_meta()
            .iter()
            .filter(|(_, text)| {
                serde_json::from_str::<serde_json::Value>(text).unwrap()["differs"] == true
            })
            .map(|(slug, _)| *slug)
            .take(count)
            .collect()
    }

    /// The drafts of `slugs` with the cards of their records in `drafts/fixtures`.
    fn drafts_with_cards(slugs: &[&str]) -> Vec<(PrintedCard, Card)> {
        let fixtures = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("drafts")
            .join(FIXTURES);
        slugs
            .iter()
            .map(|slug| {
                let text = embedded().iter().find(|(s, _)| s == slug).unwrap().1;
                let record =
                    std::fs::read_to_string(fixtures.join(format!("{slug}.json"))).unwrap();
                let record = mtg_import::scryfall::cards(format!("[{record}]").as_bytes())
                    .next()
                    .unwrap()
                    .unwrap();
                let card: Card = serde_json::from_str(text).unwrap();
                (mtg_testkit::corpus::printed_card(&record), card)
            })
            .collect()
    }

    #[test]
    fn a_library_leaves_out_the_same_drafts_with_or_without_the_read_back() {
        let library = mtg_cards::builtin::library().unwrap();
        // Two drafts marked `differs`, and one the library refuses: a partial draft without a proof.
        let mut drafts = drafts_with_cards(&marked(3));
        drafts[2].1.impl_status = mtg_cards::card::ImplStatus::Partial;
        let read_back: Vec<DraftRules> = drafts
            .iter()
            .map(|(printed, card)| row(printed, card, None, ReadState::Pending))
            .collect();
        let loading: Vec<DraftRules> = drafts
            .iter()
            .map(|(printed, card)| loading_row(printed, card, None, ReadState::Pending))
            .collect();

        assert!(
            read_back.iter().filter(|row| row.differs).count() >= 2,
            "{read_back:?}"
        );
        for (read_back, loading) in read_back.iter().zip(&loading) {
            let unmarked = DraftRules {
                differs: false,
                ..read_back.clone()
            };
            assert_eq!(&unmarked, loading);
        }
        let left_out = library.with_drafts(&loading).1;
        assert_eq!(left_out.len(), 1, "{left_out:?}");
        assert_eq!(library.with_drafts(&read_back).1, left_out);
    }
}

#[cfg(test)]
mod par_tests {
    //! Goal: the drafts judged on every core come back in their order, at any length, and a panic in one reaches the caller.
    use rstest::rstest;

    use super::par_map;

    #[rstest]
    fn the_results_keep_the_order_of_the_items(#[values(0, 1, 31, 32, 33, 1000)] len: usize) {
        let items: Vec<usize> = (0..len).collect();
        assert_eq!(
            par_map(&items, |n| n * 2),
            items.iter().map(|n| n * 2).collect::<Vec<_>>()
        );
    }

    #[test]
    #[should_panic(expected = "item 700")]
    fn a_panic_in_one_item_reaches_the_caller() {
        let items: Vec<usize> = (0..1000).collect();
        par_map(&items, |&n| assert!(n != 700, "item {n}"));
    }
}
