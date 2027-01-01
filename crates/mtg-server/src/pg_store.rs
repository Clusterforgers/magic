//! A Postgres-backed [`EventStore`]: one `game_events` row per engine event.

use std::time::{Duration, Instant};

use mtg_engine::Event;
use serde_json::Value;
use sqlx::{PgPool, Postgres, Transaction};

use crate::game_id::GameId;
use crate::store::{EventStore, StoreError};

/// First half of the advisory-lock key that serialises appends to one game ("MTGE").
const APPEND_LOCK_CLASS: i32 = 0x4d54_4745;

/// An append that takes this long or longer is logged with what it waited for: a connection, its statements or the
/// commit.
const SLOW_APPEND: Duration = Duration::from_millis(100);

/// Event logs in Postgres; clones share the pool. Run [`migrate`](crate::migrate) before use.
///
/// Each event is one jsonb row keyed by `(game_id, seq)`. An append is a single transaction that
/// holds a per-game advisory lock, so concurrent appends to one game take turns and all but the
/// first see the log has moved on. The transaction commits with `synchronous_commit` off: it does
/// not wait for the disk, so a database crash can lose the last moments of acknowledged moves.
#[derive(Debug, Clone)]
pub struct PgEventStore {
    pool: PgPool,
}

impl PgEventStore {
    /// A store over `pool`.
    pub fn new(pool: PgPool) -> Self {
        PgEventStore { pool }
    }

    /// The game's events from sequence number `from_seq` on, in order; empty when it has none there.
    pub async fn read_from(&self, game: GameId, from_seq: u64) -> Result<Vec<Event>, StoreError> {
        // A start past the largest bigint cannot hold a row, and clamping keeps the query valid.
        let start = i64::try_from(from_seq).unwrap_or(i64::MAX);
        let rows = sqlx::query!(
            "SELECT seq, event FROM game_events WHERE game_id = $1 AND seq >= $2 ORDER BY seq",
            game.uuid(),
            start,
        )
        .fetch_all(&self.pool)
        .await?;

        let mut events = Vec::with_capacity(rows.len());
        let mut expected = from_seq;
        for row in rows {
            if u64::try_from(row.seq) != Ok(expected) {
                return Err(StoreError::Corrupt(format!(
                    "game {game}: expected event {expected}, found {}",
                    row.seq
                )));
            }
            let event = serde_json::from_value(row.event).map_err(|e| {
                StoreError::Corrupt(format!(
                    "game {game}: event {expected} does not decode: {e}"
                ))
            })?;
            events.push(event);
            expected = expected.saturating_add(1);
        }
        Ok(events)
    }

    /// The game's events in order as they are stored, for a reader that copes with those it does not know.
    pub(crate) async fn read_raw(&self, game: GameId) -> Result<Vec<Value>, StoreError> {
        Ok(sqlx::query_scalar!(
            "SELECT event FROM game_events WHERE game_id = $1 ORDER BY seq",
            game.uuid(),
        )
        .fetch_all(&self.pool)
        .await?)
    }

    async fn append_now(
        &self,
        game: GameId,
        from_seq: u64,
        events: &[Event],
    ) -> Result<(), StoreError> {
        self.write(game, from_seq, events, false).await
    }

    /// Appends `events` at `from_seq`; with `cut`, first deletes the rows from `from_seq` on, which must exist up to there.
    async fn write(
        &self,
        game: GameId,
        from_seq: u64,
        events: &[Event],
        cut: bool,
    ) -> Result<(), StoreError> {
        let payload = events
            .iter()
            .map(serde_json::to_value)
            .collect::<Result<Vec<Value>, _>>()
            .map_err(|e| StoreError::Corrupt(format!("game {game}: event does not encode: {e}")))?;

        let started = Instant::now();
        let connection = self.pool.acquire().await?;
        let waited = started.elapsed();
        // The commit's WAL flush costs 1 to 1.8 s on the replicated volume: a database crash can lose the last ~0.5 s
        // of moves, never corrupt the log.
        let mut tx = mtg_db::begin_on(connection).await?;
        do_not_wait_for_disk(&mut tx).await?;
        sqlx::query!(
            "SELECT pg_advisory_xact_lock($1, hashtext($2::text))",
            APPEND_LOCK_CLASS,
            game.to_string(),
        )
        .execute(&mut *tx)
        .await?;

        let stored = sqlx::query_scalar!(
            r#"SELECT coalesce(max(seq) + 1, 0) AS "stored!" FROM game_events WHERE game_id = $1"#,
            game.uuid(),
        )
        .fetch_one(&mut *tx)
        .await?;
        let stored = u64::try_from(stored).unwrap_or(u64::MAX);
        if stored != from_seq && !(cut && stored > from_seq) {
            return Err(StoreError::OutOfOrder { from_seq, stored });
        }
        if cut {
            let start = i64::try_from(from_seq).unwrap_or(i64::MAX);
            // A runtime query: a take-back is the only delete, and it needs no entry in the offline cache.
            sqlx::query("DELETE FROM game_events WHERE game_id = $1 AND seq >= $2")
                .bind(game.uuid())
                .bind(start)
                .execute(&mut *tx)
                .await?;
        }

        if !payload.is_empty() {
            // `stored == from_seq` and rows exist, so the sequence fits a bigint.
            let start = i64::try_from(from_seq).unwrap_or(i64::MAX);
            sqlx::query!(
                "INSERT INTO game_events (game_id, seq, event)
                 SELECT $1, $2 + t.ord - 1, t.event
                 FROM unnest($3::jsonb[]) WITH ORDINALITY AS t(event, ord)",
                game.uuid(),
                start,
                &payload[..],
            )
            .execute(&mut *tx)
            .await?;
        }
        let written = started.elapsed();
        tx.commit().await?;
        let total = started.elapsed();
        if total >= SLOW_APPEND {
            let ms = |time: Duration| u64::try_from(time.as_millis()).unwrap_or(u64::MAX);
            tracing::warn!(
                target: "mtg_server::moves",
                %game,
                connection_ms = ms(waited),
                statements_ms = ms(written.saturating_sub(waited)),
                commit_ms = ms(total.saturating_sub(written)),
                events = events.len(),
                "slow append"
            );
        }
        Ok(())
    }
}

/// Lets the commit of `tx` return before its log is on the disk; it ends with the transaction, so the connection
/// returns to the default.
async fn do_not_wait_for_disk(tx: &mut Transaction<'_, Postgres>) -> Result<(), sqlx::Error> {
    sqlx::query("SET LOCAL synchronous_commit TO OFF")
        .execute(&mut **tx)
        .await
        .map(drop)
}

/// A transaction over `pool` whose commit does not wait for the disk.
pub(crate) async fn unflushed(
    pool: &PgPool,
) -> Result<Transaction<'static, Postgres>, sqlx::Error> {
    let mut tx = mtg_db::begin(pool).await?;
    do_not_wait_for_disk(&mut tx).await?;
    Ok(tx)
}

impl From<sqlx::Error> for StoreError {
    fn from(error: sqlx::Error) -> Self {
        StoreError::Unavailable(error.to_string())
    }
}

impl EventStore for PgEventStore {
    async fn append(
        &self,
        game: GameId,
        from_seq: u64,
        events: &[Event],
    ) -> Result<(), StoreError> {
        self.append_now(game, from_seq, events).await
    }

    async fn load(&self, game: GameId) -> Result<Vec<Event>, StoreError> {
        self.read_from(game, 0).await
    }

    async fn rewind(&self, game: GameId, keep: u64, events: &[Event]) -> Result<(), StoreError> {
        self.write(game, keep, events, true).await
    }
}
