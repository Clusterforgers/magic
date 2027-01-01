//! Goal: over real HTTP on Postgres each signed-in account has ten of the most played cards nobody confirmed: two accounts hold different ones, two sessions of one account the same, a verdict or a pass counts and takes its card out, a card another player confirms is replaced, a pass is no verdict and needs the current draft, ten done are the end of the share, an invitation put away on one device is away on the others for its week alone, and what puzzled a reader who passed stands on the card for the next one.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::HashSet;

use crate::net;

use mtg_cards::builtin;
use mtg_cards::load::{Library, Source, slug};
use mtg_cards::support::read_hash;
use mtg_db::{Database, NewDraft, SOURCE_SWEEP};
use mtg_import::ids::OracleId;
use mtg_import::scryfall::cards;
use mtg_server::{CardSource, migrate, printed_card};
use net::{Browser, PASSWORD, TestServer, bot_config, login, register};
use serde_json::{Value, json};
use sqlx::PgPool;

/// How many cards wait for a read: two shares and a few more.
const WAITING: usize = 24;

/// A server whose `WAITING` first hand-written cards of the corpus have no rules file but a pending draft, ranked in
/// that order; returns their ids, most played first.
async fn start(pool: &PgPool) -> (Database, Vec<String>, TestServer) {
    migrate(pool).await.unwrap();
    let db = Database::from_pool(pool.clone());
    db.migrate().await.unwrap();
    db.importer()
        .import_cards(cards(
            mtg_testkit::corpus::scryfall_array().unwrap().as_bytes(),
        ))
        .await
        .unwrap();
    let library = builtin::library().unwrap();
    let sources = builtin::sources();
    let mut skipped = HashSet::new();
    let (mut drafts, mut ids) = (Vec::new(), Vec::new());
    let mut written: Vec<_> = library.cards().collect();
    written.sort_by(|a, b| a.name.cmp(&b.name));
    for card in written {
        let path = format!("cards/{}.json", slug(&card.name));
        let id = OracleId(card.oracle_id.clone());
        if !sources.iter().any(|source| source.path == path) {
            continue;
        }
        let Some(stored) = db.cards().get(&id).await.unwrap() else {
            continue;
        };
        drafts.push(NewDraft {
            oracle_id: id.clone(),
            read_hash: read_hash(&printed_card(&stored), card),
            rules: serde_json::to_value(card).unwrap(),
            source: SOURCE_SWEEP.to_owned(),
            oracle_matches: false,
            differs: false,
            proof: None,
        });
        skipped.insert(path);
        ids.push(id);
        if ids.len() == WAITING {
            break;
        }
    }
    db.drafts().insert(&drafts).await.unwrap();
    let ranks: Vec<(OracleId, u32)> = ids.iter().cloned().zip(1..).collect();
    db.ranks().replace(&ranks).await.unwrap();
    let left: Vec<Source> = sources
        .into_iter()
        .filter(|source| !skipped.contains(&source.path))
        .collect();
    let rules = Library::from_sources(&left).unwrap_or_else(|errors| panic!("{errors}"));
    let source = CardSource::new(pool.clone()).with_rules(rules);
    let mut config = bot_config();
    config.auth.limits.read_requests_per_user = 1_000;
    let server = TestServer::start_with_cards(pool.clone(), config, source).await;
    let ids = ids.iter().map(ToString::to_string).collect();
    (db, ids, server)
}

