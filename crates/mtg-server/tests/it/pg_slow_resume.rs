//! Goal: a stored game that takes long to rebuild does not hold up the boot: the other games are back and play within a bound, the slow one joins them with its seats and its log once it is rebuilt, and one that never ends is given up as a failed game with a reason its players can read.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use mtg_server::registry::SeatRequest;
use mtg_server::{
    EventStore, GameHandle, GameId, GameRecords, PgEventStore, Probe, RecordStatus, Registry,
    ServerConfig, WorkLimits, demo, migrate,
};
use mtg_testkit::stopwatch::Stopwatch;
use sqlx::PgPool;

use crate::common::{passive, roomy, start_table, timed};
use mtg_protocol::ClientMessage;

/// What a boot may take that meets the slow game: its fair wait and what a busy machine adds.
const BOUND: Duration = Duration::from_secs(10);

/// A config whose limit is `limit` and whose threads wait at every work of `slow` while `held`.
fn config(limit: Duration, slow: Option<GameId>, held: &Arc<AtomicBool>) -> ServerConfig {
    let held = Arc::clone(held);
    ServerConfig {
        game: roomy(),
        fixed_seed: Some(3),
        work: WorkLimits {
            threads: 2,
            notice: Duration::from_millis(100),
            limit,
            probe: Some(Probe::new(move |game| {
                let begun = Instant::now();
                while slow == Some(game)
                    && held.load(Ordering::SeqCst)
                    && begun.elapsed() < Duration::from_mins(1)
                {
                    std::thread::sleep(Duration::from_millis(5));
                }
            })),
            ..WorkLimits::default()
        },
        ..ServerConfig::default()
    }
}

/// Creates a game of two, starts it and answers once for the seat it waits for.
async fn played(registry: &Registry) -> GameId {
    let seats = ["mono-green", "mono-red"].map(|deck| SeatRequest {
        name: deck.to_owned(),
        deck: demo::find(deck).unwrap(),
    });
    let id = registry.create(&seats).await.unwrap().id;
    let handle = registry.handle(id).unwrap();
    let (_clients, _) = start_table(&handle, 2).await;
    moves(&handle).await;
    id
}

/// Joins the seat `handle` waits for and answers its decision.
async fn moves(handle: &GameHandle) {
    let before = handle.status().await.unwrap();
    let seat = before.waiting_on.unwrap();
    let mut client = crate::common::Client::join(handle, seat.index()).await;
    let (decision, asked) = client.decision().await;
    let answer = passive(&asked);
    let message = ClientMessage::Answer { decision, answer };
    client.say(handle, message).await;
    assert!(handle.status().await.unwrap().events > before.events);
}

#[sqlx::test(migrations = false)]
async fn a_slow_game_joins_the_others_after_the_boot(pool: PgPool) {
    migrate(&pool).await.unwrap();
    let held = Arc::new(AtomicBool::new(false));
    let limit = Duration::from_secs(3);
    let registry = Registry::with_database(&config(limit, None, &held), pool.clone());
    let (slow, quick) = (played(&registry).await, played(&registry).await);
    drop(registry);
    let log = PgEventStore::new(pool.clone()).load(slow).await.unwrap();

    held.store(true, Ordering::SeqCst);
    let registry = Registry::with_database(&config(limit, Some(slow), &held), pool.clone());
    let begun = Stopwatch::start();
    let report = registry.resume().await.unwrap();
    assert!(begun.awake() < BOUND, "{:?}", begun.awake());
    assert_eq!((report.resumed, report.late), (1, vec![slow]));
    assert_eq!(report.failed, []);
    assert!(registry.handle(slow).is_none());
    moves(&registry.handle(quick).unwrap()).await;

    held.store(false, Ordering::SeqCst);
    let handle = timed(async {
        loop {
            if let Some(handle) = registry.handle(slow) {
                return handle;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await;
    let stored = PgEventStore::new(pool.clone()).load(slow).await.unwrap();
    assert_eq!(stored, log);
    moves(&handle).await;
}

#[sqlx::test(migrations = false)]
async fn a_game_that_never_ends_its_rebuild_fails_alone(pool: PgPool) {
    migrate(&pool).await.unwrap();
    let held = Arc::new(AtomicBool::new(false));
    let limit = Duration::from_millis(400);
    let registry = Registry::with_database(&config(limit, None, &held), pool.clone());
    let (slow, quick) = (played(&registry).await, played(&registry).await);
    drop(registry);

    held.store(true, Ordering::SeqCst);

    let registry = Registry::with_database(&config(limit, Some(slow), &held), pool.clone());
    let report = registry.resume().await.unwrap();
    assert_eq!(report.late.first(), Some(&slow));
    let records = GameRecords::new(pool.clone());
    let failed = timed(async {
        loop {
            let record = records.get(slow).await.unwrap().unwrap();
            if record.status == RecordStatus::Failed {
                return record;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await;
    assert_eq!(failed.status, RecordStatus::Failed);
    let reason = failed.failure_reason.unwrap();
    assert!(reason.contains("too long"), "{reason}");
    assert_eq!(registry.pool_health().lost, 1);
    let handle = timed(async {
        loop {
            if let Some(handle) = registry.handle(quick) {
                return handle;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await;
    moves(&handle).await;
    held.store(false, Ordering::SeqCst);
}
