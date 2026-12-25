//! Goal: read-backs are kept per version and key, read back as written and only once after the place a reader stopped at, a key keeps its first row, and only old rows of other versions are forgotten.
#![allow(clippy::unwrap_used)]

use std::time::Duration;

use mtg_db::{Database, OTHER_VERSIONS_KEPT, ReadBackRepo, StoredReadBack};
use sqlx::PgPool;

fn row(key: &str, differs: &str) -> StoredReadBack {
    StoredReadBack {
        key: key.into(),
        differs: differs.into(),
    }
}

async fn repo(pool: &PgPool) -> ReadBackRepo {
    let db = Database::from_pool(pool.clone());
    db.migrate().await.unwrap();
    db.read_backs()
}

async fn all(repo: &ReadBackRepo, version: &str, seq: i64) -> (Vec<StoredReadBack>, i64) {
    let (mut rows, last) = repo.since(version, seq).await.unwrap();
    rows.sort_by(|a, b| a.key.cmp(&b.key));
    (rows, last)
}

#[sqlx::test(migrations = false)]
async fn a_reader_gets_each_row_of_its_version_once(pool: PgPool) {
    let repo = repo(&pool).await;
    assert_eq!(
        repo.add("v1", &[row("b", "[]"), row("a", "[1]")])
            .await
            .unwrap(),
        2
    );
    assert_eq!(repo.add("v2", &[row("a", "[2]")]).await.unwrap(), 1);

    let (rows, seen) = all(&repo, "v1", 0).await;
    assert_eq!(rows, [row("a", "[1]"), row("b", "[]")]);
    assert_eq!(all(&repo, "v1", seen).await, (vec![], seen));

    assert_eq!(
        repo.add("v1", &[row("a", "[9]"), row("c", "[]")])
            .await
            .unwrap(),
        1
    );
    let (rows, later) = all(&repo, "v1", seen).await;
    assert_eq!(rows, [row("c", "[]")]);
    assert!(later > seen);
    assert_eq!(
        all(&repo, "v1", 0).await.0[0],
        row("a", "[1]"),
        "the first row stays"
    );
    assert_eq!(repo.add("v1", &[]).await.unwrap(), 0);
}

#[sqlx::test(migrations = false)]
async fn only_old_rows_of_other_versions_are_forgotten(pool: PgPool) {
    let repo = repo(&pool).await;
    for version in ["v1", "v2"] {
        repo.add(version, &[row("a", "[]")]).await.unwrap();
    }
    assert_eq!(
        repo.forget_others("v2", OTHER_VERSIONS_KEPT).await.unwrap(),
        0
    );
    assert_eq!(repo.forget_others("v2", Duration::ZERO).await.unwrap(), 1);
    assert_eq!(all(&repo, "v1", 0).await.0, []);
    assert_eq!(all(&repo, "v2", 0).await.0, [row("a", "[]")]);
}
