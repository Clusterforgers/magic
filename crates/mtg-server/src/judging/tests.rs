//! Goal: judging takes at most its share of the cores and does each card once; the drafts waiting for a read are
//! judged by one run however many ask, a list shows what is judged and counts the rest, what one server read back
//! another of the same build never reads again, and a changed draft or compiled row reads back one card and a verdict
//! none.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use mtg_cards::builtin;
use mtg_cards::card::Card;
use mtg_cards::support::read_hash;
use mtg_db::{DraftKey, ImplStatus, NewDraft, NewRules, SOURCE_SWEEP, Verdict};
use mtg_import::scryfall::cards;
use sqlx::PgPool;

use super::*;
use crate::cards::tests::BuildGate;

/// The cards that wait for a read; the server of these tests has no rules files.
const DRAFTED: [&str; 4] = ["Counterspell", "Explore", "Giant Growth", "Opt"];

/// The corpus rules of `name`.
fn rules_of(name: &str) -> Card {
    builtin::library()
        .unwrap()
        .card_by_name(name)
        .unwrap()
        .clone()
}

/// Stores a draft of `name` that says what the corpus rules of `other` say as its current one; its key.
async fn draft(db: &Database, name: &str, other: &str) -> DraftKey {
    let mut rules = rules_of(name);
    for (face, says) in rules.faces.iter_mut().zip(rules_of(other).faces) {
        face.abilities = says.abilities;
    }
    let id = OracleId(rules.oracle_id.clone());
    let stored = db.cards().get(&id).await.unwrap().unwrap();
    let key = DraftKey {
        oracle_id: id,
        read_hash: read_hash(&printed_card(&stored), &rules),
    };
    let row = NewDraft {
        oracle_id: key.oracle_id.clone(),
        read_hash: key.read_hash.clone(),
        rules: serde_json::to_value(&rules).unwrap(),
        source: SOURCE_SWEEP.to_owned(),
        oracle_matches: false,
        differs: name != other,
        proof: None,
    };
    db.drafts().insert(&[row]).await.unwrap();
    key
}

/// Both schemas, the corpus and a draft of each of [`DRAFTED`].
async fn seeded(pool: &PgPool) -> (Database, Vec<DraftKey>) {
    crate::migrate(pool).await.unwrap();
    let db = Database::from_pool(pool.clone());
    db.migrate().await.unwrap();
    let corpus = mtg_testkit::corpus::scryfall_array().unwrap();
    let imported = db.importer().import_cards(cards(corpus.as_bytes())).await;
    imported.unwrap();
    let mut keys = Vec::new();
    for name in DRAFTED {
        keys.push(draft(&db, name, name).await);
    }
    (db, keys)
}

/// A server's source over `pool` that shares nothing with another one.
fn source(pool: &PgPool) -> CardSource {
    CardSource::new(pool.clone())
        .with_rules(Library::default())
        .with_caps(mtg_cards::Caps::everything())
}

/// The names of the cards a list gets once all are judged.
async fn names(source: &CardSource) -> Vec<String> {
    source.waiting_reads().warm(source).await.unwrap();
    let served = source.waiting_reads().served(source).await.unwrap();
    assert_eq!((served.judging, served.judging_marked), (0, 0));
    let mut names: Vec<String> = served.cards.iter().map(|card| card.name.clone()).collect();
    names.sort();
    names
}

/// How many cards the libraries of `source` read back.
async fn read(source: &CardSource) -> usize {
    source.rules().await.unwrap().library().read_backs().read()
}

