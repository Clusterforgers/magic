//! Goal: every draft under `drafts/` is a whole rules file the checker marks `Unchecked` (`Mismatch` too for a matched Forge draft or one marked `differs`, whose clauses read back as other text only when it is marked so), in canonical form, named after
//! its card, with one record of the card's Scryfall data (equal to the cached Oracle Cards file where there is one),
//! written for the text of that record, so its read hash is the one `compile` stores, and no rules file or `Verified`
//! compiled row outranks it; the embedded set is the directory. `MTG_UPDATE_FIXTURES=1` rewrites each record that differs from
//! the cached Oracle Cards file, with its draft's fingerprints, so the checker judges the draft by the new text.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use mtg_cards::builtin;
use mtg_cards::card::Card;
use mtg_cards::load::{Library, canonical, slug, unwhole};
use mtg_cards::proposal::partial::PartialProof;
use mtg_cards::proposal::{ClauseState, Verdict, check, check_exact};
use mtg_cards::support::{oracle_fingerprint, read_hash};
use mtg_cards::validate::named_cards;
use mtg_cards::{Caps, PrintedCard};
use mtg_cli::cache::{Cache, default_dir};
use mtg_cli::drafts::{self, DraftItem, DraftMeta, FIXTURES, Misfit, misfits_proved, par_map};
use mtg_cli::w2a_promote::fixture::{w2a_oracle_cards, w2a_records};
use mtg_import::scryfall::{CardRecord, cards, cards_jsonl};
use mtg_testkit::corpus::printed_card;
use serde::{Deserialize, Serialize};

use crate::kept::{Kept, Known, digest};

/// The drafts directory of this crate.
pub fn dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("drafts")
}

/// One draft with the record of its card.
pub struct Item {
    /// The file name without `.json`.
    pub slug: String,
    /// The text of the draft file.
    pub text: String,
    /// The draft.
    pub card: Card,
    /// The text of the record file.
    pub record: String,
    /// The card as the importer reads its record.
    pub printed: PrintedCard,
}

fn read_record(text: &str) -> Result<CardRecord, String> {
    cards(format!("[{text}]").as_bytes())
        .next()
        .ok_or_else(|| "the file holds no record".to_owned())?
        .map_err(|error| error.to_string())
}

/// The slugs of the `.json` files of a directory, sorted.
fn slugs_in(dir: &Path) -> Vec<String> {
    let mut slugs: Vec<String> = fs::read_dir(dir).map_or_default(|entries| {
        entries
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.is_file() && path.extension().is_some_and(|e| e == "json"))
            .filter_map(|path| Some(path.file_stem()?.to_str()?.to_owned()))
            .collect()
    });
    slugs.sort();
    slugs
}

/// Every draft of the directory with its record, read once per process on every core; a file that cannot be read is
/// reported with the others' problems.
pub fn items() -> (&'static [Item], Vec<String>) {
    static ITEMS: OnceLock<(Vec<Item>, Vec<String>)> = OnceLock::new();
    let (found, problems) = ITEMS.get_or_init(|| {
        let mut found = Vec::new();
        let mut problems = Vec::new();
        for item in par_map(&slugs_in(&dir()), |slug| read_item(slug)) {
            match item {
                Ok(item) => found.push(item),
                Err(problem) => problems.push(problem),
            }
        }
        (found, problems)
    });
    (found, problems.clone())
}

/// The draft `slug` with its record, or why it cannot be read.
fn read_item(slug: &str) -> Result<Item, String> {
    let text = fs::read_to_string(dir().join(format!("{slug}.json"))).unwrap();
    let card = serde_json::from_str::<Card>(&text)
        .map_err(|error| format!("{slug}: the draft does not parse: {error}"))?;
    let record_file = dir().join(FIXTURES).join(format!("{slug}.json"));
    let record = fs::read_to_string(&record_file)
        .map_err(|_| format!("{slug}: no record at {}", record_file.display()))?;
    let parsed = read_record(&record)
        .map_err(|error| format!("{slug}: the record does not import: {error}"))?;
    Ok(Item {
        slug: slug.to_owned(),
        text,
        card,
        record,
        printed: printed_card(&parsed),
    })
}

