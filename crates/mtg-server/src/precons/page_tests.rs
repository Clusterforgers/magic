//! Goal: a precon's page is built once per state of the card data and kept for the whole process: a repeat request and one from a thread that never served a request judge and word nothing and answer the same bytes as a fresh build, two requests at once share one build, a verdict, a compiled rules row and a precon each build it again, and under new rules a page takes the codes of the held index of the same precons at once while the list waits for the new index.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;
use std::time::{Duration, Instant};

use mtg_cards::builtin;

use mtg_db::{ImplStatus, NewRules, Verdict};
use mtg_import::ids::OracleId;
use mtg_import::mtgjson::PreconDeck;
use serde_json::value::RawValue;
use sqlx::PgPool;
use tokio::sync::Notify;

use super::index_tests::{deck, seeded, within};
use super::*;
use crate::api::ApiError;
use crate::cards::tests::BuildGate;
use crate::precon_api::page_of;

/// The code of the precon named `name`.
async fn code_of(source: &CardSource, name: &str) -> String {
    let index = within(source.precon_index()).await.unwrap();
    index
        .items()
        .find(|item| item.name == name)
        .unwrap()
        .code
        .clone()
}

/// The page of `code` as the endpoint answers it.
async fn page(source: &CardSource, code: &str) -> Page {
    within(source.precon_page(code, |id, named, rules| page_of(source, id, named, rules)))
        .await
        .unwrap()
        .unwrap()
}

/// How many pages `source` built.
fn built(source: &CardSource) -> usize {
    source.precon_cache().pages_built()
}

/// The page of `code` built afresh, kept nowhere.
async fn fresh(source: &CardSource, code: &str) -> String {
    let index = within(source.precon_index()).await.unwrap();
    let rules = source.rules().await.unwrap();
    let found = index.find(code).unwrap();
    page_of(source, found.id, found.item.code.clone(), rules)
        .await
        .unwrap()
        .get()
        .to_owned()
}

#[sqlx::test(migrations = false)]
async fn a_page_is_built_once_and_every_thread_finds_it(pool: PgPool) {
    let (source, _) = seeded(pool).await;
    let code = code_of(&source, "Explorers").await;
    let first = page(&source, &code).await;
    assert_eq!(built(&source), 1);
    assert_eq!(first.get(), fresh(&source, &code).await);

    let again = page(&source, &code).await;
    assert!(Arc::ptr_eq(&first, &again));
    // A thread that never served a request, like the blocking thread the pool starts after its idle ones exited.
    let (sent, received) = tokio::sync::oneshot::channel();
    let (other, handle, wanted) = (source.clone(), tokio::runtime::Handle::current(), code);
    std::thread::spawn(move || {
        let found = handle.block_on(page(&other, &wanted));
        let _ = sent.send(found);
    });
    let found = within(received).await.unwrap();
    assert!(Arc::ptr_eq(&first, &found));
    assert_eq!(
        built(&source),
        1,
        "only the first request judged and worded"
    );
}

#[sqlx::test(migrations = false)]
async fn two_requests_at_once_share_one_build(pool: PgPool) {
    let (source, _) = seeded(pool).await;
    let code = code_of(&source, "Explorers").await;
    let (entered, release) = (Arc::new(Notify::new()), Arc::new(Notify::new()));
    let request = |source: CardSource| {
        let (code, entered, release) = (code.clone(), entered.clone(), release.clone());
        tokio::spawn(async move {
            let builder = source.clone();
            source
                .precon_page(&code, move |id, named, rules| async move {
                    entered.notify_one();
                    release.notified().await;
                    page_of(&builder, id, named, rules).await
                })
                .await
        })
    };
    let first = request(source.clone());
    within(entered.notified()).await;
    let second = request(source.clone());
    tokio::time::sleep(Duration::from_millis(100)).await;
    release.notify_one();
    let first = within(first).await.unwrap().unwrap().unwrap();
    let second = within(second).await.unwrap().unwrap().unwrap();
    assert!(Arc::ptr_eq(&first, &second));
    assert_eq!(built(&source), 1);
}

/// The rules of `name` from the rules files, stored as its compiled row.
fn row_of(name: &str) -> NewRules {
    let rules = builtin::library()
        .unwrap()
        .card_by_name(name)
        .unwrap()
        .clone();
    NewRules {
        oracle_id: OracleId(rules.oracle_id.clone()),
        rules: serde_json::to_value(&rules).unwrap(),
        status: ImplStatus::Full,
        fingerprint: "0".repeat(32),
        compiler_version: "test".to_owned(),
    }
}

#[sqlx::test(migrations = false)]
async fn a_verdict_a_compiled_row_and_a_precon_each_build_the_page_again(pool: PgPool) {
    let (source, key) = seeded(pool).await;
    let code = code_of(&source, "Explorers").await;
    let to_read = |page: &Page| -> u64 {
        let view: serde_json::Value = serde_json::from_str(page.get()).unwrap();
        view["precon"]["summary"]["to_read"].as_u64().unwrap()
    };
    let before = page(&source, &code).await;
    assert_eq!(to_read(&before), 1);

    let database = source.database().clone();
    database
        .reads()
        .append(None, &key, Verdict::Wrong, Some("it explores twice"))
        .await
        .unwrap()
        .unwrap();
    let judged = page(&source, &code).await;
    assert_eq!((built(&source), to_read(&judged)), (2, 0));

    database
        .card_rules()
        .put(&[row_of("Forest")])
        .await
        .unwrap();
    page(&source, &code).await;
    assert_eq!(built(&source), 3);

    let more: PreconDeck = deck("Forests", &[("Forest", 60)]);
    database
        .importer()
        .import_precons([Ok(more)])
        .await
        .unwrap();
    let last = page(&source, &code).await;
    assert_eq!(built(&source), 4);
    assert!(Arc::ptr_eq(&last, &page(&source, &code).await));
    assert_eq!(built(&source), 4);
    assert_eq!(last.get(), fresh(&source, &code).await);
}

#[sqlx::test(migrations = false)]
async fn under_new_rules_a_page_takes_the_held_codes_at_once_while_the_list_waits(pool: PgPool) {
    let (source, key) = seeded(pool).await;
    let held = within(source.precon_index()).await.unwrap();
    source
        .database()
        .reads()
        .append(None, &key, Verdict::Wrong, Some("it explores twice"))
        .await
        .unwrap()
        .unwrap();
    let gate = Arc::new(BuildGate::default());
    let gated = source.clone().with_precon_gate(gate.clone());
    let stamp = Stamp::now(&gated).await.unwrap();
    let cache = gated.precon_cache();

    let started = Instant::now();
    let served = within(cache.served_at(&gated, &stamp, true)).await.unwrap();
    assert!(
        started.elapsed() < FRESH_WAIT / 5,
        "{:?}",
        started.elapsed()
    );
    assert!(Arc::ptr_eq(&served.index, &held) && served.judging && served.codes);
    within(gate.reached.notified()).await;

    let started = Instant::now();
    let listed = within(cache.served_at(&gated, &stamp, false))
        .await
        .unwrap();
    assert!(started.elapsed() >= FRESH_WAIT);
    assert!(Arc::ptr_eq(&listed.index, &held) && listed.judging);

    // The page judged meanwhile is kept under the new data.
    let code = held.items().next().unwrap().code.clone();
    let instant = |_, _, _| async { Ok::<Page, ApiError>(Page::from(RawValue::NULL.to_owned())) };
    within(gated.precon_page(&code, instant)).await.unwrap();
    within(gated.precon_page(&code, instant)).await.unwrap();
    assert_eq!(built(&gated), 1);
    gate.open();
}
