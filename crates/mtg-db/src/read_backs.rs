//! What rules read back as against a printed card, kept across processes and starts: a row is found again by the version
//! of the code that read it and a digest of what it read, so it never goes stale, only unused.

use std::time::Duration;

use sqlx::PgPool;

use crate::error::DbError;

/// How long the rows of another version stay: a server of the release before still runs, or one is rolled back to.
pub const OTHER_VERSIONS_KEPT: Duration = Duration::from_secs(2 * 24 * 60 * 60);

/// One read-back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredReadBack {
    /// The digest of the rules and the printed card.
    pub key: String,
    /// The clauses that read back as other text, as JSON.
    pub differs: String,
}

/// Reads and writes the read-backs.
#[derive(Debug, Clone)]
pub struct ReadBackRepo {
    pool: PgPool,
}

impl ReadBackRepo {
    pub(crate) fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    /// The rows of `version` added after `seq` (0 for all of them), and the `seq` to ask after next time.
    pub async fn since(
        &self,
        version: &str,
        seq: i64,
    ) -> Result<(Vec<StoredReadBack>, i64), DbError> {
        let rows = sqlx::query!(
            "SELECT key, differs, seq FROM read_backs WHERE version = $1 AND seq > $2",
            version,
            seq,
        )
        .fetch_all(&self.pool)
        .await?;
        let last = rows.iter().map(|row| row.seq).max().unwrap_or(seq);
        let rows = rows
            .into_iter()
            .map(|row| StoredReadBack {
                key: row.key,
                differs: row.differs,
            })
            .collect();
        Ok((rows, last))
    }

    /// Adds rows of `version`, leaving those it has; returns how many were new.
    pub async fn add(&self, version: &str, rows: &[StoredReadBack]) -> Result<u64, DbError> {
        // Two processes that add the same rows take them in the same order, so neither waits for the other in a circle.
        let mut rows: Vec<&StoredReadBack> = rows.iter().collect();
        rows.sort_by(|a, b| a.key.cmp(&b.key));
        let keys: Vec<String> = rows.iter().map(|row| row.key.clone()).collect();
        let differs: Vec<String> = rows.iter().map(|row| row.differs.clone()).collect();
        let done = sqlx::query!(
            "INSERT INTO read_backs (version, key, differs)
             SELECT $1, t.key, t.differs FROM unnest($2::text[], $3::text[]) AS t(key, differs)
             ON CONFLICT (version, key) DO NOTHING",
            version,
            &keys[..],
            &differs[..],
        )
        .execute(&self.pool)
        .await?;
        Ok(done.rows_affected())
    }

    /// Removes the rows of other versions than `version` that are older than `kept`; returns how many there were.
    pub async fn forget_others(&self, version: &str, kept: Duration) -> Result<u64, DbError> {
        let done = sqlx::query!(
            "DELETE FROM read_backs WHERE version <> $1 AND made_at < now() - make_interval(secs => $2)",
            version,
            kept.as_secs_f64(),
        )
        .execute(&self.pool)
        .await?;
        Ok(done.rows_affected())
    }
}