/// The names a draft may name: the corpus, the drafts and every card a draft names. `promote --draft` checks each
/// named card against every stored card, as the offer does; `every_card_a_draft_names_is_a_cached_card` checks them
/// against the Oracle Cards file.
fn names_of(items: &[Item]) -> BTreeSet<String> {
    let library = builtin::library().unwrap();
    let mut names = mtg_cli::w2a_promote::w2a_known_names(library);
    for item in items {
        names.insert(item.printed.name.to_lowercase());
        names.extend(item.printed.faces.iter().map(|f| f.name.to_lowercase()));
        names.extend(named_cards(&item.card).iter().map(|n| n.to_lowercase()));
    }
    names
}

/// Runs on the Oracle Cards file of the cache and says so when there is none.
#[test]
fn every_card_a_draft_names_is_a_cached_card() {
    let Some((_, cards)) = oracle_printed() else {
        eprintln!(
            "skipped: no Oracle Cards file; set MTG_REAL_DATA_DIR or run `mtg-cli fetch scryfall`"
        );
        return;
    };
    let (items, mut problems) = items();
    let real: BTreeSet<String> = cards
        .iter()
        .flat_map(|card| {
            let faces = card.faces.iter().map(|f| f.name.to_lowercase());
            std::iter::once(card.name.to_lowercase()).chain(faces)
        })
        .collect();
    for item in items {
        for name in named_cards(&item.card) {
            if !real.contains(&name.to_lowercase()) {
                problems.push(format!("{}: no card is named `{name}`", item.slug));
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn the_embedded_drafts_are_the_files_of_the_directory() {
    let embedded: Vec<(String, String)> = drafts::embedded()
        .iter()
        .map(|(slug, text)| ((*slug).to_owned(), (*text).to_owned()))
        .collect();
    let files: Vec<(String, String)> = slugs_in(&dir())
        .into_iter()
        .map(|slug| {
            let text = fs::read_to_string(dir().join(format!("{slug}.json"))).unwrap();
            (slug, text)
        })
        .collect();
    assert_eq!(
        embedded.len(),
        files.len(),
        "the build embeds {} drafts, the directory holds {}: build again",
        embedded.len(),
        files.len()
    );
    assert!(
        embedded == files,
        "an embedded draft differs from its file: build again"
    );
}

#[test]
fn every_draft_has_one_record_and_every_record_one_draft() {
    let (items, mut problems) = items();
    let drafts: BTreeSet<String> = slugs_in(&dir()).into_iter().collect();
    let records: BTreeSet<String> = slugs_in(&dir().join(FIXTURES)).into_iter().collect();
    problems.extend(
        records
            .difference(&drafts)
            .map(|slug| format!("{slug}: a record without a draft")),
    );
    let mut ids: BTreeMap<&str, &str> = BTreeMap::new();
    for item in items {
        if slug(&item.printed.name) != item.slug {
            problems.push(format!(
                "{}: not the slug of the card's name ({})",
                item.slug, item.printed.name
            ));
        }
        if item.card.oracle_id != item.printed.oracle_id {
            problems.push(format!(
                "{}: the draft is for oracle id {}, its record for {}",
                item.slug, item.card.oracle_id, item.printed.oracle_id
            ));
        }
        if let Some(other) = ids.insert(&item.printed.oracle_id, &item.slug) {
            problems.push(format!(
                "{}: {other} is a draft of the same card",
                item.slug
            ));
        }
        if !item.record.ends_with('\n') || item.record.ends_with("\n\n") {
            problems.push(format!(
                "{}: the record does not end in one newline",
                item.slug
            ));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// The meta of each draft, in the order of `items`.
fn metas(items: &[Item]) -> Vec<DraftMeta> {
    items
        .iter()
        .map(|item| {
            fs::read_to_string(
                dir()
                    .join(drafts::META_DIR)
                    .join(format!("{}.json", item.slug)),
            )
            .map_or_else(|_| DraftMeta::default(), |text| DraftMeta::parse(&text))
        })
        .collect()
}

/// The proof a draft carries: only a trusted Forge translation may carry one.
fn proof_of(meta: &DraftMeta) -> Option<&PartialProof> {
    (meta.source.as_deref() == Some("forge") && meta.oracle_matches)
        .then_some(meta.proof.as_ref())
        .flatten()
}

/// `problems` by slug; each draft's lines keep their order.
fn by_slug(mut problems: Vec<String>) -> String {
    problems.sort_by(|a, b| slug_of(a).cmp(slug_of(b)));
    problems.join("\n")
}

/// The slug a problem line opens with.
fn slug_of(problem: &str) -> &str {
    problem.split_once(':').map_or(problem, |(slug, _)| slug)
}

#[test]
fn every_draft_is_a_whole_card_in_canonical_form_that_fits_its_record() {
    let (items, mut problems) = items();
    let caps: Caps = mtg_engine::caps();
    let metas = metas(items);
    let pairs: Vec<DraftItem> = items
        .iter()
        .zip(&metas)
        .map(|(item, meta)| (&item.printed, &item.card, proof_of(meta)))
        .collect();
    let fits = misfits_proved(builtin::library().unwrap(), &caps, &pairs);
    let jobs: Vec<_> = items.iter().zip(&fits).zip(&pairs).collect();
    let shaped = par_map(&jobs, |&((item, fit), &(_, _, proof))| {
        shape_problems(item, fit.as_ref(), proof)
    });
    let mut hashes: BTreeMap<String, &str> = BTreeMap::new();
    for (item, (found, hash)) in items.iter().zip(shaped) {
        let slug = &item.slug;
        problems.extend(found);
        if let Some(other) = hashes.insert(hash, slug) {
            problems.push(format!("{slug}: the same read hash as {other}"));
        }
    }
    assert!(problems.is_empty(), "{}", by_slug(problems));
}

/// The problems of a draft's form, its fit and its read hash, and the read hash.
fn shape_problems(
    item: &Item,
    fit: Option<&Misfit>,
    proof: Option<&PartialProof>,
) -> (Vec<String>, String) {
    let mut problems = Vec::new();
    let slug = &item.slug;
    if item.text != canonical(&item.card) {
        problems.push(format!(
            "{slug}: not in canonical form (`cargo run -p mtg-cli -- promote --draft` writes it)"
        ));
    }
    if let Some(why) = unwhole(&item.card).filter(|_| proof.is_none()) {
        problems.push(format!("{slug}: {why}"));
    }
    match fit {
        None => {}
        Some(Misfit::Outranked) => problems.push(format!(
            "{slug}: the card runs without the draft (Verified, or a rules file it does not outrank): delete the draft and its record"
        )),
        Some(other) => problems.push(format!("{slug}: {}", other.reason())),
    }
    let hash = read_hash(&item.printed, &item.card);
    if hash.len() != 32 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        problems.push(format!("{slug}: read hash {hash} is not 32 hex characters"));
    }
    (problems, hash)
}

/// How many tests a walk over every draft is cut into, so that the runner spreads it over the cores: a test takes its
/// part as `#[values(0, 1, ..)] part: usize`.
pub const PARTS: usize = 24;

/// On the slow list, so `scripts/check.sh affected`, `release` and `all` run it. A draft is judged again only when
/// something its verdict hangs on changed (`common/kept.rs` of `mtg-cards`).
#[rstest::rstest]
fn the_checker_marks_every_draft_unchecked_and_completes_it_as_written(
    #[values(
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23
    )]
    part: usize,
) {
    assert!(part < PARTS);
    let (items, mut problems) = items();
    let library = builtin::library().unwrap();
    let names = names_of(items);
    let caps: Caps = mtg_engine::caps();
    let judge = Judge {
        library,
        names: &names,
        known: &mtg_cli::w2a_promote::w2a_known_names(library),
        caps: &caps,
        kept: Kept::of("drafts", include_str!("drafts.rs")),
        found: Known::new(&names),
        runs: digest(&[format!("{caps:?}")]),
    };
    let metas = metas(items);
    for (item, meta) in items.iter().zip(&metas).skip(part).step_by(PARTS) {
        problems.extend(checker_problems(item, meta, &judge));
    }
    assert!(problems.is_empty(), "{}", by_slug(problems));
}

/// What every draft is judged against: the library, the names a draft may name, the corpus and draft names a card must
/// name to join the corpus, and what the engine runs.
struct Judge<'a> {
    library: &'a Library,
    names: &'a BTreeSet<String>,
    known: &'a BTreeSet<String>,
    caps: &'a Caps,
    /// The verdicts of earlier runs.
    kept: Kept,
    /// `names`, found in the texts of a draft.
    found: Known<'a>,
    /// A digest of `caps`.
    runs: String,
}

/// What the checker finds with a draft, as it is kept between runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Finding {
    /// The word of the verdict.
    verdict: String,
    /// Whether a clause reads back as other text.
    differs: bool,
    /// Whether an ability is left that no clause stands for.
    strays: bool,
    /// The first problem of the rules.
    problem: Option<String>,
    /// Whether the checker completes the rules as they are written.
    as_written: bool,
}

/// What `check`, or `check_exact` for a draft judged as written, finds with the draft.
fn finding(item: &Item, exact: bool, judge: &Judge) -> Finding {
    let shown = serde_json::to_string(&item.printed).unwrap();
    let named = judge.found.found_in(&[&item.text, &shown]);
    let way = if exact { "exact" } else { "repaired" };
    let inputs = [way, &item.text, &shown, &named, &judge.runs];
    judge.kept.verdict(&item.slug, &inputs, || {
        let checker = if exact { check_exact } else { check };
        let report = checker(
            &item.text,
            &item.printed,
            judge.library,
            judge.names,
            judge.caps,
        );
        for name in report.rules.iter().flat_map(named_cards) {
            let name = name.to_lowercase();
            assert!(
                !judge.names.contains(&name) || named.lines().any(|line| line == name),
                "{}: `{name}` is not in the key of the verdict",
                item.slug
            );
        }
        Finding {
            verdict: report.verdict().word().to_owned(),
            differs: report
                .clauses
                .iter()
                .any(|clause| matches!(clause.state, ClauseState::Differs { .. })),
            strays: !report.strays.is_empty(),
            problem: report.problems.first().map(ToString::to_string),
            as_written: report.rules.as_ref() == Some(&item.card),
        }
    })
}

/// The problems the checker finds with a draft: a verdict other than `Unchecked` (or the one its proof, a matched
/// Forge translation or its `differs` mark allows), a clause that reads back as other text against its `differs` mark,
/// or rules it completes differently.
fn checker_problems(item: &Item, meta: &DraftMeta, judge: &Judge) -> Vec<String> {
    let mut problems = Vec::new();
    let slug = &item.slug;
    let proof = proof_of(meta);
    let trusted = meta.source.as_deref() == Some("forge") && meta.oracle_matches;
    // A Forge draft is judged as written, as `promote --draft` and the offer judge it: a repair would change it.
    let found = finding(item, meta.source.as_deref() == Some("forge"), judge);
    let differs = found.differs;
    // A draft that reads back as other text plays on, Unverified, once it is marked `differs`.
    if differs && !meta.differs {
        problems.push(format!(
            "{slug}: a clause reads back as other text, and the draft is not marked `differs`"
        ));
    }
    // An ability no clause is left for may carry the mark too: the checker calls the draft a mismatch for it.
    if meta.differs && !differs && !found.strays {
        problems.push(format!(
            "{slug}: marked `differs`, but every clause reads back: drop the mark"
        ));
    }
    let is = |verdict: Verdict| found.verdict == verdict.word();
    match () {
        // A proved partial draft is accepted as `Partial`; the proof carries it.
        () if is(Verdict::Accepted) && proof.is_some() => {}
        () if is(Verdict::Unchecked) => {}
        () if is(Verdict::Mismatch) && (trusted || meta.differs) => {}
        // A draft that names a card with neither a corpus file nor a draft cannot join the corpus.
        () if is(Verdict::Accepted)
            && mtg_cli::w2a_promote::w2a_names_outside(
                judge.library,
                &item.card,
                &item.printed,
                judge.known,
            ) => {}
        () if is(Verdict::Accepted) => problems.push(format!(
            "{slug}: the checker accepts it now: promote it as a corpus card and delete the draft"
        )),
        () => problems.push(format!(
            "{slug}: the checker finds it {}{}",
            found.verdict,
            found
                .problem
                .map_or(String::new(), |problem| format!(": {problem}"))
        )),
    }
    if !found.as_written {
        problems.push(format!("{slug}: the checker completes it differently"));
    }
    problems
}

/// The newest Oracle Cards file of `MTG_REAL_DATA_DIR`, `MTG_CACHE_DIR` or the `mtg-cli` cache; `None` where nothing
/// was fetched.
pub(crate) fn oracle_cards() -> Option<PathBuf> {
    let cache = std::env::var_os("MTG_REAL_DATA_DIR")
        .or_else(|| std::env::var_os("MTG_CACHE_DIR"))
        .map(PathBuf::from)
        .or_else(|| default_dir(|name| std::env::var_os(name)))?;
    w2a_oracle_cards(&Cache::new(cache)).ok()
}

/// The Oracle Cards file of [`oracle_cards`] with its cards, read once per process for the tests that read it.
fn oracle_printed() -> Option<&'static (PathBuf, Vec<PrintedCard>)> {
    static CARDS: OnceLock<Option<(PathBuf, Vec<PrintedCard>)>> = OnceLock::new();
    CARDS
        .get_or_init(|| {
            let file = oracle_cards()?;
            let reader = BufReader::new(flate2::read::GzDecoder::new(BufReader::new(
                fs::File::open(&file).unwrap(),
            )));
            let cards = cards_jsonl(reader)
                .filter_map(Result::ok)
                .map(|record| printed_card(&record))
                .collect();
            Some((file, cards))
        })
        .as_ref()
}

/// Runs on the Oracle Cards file of the cache and says so when there is none; with `MTG_UPDATE_FIXTURES=1` it rewrites
/// each record that differs, and the draft's fingerprints when its faces are the card's.
#[test]
fn every_record_equals_the_cached_oracle_card() {
    let Some((file, cards)) = oracle_printed() else {
        eprintln!(
            "skipped: no Oracle Cards file; set MTG_REAL_DATA_DIR or run `mtg-cli fetch scryfall`"
        );
        return;
    };
    let (items, mut problems) = items();
    let wanted: BTreeSet<&str> = items.iter().map(|i| i.printed.oracle_id.as_str()).collect();
    let real: BTreeMap<&str, &PrintedCard> = cards
        .iter()
        .filter(|card| wanted.contains(card.oracle_id.as_str()))
        .map(|card| (card.oracle_id.as_str(), card))
        .collect();
    let mut differing = Vec::new();
    for item in items {
        match real.get(item.printed.oracle_id.as_str()) {
            None => problems.push(format!("{}: not in {}", item.slug, file.display())),
            Some(real) if **real != item.printed => differing.push((item, *real)),
            Some(_) => {}
        }
    }
    if std::env::var("MTG_UPDATE_FIXTURES").is_ok_and(|value| value == "1") {
        problems.extend(rewrite_records(file, &differing));
    } else {
        problems.extend(differing.iter().map(|(item, _)| {
            format!(
                "{}: the record differs from {}: `MTG_UPDATE_FIXTURES=1 cargo test -p mtg-cli --test it \
                 drafts::every_record` rewrites it",
                item.slug,
                file.display()
            )
        }));
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// Writes the record of `file` for each draft of `differing`, and the draft written for that record's text; a draft
/// whose faces are no longer the card's keeps its file and is named.
fn rewrite_records(file: &Path, differing: &[(&Item, &PrintedCard)]) -> Vec<String> {
    let wanted: BTreeSet<String> = differing
        .iter()
        .map(|(item, _)| item.printed.oracle_id.clone())
        .collect();
    let records = w2a_records(file, &wanted).unwrap();
    let mut problems = Vec::new();
    for (item, real) in differing {
        let Some(card) = refreshed(&item.card, real) else {
            problems.push(format!(
                "{}: the faces of the card changed in {}: draft it again",
                item.slug,
                file.display()
            ));
            continue;
        };
        let record = &records[&item.printed.oracle_id];
        fs::write(
            dir().join(FIXTURES).join(format!("{}.json", item.slug)),
            record,
        )
        .unwrap();
        fs::write(dir().join(format!("{}.json", item.slug)), canonical(&card)).unwrap();
    }
    eprintln!(
        "{} draft records rewritten from {}",
        differing.len() - problems.len(),
        file.display()
    );
    problems
}

/// `draft` with the fingerprints of `printed`'s text, when its faces are `printed`'s by name; `None` otherwise.
fn refreshed(draft: &Card, printed: &PrintedCard) -> Option<Card> {
    let same_faces = draft.faces.len() == printed.faces.len()
        && draft
            .faces
            .iter()
            .zip(&printed.faces)
            .all(|(face, shown)| face.name == shown.name);
    same_faces.then(|| {
        let mut card = draft.clone();
        for (face, shown) in card.faces.iter_mut().zip(&printed.faces) {
            face.oracle_fingerprint = oracle_fingerprint(&shown.oracle_text);
        }
        card
    })
}

#[rstest::rstest]
#[case::a_new_wording("Opt", "Scry 1. Then draw a card.", true)]
#[case::a_renamed_face("Opt Prime", "Scry 1. Draw a card.", false)]
fn a_rewritten_draft_is_written_for_the_new_text_unless_its_faces_changed(
    #[case] name: &str,
    #[case] text: &str,
    #[case] refreshes: bool,
) {
    let draft: Card = serde_json::from_str(
        r#"{"oracle_id":"o","name":"Opt","impl_status":"Full",
            "faces":[{"name":"Opt","oracle_fingerprint":"old","abilities":[{"Spell":{"effects":[{"Draw":{}}]}}]}]}"#,
    )
    .unwrap();
    let printed = PrintedCard {
        oracle_id: "o".into(),
        name: name.into(),
        faces: vec![mtg_cards::support::PrintedFace {
            name: name.into(),
            oracle_text: text.into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let card = refreshed(&draft, &printed);
    assert_eq!(card.is_some(), refreshes, "{card:?}");
    if let Some(card) = card {
        assert_eq!(card.faces[0].oracle_fingerprint, oracle_fingerprint(text));
        assert_eq!(card.faces[0].abilities, draft.faces[0].abilities);
    }
}

#[test]
fn a_committed_partial_draft_reaches_the_build_with_its_proof_and_without_it_is_left_out() {
    let (items, _) = items();
    let library = builtin::library().unwrap();
    let caps: Caps = mtg_engine::caps();
    let (item, meta_text) = items
        .iter()
        .find_map(|item| {
            let text = fs::read_to_string(
                dir()
                    .join(drafts::META_DIR)
                    .join(format!("{}.json", item.slug)),
            )
            .ok()?;
            DraftMeta::parse(&text).proof.map(|_| (item, text))
        })
        .expect("a committed partial draft");
    let cards = [item.printed.clone()];
    let files = [(item.slug.as_str(), item.text.as_str())];

    let (put, counts) = drafts::fitting(
        &files,
        &[(item.slug.as_str(), &meta_text)],
        library,
        &caps,
        &cards,
    );

    assert!(counts.invalid.is_empty(), "{:?}", counts.invalid);
    assert_eq!(put.len(), 1);
    assert_eq!(put[0].source, "forge");
    assert!(put[0].proof.is_some());

    let stripped = meta_text.replace("\"proof\"", "\"unproved\"");
    let (put, counts) = drafts::fitting(
        &files,
        &[(item.slug.as_str(), &stripped)],
        library,
        &caps,
        &cards,
    );

    assert!(put.is_empty() && counts.invalid.len() == 1, "{counts:?}");
}
