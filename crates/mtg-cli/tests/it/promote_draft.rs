//! Goal: `promote --draft` turns a proposal the checker marks `Unchecked` into a draft (`drafts/<slug>.json` in canonical
//! form and the card's record from the cache) once the smoke gate passes, promotes an accepted one to the corpus as without
//! the switch and removes the draft of that card, keeps the first of several drafts of a card, writes nothing in a dry run,
//! without the switch an `Unchecked` proposal stays rejected, and a whole draft outranks a `Partial` or `Manual` rules
//! file but never a `Verified` one.

#![allow(clippy::unwrap_used)]

use crate::common;

use std::fs;
use std::path::{Path, PathBuf};

use mtg_cards::ability::Ability;
use mtg_cards::card::{Card, ImplStatus, Span};
use mtg_cards::load::{Library, Source, canonical};
use mtg_cards::proposal::Verdict;
use mtg_cli::args::PromoteArgs;
use mtg_cli::cache::Cache;
use mtg_cli::ingest::{IngestOptions, ingest};
use mtg_cli::w2a_promote::{W2aPromoted, W2aSkip, w2a_promote_against};
use mtg_db::Database;
use sqlx::PgPool;

use common::{fixture, gzip, progress, put_scryfall};

const PYRE: &str = "cathartic_pyre";
const CATAPULT: &str = "acorn_catapult";
const RESERVOIR: &str = "aetherflux_reservoir";

fn crate_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

fn cards_dir() -> PathBuf {
    crate_dir().join("../mtg-cards")
}

/// The record of a card: the real Oracle Cards object of this crate's fixtures or of the corpus.
fn record(slug: &str) -> String {
    let own = crate_dir().join(format!("tests/fixtures/draft/{slug}.json"));
    let path = if own.is_file() {
        own
    } else {
        cards_dir().join(format!("tests/fixtures/corpus/{slug}.json"))
    };
    fs::read_to_string(path).unwrap()
}

/// A stored proposal of the sweeps' fixtures.
fn stored_proposal(slug: &str) -> String {
    let dir = cards_dir().join("tests/fixtures/proposals/r2ca");
    fs::read_to_string(dir.join(format!("{slug}.json"))).unwrap()
}

async fn loaded(pool: PgPool, dir: &Path) -> (Database, Cache) {
    let cache = Cache::new(dir.join("cache"));
    let records: Vec<String> = [PYRE, CATAPULT, RESERVOIR].map(record).to_vec();
    let body = format!("[{}]", records.join(","));
    put_scryfall(
        &cache,
        "oracle_cards",
        "oracle-cards-draft.json.gz",
        &gzip(body.as_bytes()),
    );
    put_scryfall(
        &cache,
        "rulings",
        "rulings-draft.json",
        &fixture("scryfall_rulings.json"),
    );
    let db = Database::from_pool(pool);
    let (progress, _) = progress();
    let options = IngestOptions {
        force: false,
        batch_size: 500,
    };
    ingest(&cache, &db, &options, &progress).await.unwrap();
    (db, cache)
}

/// The two directories a run writes to, below `dir`.
fn dirs(dir: &Path) -> (PathBuf, PathBuf) {
    let out = dir.join("crate");
    fs::create_dir_all(out.join("cards")).unwrap();
    fs::create_dir_all(out.join("tests/fixtures/corpus")).unwrap();
    (out, dir.join("drafts"))
}

fn proposal(dir: &Path, folder: &str, slug: &str, text: &str) -> PathBuf {
    let path = dir
        .join("proposals")
        .join(folder)
        .join(format!("{slug}.json"));
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, text).unwrap();
    path
}

/// What a run is asked: the switches and the files.
#[allow(clippy::struct_excessive_bools)] // one field per switch of `promote`
struct Run {
    draft: bool,
    dry: bool,
    no_smoke: bool,
    origin: Option<String>,
    differs: bool,
    files: Vec<PathBuf>,
}

