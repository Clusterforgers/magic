//! The start of a transaction, safe to give up on: a request that is dropped never leaves its connection in an open one.

use sqlx::pool::PoolConnection;
use sqlx::{PgPool, Postgres, Transaction};

/// Starts a transaction on a connection of `pool`.
pub async fn begin(pool: &PgPool) -> Result<Transaction<'static, Postgres>, sqlx::Error> {
    begin_on(pool.acquire().await?).await
}

/// Starts a transaction on `connection`.
///
/// `sqlx` gives a connection back to its pool with the transaction open when the start is dropped before Postgres answers,
/// and every later write on it is lost. A task of its own always hears the answer: a transaction nobody waits for any more
/// is rolled back there.
pub async fn begin_on(
    connection: PoolConnection<Postgres>,
) -> Result<Transaction<'static, Postgres>, sqlx::Error> {
    #[expect(clippy::disallowed_methods, reason = "the one place that may")]
    let start = tokio::spawn(async move { Transaction::begin(connection, None).await });
    start.await.map_err(|_| sqlx::Error::WorkerCrashed)?
}
