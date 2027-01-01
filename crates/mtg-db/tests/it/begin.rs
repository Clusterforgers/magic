//! Goal: a transaction whose start is given up at any moment leaves its connection outside of one, so what is written on it afterwards is kept.
#![allow(clippy::unwrap_used)]

use std::time::Duration;

use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;

/// How many starts are given up, each a little later than the one before.
const STARTS: u64 = 400;

#[sqlx::test(migrations = false)]
async fn a_start_given_up_at_any_moment_loses_no_later_write(pool: PgPool) {
    let one = PgPoolOptions::new()
        .max_connections(1)
        .connect_with((*pool.connect_options()).clone())
        .await
        .unwrap();
    sqlx::query("CREATE TABLE kept (step bigint NOT NULL)")
        .execute(&pool)
        .await
        .unwrap();
    let mut given_up = 0;
    for step in 0..STARTS {
        let wait = Duration::from_micros(step * 5);
        let start = tokio::select! {
            biased;
            started = mtg_db::begin(&one) => Some(started.unwrap()),
            () = spin(wait) => None,
        };
        given_up += u64::from(start.is_none());
        drop(start);
        sqlx::query("INSERT INTO kept VALUES ($1)")
            .bind(i64::try_from(step).unwrap())
            .execute(&one)
            .await
            .unwrap();
        // Seen from another connection, so only what is committed counts.
        let kept: i64 = sqlx::query_scalar("SELECT count(*) FROM kept")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(
            kept,
            i64::try_from(step).unwrap() + 1,
            "given up after {wait:?}"
        );
    }
    assert!(given_up > 0, "no start was given up");
}

/// Ends after `wait`; the timer of the runtime counts in whole milliseconds, which is too coarse here.
async fn spin(wait: Duration) {
    let started = std::time::Instant::now();
    while started.elapsed() < wait {
        tokio::task::yield_now().await;
    }
}