async fn promote(
    (db, cache): &(Database, Cache),
    (out, drafts): &(PathBuf, PathBuf),
    run: Run,
) -> W2aPromoted {
    let args = PromoteArgs {
        dry_run: run.dry,
        partial: false,
        out: Some(out.clone()),
        draft: run.draft,
        no_smoke: run.no_smoke,
        drafts: run.draft.then(|| drafts.clone()),
        source: run.origin,
        differs: run.differs,
        files: run.files,
    };
    w2a_promote_against(db, cache, &args, &Library::default())
        .await
        .unwrap()
}

fn drafting(files: Vec<PathBuf>) -> Run {
    Run {
        draft: true,
        dry: false,
        no_smoke: false,
        origin: None,
        differs: false,
        files,
    }
}

fn outcomes(promoted: &W2aPromoted) -> Vec<(String, Option<W2aSkip>)> {
    promoted
        .decisions
        .iter()
        .map(|d| (d.card.clone(), d.outcome.as_ref().err().copied()))
        .collect()
}

#[sqlx::test]
async fn an_unchecked_whole_card_becomes_a_draft_with_its_record(pool: PgPool) {
    let dir = tempfile::tempdir().unwrap();
    let stored = loaded(pool, dir.path()).await;
    let places = dirs(dir.path());
    let file = proposal(dir.path(), "a", PYRE, &pyre());

    let promoted = promote(&stored, &places, drafting(vec![file])).await;

    assert_eq!(outcomes(&promoted), [("Cathartic Pyre".to_owned(), None)]);
    assert_eq!(promoted.written, [places.1.join("cathartic_pyre.json")]);
    let text = fs::read_to_string(places.1.join("cathartic_pyre.json")).unwrap();
    let card: Card = serde_json::from_str(&text).unwrap();
    assert_eq!(text, canonical(&card));
    assert_eq!(
        fs::read_to_string(places.1.join("fixtures/cathartic_pyre.json")).unwrap(),
        record(PYRE)
    );
    assert!(
        fs::read_dir(places.0.join("cards"))
            .unwrap()
            .next()
            .is_none(),
        "a draft is no corpus card"
    );
    let rendered = promoted.render();
    assert!(
        rendered.contains("drafted Cathartic Pyre: drafts/cathartic_pyre.json"),
        "{rendered}"
    );
    assert!(
        rendered.ends_with("0 promoted, 1 drafted, 0 skipped"),
        "{rendered}"
    );
}

#[sqlx::test]
async fn without_the_switch_an_unchecked_proposal_stays_rejected(pool: PgPool) {
    let dir = tempfile::tempdir().unwrap();
    let stored = loaded(pool, dir.path()).await;
    let places = dirs(dir.path());
    let file = proposal(dir.path(), "a", PYRE, &pyre());
    let run = Run {
        draft: false,
        ..drafting(vec![file])
    };

    let promoted = promote(&stored, &places, run).await;

    assert_eq!(
        outcomes(&promoted),
        [(
            "Cathartic Pyre".to_owned(),
            Some(W2aSkip::Rejected(Verdict::Unchecked))
        )]
    );
    assert!(!places.1.exists());
}

#[sqlx::test]
async fn a_dry_run_writes_nothing_and_no_smoke_skips_the_gate(pool: PgPool) {
    let dir = tempfile::tempdir().unwrap();
    let stored = loaded(pool, dir.path()).await;
    let places = dirs(dir.path());
    let file = proposal(dir.path(), "a", PYRE, &pyre());
    let run = Run {
        dry: true,
        no_smoke: true,
        ..drafting(vec![file])
    };

    let promoted = promote(&stored, &places, run).await;

    assert_eq!(outcomes(&promoted), [("Cathartic Pyre".to_owned(), None)]);
    assert!(promoted.written.is_empty() && !places.1.exists());
    assert!(
        promoted
            .render()
            .starts_with("would draft Cathartic Pyre: drafts/cathartic_pyre.json"),
        "{}",
        promoted.render()
    );
}