/// The share of `who` once every draft is judged.
async fn share(server: &TestServer, who: &Browser) -> Value {
    for _ in 0..200 {
        let reply = who.get(server.addr, "/api/reads/share").await;
        assert_eq!(reply.status, 200, "{}", reply.text());
        let share = reply.json();
        if share["judging"] == 0 {
            return share;
        }
        assert_eq!(share["cards"], json!([]), "half a share is none");
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    panic!("the drafts are still being judged");
}

fn ids(share: &Value) -> Vec<String> {
    let cards = share["cards"].as_array().unwrap();
    cards
        .iter()
        .map(|card| card["oracle_id"].as_str().unwrap().to_owned())
        .collect()
}

/// Sends `verdict` (or a pass, for none) of `who` on the `at`th card of its share.
async fn answer(
    server: &TestServer,
    who: &Browser,
    card: &Value,
    verdict: Option<&str>,
) -> net::Reply {
    let id = card["oracle_id"].as_str().unwrap();
    let hash = &card["read_hash"];
    let (path, body) = match verdict {
        Some(verdict) => (
            format!("/api/reads/{id}"),
            json!({"read_hash": hash, "verdict": verdict, "note": "it does nothing"}),
        ),
        None => (format!("/api/reads/{id}/pass"), json!({"read_hash": hash})),
    };
    who.put(server.addr, &path, &body.to_string()).await
}

#[sqlx::test(migrations = false)]
async fn two_accounts_read_different_cards_and_one_the_same_on_every_device(pool: PgPool) {
    let (_, waiting, server) = start(&pool).await;
    let ann = register(server.addr, "ann", PASSWORD).await;
    let alone = share(&server, &ann).await;
    assert_eq!(ids(&alone), waiting[..10], "the most played cards");
    assert_eq!(alone["done"], 0);
    assert!(alone["week"].as_str().unwrap() < alone["next"].as_str().unwrap());

    let bob = register(server.addr, "bob", PASSWORD).await;
    let (anns, bobs) = (
        ids(&share(&server, &ann).await),
        ids(&share(&server, &bob).await),
    );
    let both: HashSet<&String> = anns.iter().chain(&bobs).collect();
    assert_eq!(both, waiting[..20].iter().collect());
    let phone = login(server.addr, "ann", PASSWORD).await;
    assert_eq!(ids(&share(&server, &phone).await), anns);
}

#[sqlx::test(migrations = false)]
async fn a_share_is_read_to_its_end(pool: PgPool) {
    let (db, _, server) = start(&pool).await;
    let ann = register(server.addr, "ann", PASSWORD).await;
    let bob = register(server.addr, "bob", PASSWORD).await;
    let first = share(&server, &ann).await;

    // Another player confirms a card of the share from elsewhere: it leaves, the next takes its place.
    let reply = answer(&server, &bob, &first["cards"][0], Some("correct")).await;
    assert_eq!(reply.status, 200, "{}", reply.text());
    let second = share(&server, &ann).await;
    assert_eq!(second["cards"].as_array().unwrap().len(), 10);
    assert!(!ids(&second).contains(&ids(&first)[0]));

    let stale = json!({"oracle_id": second["cards"][0]["oracle_id"], "read_hash": "0".repeat(32)});
    let reply = answer(&server, &ann, &stale, None).await;
    assert_eq!(
        (reply.status, reply.error_code()),
        (409, "stale_read".to_owned())
    );

    let verdicts = [None, Some("wrong"), Some("correct")];
    for (at, card) in second["cards"].as_array().unwrap().iter().enumerate() {
        let left = ids(&share(&server, &ann).await);
        assert_eq!(
            left,
            ids(&second)[at..],
            "nothing new comes while she reads"
        );
        let verdict = verdicts[at % 3];
        let reply = answer(&server, &ann, card, verdict).await;
        assert_eq!(
            reply.status,
            if verdict.is_none() { 204 } else { 200 },
            "{}",
            reply.text()
        );
        assert_eq!(share(&server, &ann).await["done"], at + 1);
    }
    let end = share(&server, &ann).await;
    assert_eq!((&end["done"], &end["cards"]), (&json!(10), &json!([])));

    // A card she passed has no verdict, waits on and rests until next week's shares.
    let passed = OracleId(ids(&second)[0].clone());
    let state = db
        .reads()
        .state_of(std::slice::from_ref(&passed))
        .await
        .unwrap();
    assert_eq!(state[0].state, mtg_db::ReadState::Pending);
    let rested = ids(&share(&server, &bob).await);
    assert!(!rested.contains(&passed.to_string()), "{rested:?}");
}

#[sqlx::test(migrations = false)]
async fn an_invitation_put_away_on_one_device_is_away_on_all(pool: PgPool) {
    let (_, _, server) = start(&pool).await;
    let ann = register(server.addr, "ann", PASSWORD).await;
    let phone = login(server.addr, "ann", PASSWORD).await;
    let bob = register(server.addr, "bob", PASSWORD).await;
    let before = share(&server, &ann).await;
    assert_eq!(before.get("away"), None);
    let away = async |week: &Value| {
        let body = json!({"week": week}).to_string();
        ann.put(server.addr, "/api/reads/share/away", &body)
            .await
            .status
    };
    assert_eq!(away(&json!("2001-01-01")).await, 400, "a week long gone");
    assert_eq!(away(&before["next"]).await, 400, "a week to come");
    assert_eq!(share(&server, &phone).await.get("away"), None);
    assert_eq!(away(&before["week"]).await, 204);
    assert_eq!(share(&server, &phone).await["away"], true);
    assert_eq!(share(&server, &bob).await.get("away"), None);
}

#[sqlx::test(migrations = false)]
async fn what_puzzled_a_reader_stands_on_the_card_for_the_next(pool: PgPool) {
    let (_, _, server) = start(&pool).await;
    let ann = register(server.addr, "ann", PASSWORD).await;
    let bob = register(server.addr, "bob", PASSWORD).await;
    let card = share(&server, &ann).await["cards"][0].clone();
    let path = format!("/api/reads/{}", card["oracle_id"].as_str().unwrap());
    for (note, status) in [
        (json!("x".repeat(281)), 400),
        (json!("  "), 204),
        (json!(" once or each turn? "), 204),
    ] {
        let body = json!({"read_hash": card["read_hash"], "note": note}).to_string();
        let reply = ann.put(server.addr, &format!("{path}/pass"), &body).await;
        assert_eq!(reply.status, status, "{}", reply.text());
    }
    let seen = async |who: &Browser| who.get(server.addr, &path).await.json();
    assert_eq!(seen(&bob).await["puzzled"], json!(["once or each turn?"]));
    assert_eq!(seen(&ann).await.get("puzzled"), None, "no news to herself");
}
