//! Goal: migrations apply cleanly to an empty database, are safe to re-run and to run concurrently, and `Database::connect` works from a plain URL.

use crate::common;

use mtg_db::{CardSearch, Database, DbError, Page};
use sqlx::ConnectOptions;
use sqlx::PgPool;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};

use common::db;

/// The migrations the crate ships, so adding one needs no edit here.
fn migration_count() -> i64 {
    i64::try_from(sqlx::migrate!("./migrations").iter().count()).unwrap_or(i64::MAX)
}

async fn applied_migrations(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM _sqlx_migrations WHERE success")
        .fetch_one(pool)
        .await
        .unwrap_or_else(|e| panic!("migration count failed: {e}"))
}

#[sqlx::test(migrations = false)]
async fn applies_to_an_empty_database_and_can_be_rerun(pool: PgPool) {
    let database = db(pool.clone());
    for _ in 0..3 {
        database.migrate().await.unwrap();
        assert_eq!(applied_migrations(&pool).await, migration_count());
    }

    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT table_name::text FROM information_schema.tables
         WHERE table_schema = 'public' AND table_name <> '_sqlx_migrations' ORDER BY 1",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(
        tables,
        [
            "card_drafts",
            "card_fix_marks",
            "card_ranks",
            "card_reads",
            "card_refresh_runs",
            "card_rules",
            "cards",
            "choice_times",
            "coverage_snapshots",
            "deck_cards",
            "deck_group_members",
            "deck_groups",
            "decks",
            "favourite_gifs",
            "favourite_precons",
            "flow_times",
            "import_runs",
            "precon_deck_cards",
            "precon_decks",
            "preferred_printings",
            "printings",
            "read_backs",
            "read_passes",
            "rulings",
            "share_away",
            "user_prefs"
        ]
    );
    let trigram: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM pg_extension WHERE extname = 'pg_trgm')")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(trigram);
}

#[sqlx::test(migrations = false)]
async fn rerunning_migrations_keeps_existing_data(pool: PgPool) {
    let database = db(pool.clone());
    database.migrate().await.unwrap();
    database
        .importer()
        .import_cards(common::card_stream())
        .await
        .unwrap();
    let before = common::row_counts(&pool).await;
    assert!(before.0 > 0);
    database.migrate().await.unwrap();
    assert_eq!(common::row_counts(&pool).await, before);
}

#[sqlx::test(migrations = false)]
async fn concurrent_migration_runs_do_not_conflict(pool: PgPool) {
    let runs: Vec<_> = (0..4)
        .map(|_| {
            let database = db(pool.clone());
            tokio::spawn(async move { database.migrate().await })
        })
        .collect();
    for run in runs {
        run.await.unwrap().unwrap();
    }
    assert_eq!(applied_migrations(&pool).await, migration_count());
}

#[sqlx::test(migrations = false)]
async fn connect_works_from_a_plain_url_and_rejects_a_bad_one(
    _pool_options: PgPoolOptions,
    options: PgConnectOptions,
) {
    let database = Database::connect(options.to_url_lossy().as_str())
        .await
        .unwrap();
    database.migrate().await.unwrap();
    let page = database
        .cards()
        .search(&CardSearch::default(), Page::default())
        .await
        .unwrap();
    assert_eq!(page.total, 0);

    for malformed in ["not a url", "mysql://localhost/db", ""] {
        let error = Database::connect(malformed).await.unwrap_err();
        assert!(matches!(error, DbError::Query(_)), "{malformed:?}: {error}");
    }
}

#[sqlx::test(migrations = false)]
async fn the_meld_name_migration_makes_the_next_card_ingest_read_its_file_again(pool: PgPool) {
    const MELDS_INTO: i64 = 20_261_021_000_011;
    let all = sqlx::migrate!("./migrations");
    let before: Vec<_> = all
        .iter()
        .filter(|migration| migration.version < MELDS_INTO)
        .cloned()
        .collect();
    let old = sqlx::migrate::Migrator {
        migrations: std::borrow::Cow::Owned(before),
        ..sqlx::migrate::Migrator::DEFAULT
    };
    old.run(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO import_runs (source, status, finished_at, input) VALUES
         ('scryfall_cards', 'succeeded', now(), 'cards-file'),
         ('scryfall_printings', 'succeeded', now(), 'printings-file')",
    )
    .execute(&pool)
    .await
    .unwrap();

    all.run(&pool).await.unwrap();

    let inputs: Vec<(String, Option<String>)> =
        sqlx::query_as("SELECT source::text, input FROM import_runs ORDER BY source::text")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(
        inputs,
        [
            ("scryfall_cards".to_owned(), None),
            (
                "scryfall_printings".to_owned(),
                Some("printings-file".to_owned())
            )
        ]
    );
}