#[sqlx::test]
async fn of_several_drafts_of_a_card_the_first_stays_and_an_accepted_one_wins(pool: PgPool) {
    let dir = tempfile::tempdir().unwrap();
    let stored = loaded(pool, dir.path()).await;
    let places = dirs(dir.path());
    let d = dir.path();
    // A draft of the reservoir from an earlier run: the corpus card replaces it.
    fs::create_dir_all(places.1.join("fixtures")).unwrap();
    fs::write(places.1.join("aetherflux_reservoir.json"), "{}").unwrap();
    fs::write(places.1.join("fixtures/aetherflux_reservoir.json"), "{}").unwrap();
    let files = vec![
        proposal(d, "a", PYRE, &pyre()),
        proposal(d, "b", PYRE, &pyre()),
        proposal(d, "a", CATAPULT, &stored_proposal(CATAPULT)),
        proposal(d, "a", RESERVOIR, &stored_proposal(RESERVOIR)),
        proposal(d, "b", RESERVOIR, "not json"),
    ];

    let promoted = promote(&stored, &places, drafting(files)).await;

    assert_eq!(
        outcomes(&promoted),
        [
            ("Cathartic Pyre".to_owned(), None),
            ("Cathartic Pyre".to_owned(), Some(W2aSkip::Repeated)),
            ("Acorn Catapult".to_owned(), None),
            ("Aetherflux Reservoir".to_owned(), None),
            ("Aetherflux Reservoir".to_owned(), Some(W2aSkip::Repeated)),
        ]
    );
    assert!(places.0.join("cards/aetherflux_reservoir.json").is_file());
    assert!(!places.1.join("aetherflux_reservoir.json").exists());
    assert!(!places.1.join("fixtures/aetherflux_reservoir.json").exists());
    assert_eq!(promoted.superseded, ["aetherflux_reservoir"]);
    let rendered = promoted.render();
    assert!(
        rendered.ends_with("1 promoted, 2 drafted, 2 skipped: 2 an earlier file promotes it"),
        "{rendered}"
    );
}

/// The Pyre proposal with "up to two" cards, which the checker judges `Unchecked`.
fn pyre() -> String {
    let text = stored_proposal(PYRE).replace("\"count\":2,", "\"count\":2,\"optional\":true,");
    assert_ne!(text, stored_proposal(PYRE));
    text
}