#[test]
fn judging_does_each_item_once_on_its_share_of_the_cores() {
    let items: Vec<AtomicUsize> = (0..200).map(|_| AtomicUsize::new(0)).collect();
    let (now, most) = (AtomicUsize::new(0), AtomicUsize::new(0));
    let never = AtomicBool::new(false);
    std::thread::scope(|scope| {
        for part in items.chunks(50) {
            let (now, most, never) = (&now, &most, &never);
            scope.spawn(move || {
                on_judging_cores(part, never, |item| {
                    most.fetch_max(now.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
                    std::thread::yield_now();
                    item.fetch_add(1, Ordering::SeqCst);
                    now.fetch_sub(1, Ordering::SeqCst);
                });
            });
        }
    });
    assert!(items.iter().all(|item| item.load(Ordering::SeqCst) == 1));
    let all = std::thread::available_parallelism().unwrap().get();
    assert!(most.load(Ordering::SeqCst) <= (all / 4).max(1));
}

#[test]
fn a_run_that_is_over_judges_no_further_card() {
    let (done, over) = (AtomicUsize::new(0), AtomicBool::new(false));
    on_judging_cores(&[(); 500], &over, |()| {
        done.fetch_add(1, Ordering::SeqCst);
        over.store(true, Ordering::SeqCst);
    });
    assert!(done.load(Ordering::SeqCst) <= cores());
}

/// Whether opened again, or with rules and a text that change in turn, a sheet is the one written anew.
#[test]
fn a_sheet_kept_is_the_one_written_anew_and_the_oldest_goes() {
    let sheets = Sheets::default();
    let corpus = mtg_testkit::corpus::scryfall_array().unwrap();
    let printed: Vec<PrintedCard> = cards(corpus.as_bytes())
        .map(Result::unwrap)
        .filter(|record| ["Opt", "Explore"].contains(&record.name.as_str()))
        .map(|record| mtg_testkit::corpus::printed_card(&record))
        .collect();
    assert_eq!(printed.len(), 2);
    let rules = [rules_of("Opt"), rules_of("Explore")];
    for _ in 0..2 {
        for (rules, printed) in rules
            .iter()
            .flat_map(|r| printed.iter().map(move |p| (r, p)))
        {
            assert_eq!(*sheets.of(rules, printed), sheet(rules, printed));
        }
    }
    assert_eq!(sheets.written(), 4);
    for n in 0..MOST_SHEETS {
        let mut other = printed[0].clone();
        other.name = format!("Opt {n}");
        sheets.of(&rules[0], &other);
    }
    assert_eq!(sheets.kept().len(), MOST_SHEETS);
}

#[sqlx::test(migrations = false)]
async fn a_list_shows_what_is_judged_and_counts_the_rest_of_one_run(pool: PgPool) {
    seeded(&pool).await;
    let gate = Arc::new(BuildGate::default());
    let source = source(&pool).with_draft_gate("Explore", gate.clone());
    let reads = source.waiting_reads();
    // However long the others take, the list comes after a moment and never holds the one that is not judged.
    let (one, other) = tokio::join!(reads.served(&source), reads.served(&source));
    let (one, other) = (one.unwrap(), other.unwrap());
    for served in [&one, &other] {
        assert!(served.judging >= 1, "{served:?}");
        assert!(served.cards.iter().all(|card| card.name != "Explore"));
        assert_eq!(served.cards.len() + served.judging as usize, DRAFTED.len());
    }
    gate.open();
    assert_eq!(names(&source).await, DRAFTED);
    assert_eq!(source.waiting_reads().runs(), 1);
}

#[sqlx::test(migrations = false)]
async fn what_one_server_read_back_the_next_one_finds(pool: PgPool) {
    seeded(&pool).await;
    let first = source(&pool);
    assert_eq!(names(&first).await, DRAFTED);
    assert_eq!(read(&first).await, DRAFTED.len());
    let next = source(&pool);
    assert_eq!(names(&next).await, DRAFTED);
    next.precon_index().await.unwrap();
    assert_eq!(read(&next).await, 0);
}

#[sqlx::test(migrations = false)]
async fn a_change_reads_back_the_card_it_changed(pool: PgPool) {
    let (db, keys) = seeded(&pool).await;
    let source = source(&pool);
    assert_eq!(names(&source).await, DRAFTED);
    let before = read(&source).await;

    // A verdict changes what a draft counts for, not what it reads back as.
    let judged = db
        .reads()
        .append(None, &keys[0], Verdict::Wrong, Some("it draws"))
        .await;
    assert!(judged.unwrap().is_some());
    assert_eq!(names(&source).await, DRAFTED[1..]);
    assert_eq!(read(&source).await, before);

    draft(&db, "Opt", "Counterspell").await;
    assert_eq!(names(&source).await, DRAFTED[1..]);
    assert_eq!(read(&source).await, before + 1);

    let duress = rules_of("Duress");
    db.card_rules()
        .put(&[NewRules {
            oracle_id: OracleId(duress.oracle_id.clone()),
            rules: serde_json::to_value(&duress).unwrap(),
            status: ImplStatus::Full,
            fingerprint: "0".repeat(32),
            compiler_version: "test".into(),
        }])
        .await
        .unwrap();
    assert_eq!(names(&source).await, DRAFTED[1..]);
    let rules = source.rules().await.unwrap();
    assert!(rules.library().card(&duress.oracle_id).is_some());
    assert_eq!(read(&source).await, before + 1);
}