/// The Reservoir proposal with a wrong target, which the checker judges `Mismatch`.
fn mismatching_reservoir() -> String {
    let text =
        stored_proposal(RESERVOIR).replace("\"AnyTarget\"", r#"{"Object":[{"Type":"Creature"}]}"#);
    assert_ne!(text, stored_proposal(RESERVOIR));
    text
}

/// Writes `meta/<slug>.json` beside the proposal at `file`.
fn meta(file: &Path, text: &str) {
    let path = file
        .parent()
        .unwrap()
        .join("meta")
        .join(file.file_name().unwrap());
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// A Forge run: the proposal text, its meta (if any) and the `--source` flag.
type ForgeCase = (
    &'static str,
    Option<&'static str>,
    Option<&'static str>,
    bool,
    bool,
);

/// What each case drafts: whether it becomes a draft (a Mismatch never does, since its rules read back as other text), and whether the meta file records Forge as the source.
const FORGE_CASES: &[(&str, ForgeCase)] = &[
    (
        "mismatch with a matching Oracle text",
        (
            "mismatch",
            Some(r#"{"source":"forge","oracle_matches":true}"#),
            None,
            false,
            false,
        ),
    ),
    (
        "mismatch from the flag and a matching text",
        (
            "mismatch",
            Some(r#"{"oracle_matches":true}"#),
            Some("forge"),
            false,
            false,
        ),
    ),
    (
        "mismatch with a text that did not match",
        (
            "mismatch",
            Some(r#"{"source":"forge"}"#),
            None,
            false,
            false,
        ),
    ),
    (
        "mismatch with no meta",
        ("mismatch", None, Some("forge"), false, false),
    ),
    (
        "mismatch from a sweep",
        (
            "mismatch",
            Some(r#"{"source":"sweep","oracle_matches":true}"#),
            None,
            false,
            false,
        ),
    ),
    (
        "unchecked from Forge, not matched",
        ("unchecked", Some(r#"{"source":"forge"}"#), None, true, true),
    ),
    (
        "unchecked with no meta",
        ("unchecked", None, None, true, false),
    ),
    (
        "unchecked from Forge, with a gap",
        (
            "unchecked",
            Some(r#"{"source":"forge","oracle_matches":true,"gaps":["effect:RollDice"]}"#),
            None,
            false,
            false,
        ),
    ),
    (
        "mismatch from Forge with a matching text, with a gap",
        (
            "mismatch",
            Some(
                r#"{"source":"forge","oracle_matches":true,"gaps":["key:Trigger.NoResolvingCheck"]}"#,
            ),
            None,
            false,
            false,
        ),
    ),
];

#[sqlx::test]
async fn a_mismatch_is_never_drafted_and_only_an_unchecked_translation_may_pass(pool: PgPool) {
    let dir = tempfile::tempdir().unwrap();
    let stored = loaded(pool, dir.path()).await;
    for (name, (kind, meta_text, flag, drafted, forge)) in FORGE_CASES {
        let places = dirs(dir.path());
        let (slug, text) = if *kind == "mismatch" {
            (RESERVOIR, mismatching_reservoir())
        } else {
            (PYRE, pyre())
        };
        let file = proposal(dir.path(), "forge", slug, &text);
        let _ = fs::remove_dir_all(file.parent().unwrap().join("meta"));
        if let Some(meta_text) = meta_text {
            meta(&file, meta_text);
        }
        let _ = fs::remove_dir_all(&places.1);
        let run = Run {
            origin: flag.map(str::to_owned),
            ..drafting(vec![file])
        };

        let promoted = promote(&stored, &places, run).await;

        let outcome = &promoted.decisions[0].outcome;
        assert_eq!(outcome.is_ok(), *drafted, "{name}: {outcome:?}");
        if *drafted {
            let meta_file = places.1.join(format!("meta/{slug}.json"));
            assert_eq!(meta_file.is_file(), *forge, "{name}");
            if *forge {
                let written: serde_json::Value =
                    serde_json::from_str(&fs::read_to_string(meta_file).unwrap()).unwrap();
                assert_eq!(written["source"], "forge", "{name}");
            }
        }
    }
}

/// What `--differs` makes of a whole proposal whose clause reads back as other text: its meta, and whether it is drafted.
const DIFFERS_CASES: &[(&str, &str, bool)] = &[
    (
        "Forge with a matching text",
        r#"{"source":"forge","oracle_matches":true}"#,
        true,
    ),
    ("Forge, not matched", r#"{"source":"forge"}"#, false),
    (
        "a sweep",
        r#"{"source":"sweep","oracle_matches":true}"#,
        false,
    ),
];

#[sqlx::test]
async fn with_differs_a_matched_forge_translation_that_reads_back_as_other_text_is_a_draft_marked_differs(
    pool: PgPool,
) {
    let dir = tempfile::tempdir().unwrap();
    let stored = loaded(pool, dir.path()).await;
    for (name, meta_text, drafted) in DIFFERS_CASES {
        let places = dirs(dir.path());
        let file = proposal(dir.path(), "forge", RESERVOIR, &mismatching_reservoir());
        meta(&file, meta_text);
        let _ = fs::remove_dir_all(&places.1);
        let run = Run {
            differs: true,
            ..drafting(vec![file])
        };

        let promoted = promote(&stored, &places, run).await;

        let outcome = &promoted.decisions[0].outcome;
        assert_eq!(outcome.is_ok(), *drafted, "{name}: {outcome:?}");
        if *drafted {
            let meta_file = places.1.join(format!("meta/{RESERVOIR}.json"));
            let written: serde_json::Value =
                serde_json::from_str(&fs::read_to_string(meta_file).unwrap()).unwrap();
            assert_eq!(written["source"], "forge", "{name}");
            assert_eq!(written["differs"], true, "{name}");
        }
    }
}

#[sqlx::test]
async fn a_sweep_proposal_with_a_gap_is_skipped_as_gapped_and_never_drafted(pool: PgPool) {
    let dir = tempfile::tempdir().unwrap();
    let stored = loaded(pool, dir.path()).await;
    let places = dirs(dir.path());
    let file = proposal(dir.path(), "forge", PYRE, &pyre());
    meta(&file, r#"{"source":"sweep","gaps":["effect:MakeCard"]}"#);

    let promoted = promote(&stored, &places, drafting(vec![file])).await;

    assert_eq!(
        outcomes(&promoted),
        [("Cathartic Pyre".to_owned(), Some(W2aSkip::Gapped))]
    );
    assert_eq!(promoted.written.len(), 0);
}

#[sqlx::test]
async fn a_forge_translation_with_a_gap_is_drafted_only_through_the_proof_and_refused_by_name(
    pool: PgPool,
) {
    let dir = tempfile::tempdir().unwrap();
    let stored = loaded(pool, dir.path()).await;
    let places = dirs(dir.path());
    let file = proposal(dir.path(), "forge", PYRE, &pyre());
    meta(&file, r#"{"source":"forge","gaps":["effect:MakeCard"]}"#);

    let promoted = promote(&stored, &places, drafting(vec![file])).await;

    assert_eq!(
        outcomes(&promoted),
        [(
            "Cathartic Pyre".to_owned(),
            Some(W2aSkip::Unproved("OracleDiffers"))
        )]
    );
    assert!(
        promoted.render().contains("(OracleDiffers; UncoveredLine")
            && promoted.render().contains("1 not proved: OracleDiffers"),
        "{}",
        promoted.render()
    );
    assert_eq!(promoted.written.len(), 0);
}

/// The library of a run whose rules file of the pyre is `drafted` changed by `shape`.
fn pyre_file(drafted: &Card, shape: &str) -> Library {
    let mut card = drafted.clone();
    match shape {
        "verified" => {}
        "partial" => {
            let record: serde_json::Value = serde_json::from_str(&record(PYRE)).unwrap();
            let text = record["oracle_text"].as_str().unwrap();
            let at = text.find("• Discard").unwrap();
            card.impl_status = ImplStatus::Partial;
            card.faces[0].abilities.push(Ability::Manual {
                reason: "left to the table".into(),
                span: Span {
                    start: u32::try_from(text[..at].chars().count()).unwrap(),
                    end: u32::try_from(text.chars().count()).unwrap(),
                },
            });
        }
        _ => {
            card.impl_status = ImplStatus::Manual;
            card.faces[0].abilities.clear();
        }
    }
    let source = Source {
        path: format!("cards/{PYRE}.json"),
        text: canonical(&card),
    };
    Library::from_sources(&[source]).unwrap()
}

#[sqlx::test]
async fn a_whole_draft_outranks_a_partial_or_manual_rules_file_and_never_a_verified_one(
    pool: PgPool,
) {
    let dir = tempfile::tempdir().unwrap();
    let stored = loaded(pool, dir.path()).await;
    let places = dirs(dir.path());
    let file = proposal(dir.path(), "a", PYRE, &pyre());
    promote(&stored, &places, drafting(vec![file.clone()])).await;
    let drafted: Card =
        serde_json::from_str(&fs::read_to_string(places.1.join("cathartic_pyre.json")).unwrap())
            .unwrap();
    fs::remove_dir_all(&places.1).unwrap();

    for (shape, expected) in [
        ("verified", Some(W2aSkip::CorpusFile)),
        ("partial", None),
        ("manual", None),
    ] {
        let args = PromoteArgs {
            dry_run: true,
            partial: false,
            out: Some(places.0.clone()),
            draft: true,
            no_smoke: false,
            drafts: Some(places.1.clone()),
            source: None,
            differs: false,
            files: vec![file.clone()],
        };
        let library = pyre_file(&drafted, shape);
        let promoted = w2a_promote_against(&stored.0, &stored.1, &args, &library)
            .await
            .unwrap();
        assert_eq!(
            outcomes(&promoted),
            [("Cathartic Pyre".to_owned(), expected)],
            "{shape}"
        );
    }
}
