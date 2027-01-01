//! Goal: a recorded game's answers reach the two tables as sums under the release, at shutdown at the latest, and a
//! practice game's do not; the tables have the agreed columns and no others; and a database that fails or hangs loses
//! the counts without a log line about them, a slower move or a shutdown that hangs.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use crate::{common, net};

use std::time::Duration;

use common::{capture_logs, passive};
use mtg_db::{ChoiceKey, Database, Device};
use mtg_protocol::{ClientMessage, PROTOCOL_VERSION, ServerMessage};
use mtg_server::choice_times::{ChoiceCounts, WRITE_LIMIT};
use mtg_server::{GameHandle, Server, ServerConfig, migrate, spawn_game_with};
use mtg_testkit::stopwatch::Stopwatch;
use net::{TestServer, WsClient, bot_config, two_seats};
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;

async fn migrated(pool: &PgPool) -> Database {
    migrate(pool).await.unwrap();
    let database = Database::from_pool(pool.clone());
    database.migrate().await.unwrap();
    database
}

fn config() -> ServerConfig {
    ServerConfig {
        release: "v9.9.9".to_owned(),
        ..bot_config()
    }
}

/// Plays `answers` passive answers of a recorded two-seat game over sockets, seat 0 from a phone.
async fn play(server: &TestServer, answers: usize) {
    let (game, tokens) = net::create_game(server.addr, two_seats()).await;
    let mut seats: Vec<WsClient> = Vec::new();
    for (token, phone) in tokens.iter().zip([Some(true), None]) {
        let mut seat = net::connect(server.addr, &game, token).await;
        let join = ClientMessage::Join {
            protocol_version: PROTOCOL_VERSION,
            game: game.clone(),
            name: "Ana Secret".into(),
            phone,
            side: None,
        };
        seat.send(&join).await;
        seats.push(seat);
    }
    for seat in &mut seats {
        seat.send(&ClientMessage::Ready).await;
    }
    let handle = server.registry.handle(game.parse().unwrap()).unwrap();
    while !handle.status().await.unwrap().started {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    for _ in 0..answers {
        let waiting = handle.status().await.unwrap().waiting_on.unwrap().index();
        loop {
            if let ServerMessage::Decision { id, decision, .. } = seats[waiting].message().await {
                let answer = passive(&decision);
                let before = handle.status().await.unwrap().events;
                let decision = id;
                seats[waiting]
                    .send(&ClientMessage::Answer { decision, answer })
                    .await;
                while handle.status().await.unwrap().events == before {
                    tokio::time::sleep(Duration::from_millis(2)).await;
                }
                break;
            }
        }
    }
}

async fn total(pool: &PgPool, table: &str) -> i64 {
    let query = format!("SELECT coalesce(sum(count), 0)::int8 FROM {table}");
    sqlx::query_scalar(sqlx::AssertSqlSafe(query))
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrations = false)]
async fn a_shutdown_writes_the_sums_of_recorded_games_and_two_servers_add_up(pool: PgPool) {
    migrated(&pool).await;
    for round in 1..=2 {
        let mut server = TestServer::start_on(pool.clone(), config()).await;
        play(&server, 6).await;
        assert_eq!(total(&pool, "choice_times").await, 6 * (round - 1));
        server.shutdown();
        server.finished().await.unwrap();
        assert_eq!(total(&pool, "choice_times").await, 6 * round);
    }
    let rows: Vec<(String, String)> =
        sqlx::query_as("SELECT DISTINCT release, device FROM choice_times ORDER BY device")
            .fetch_all(&pool)
            .await
            .unwrap();
    let expected = ["phone", "unknown"].map(|device| ("v9.9.9".to_owned(), device.to_owned()));
    assert_eq!(rows, expected);
}

#[sqlx::test(migrations = false)]
async fn a_practice_game_is_not_timed(pool: PgPool) {
    migrated(&pool).await;
    let mut server = TestServer::start_on(pool.clone(), config()).await;
    let reply = net::post_json(server.addr, "/api/tutorial", "{}").await;
    assert_eq!(reply.status, 201, "{}", reply.text());
    let id = reply.json()["game"].as_str().unwrap().parse().unwrap();
    let handle = server.registry.handle(id).unwrap();
    let mut learner = common::Client::join(&handle, 0).await;
    let (decision, asked) = learner.decision().await;
    let answer = passive(&asked);
    learner
        .say(&handle, ClientMessage::Answer { decision, answer })
        .await;
    handle.status().await.unwrap();
    server.shutdown();
    server.finished().await.unwrap();
    assert_eq!(total(&pool, "choice_times").await, 0);
}

#[sqlx::test(migrations = false)]
async fn the_tables_hold_the_agreed_columns_and_no_others(pool: PgPool) {
    migrated(&pool).await;
    let columns: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT table_name::text, column_name::text, data_type::text
         FROM information_schema.columns
         WHERE table_name IN ('choice_times', 'flow_times')
         ORDER BY table_name, ordinal_position",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    let columns: Vec<String> = columns
        .into_iter()
        .map(|(table, column, kind)| format!("{table}.{column} {kind}"))
        .collect();
    assert_eq!(
        columns,
        [
            "choice_times.release text",
            "choice_times.day date",
            "choice_times.kind text",
            "choice_times.device text",
            "choice_times.bucket smallint",
            "choice_times.count bigint",
            "flow_times.release text",
            "flow_times.day date",
            "flow_times.questions smallint",
            "flow_times.bucket smallint",
            "flow_times.outcome text",
            "flow_times.count bigint",
        ]
    );
}

/// A timed two-seat game in memory, its handle and seats, after one counted answer.
async fn counted() -> (GameHandle, Vec<common::Client>, ChoiceCounts) {
    let counts = ChoiceCounts::default();
    let setup = common::table_setup(2, 1);
    let store = mtg_server::MemoryStore::new();
    let handle = spawn_game_with(common::game_id(0x7171), setup, store, common::roomy()).unwrap();
    handle.time_choices(counts.clone()).await;
    let (mut clients, _) = common::start_table(&handle, 2).await;
    answer_one(&handle, &mut clients).await;
    (handle, clients, counts)
}

async fn answer_one(handle: &GameHandle, clients: &mut [common::Client]) {
    let waiting = handle.status().await.unwrap().waiting_on.unwrap().index();
    let (decision, asked) = clients[waiting].decision().await;
    let answer = passive(&asked);
    clients[waiting]
        .say(handle, ClientMessage::Answer { decision, answer })
        .await;
    handle.status().await.unwrap();
}

#[sqlx::test(migrations = false)]
async fn a_failing_and_a_hanging_database_lose_the_counts_and_nothing_waits(pool: PgPool) {
    let logs = capture_logs();
    let database = migrated(&pool).await;
    // One connection only, as if every other one were in use.
    let narrow = PgPoolOptions::new()
        .max_connections(1)
        .connect_with((*pool.connect_options()).clone())
        .await
        .unwrap();
    drop(database);
    let repo = Database::from_pool(narrow.clone()).choice_times();
    let (handle, mut clients, counts) = counted().await;

    // The table is locked by another transaction: the write waits, the game does not.
    let mut lock = mtg_db::begin(&pool).await.unwrap();
    sqlx::query("LOCK TABLE choice_times IN ACCESS EXCLUSIVE MODE")
        .execute(&mut *lock)
        .await
        .unwrap();
    let begun = Stopwatch::start();
    let writing = tokio::spawn({
        let (counts, repo) = (counts.clone(), repo.clone());
        async move { counts.write(&repo, "v1").await }
    });
    tokio::time::sleep(Duration::from_millis(100)).await;
    for _ in 0..10 {
        answer_one(&handle, &mut clients).await;
    }
    assert!(!writing.is_finished(), "the moves went by a waiting write");
    writing.await.unwrap();
    assert!(begun.awake() < WRITE_LIMIT + Duration::from_secs(2));
    let free = sqlx::query("SELECT 1").execute(&narrow);
    let free = tokio::time::timeout(Duration::from_secs(2), free).await;
    free.expect("the write left its connection").unwrap();
    lock.rollback().await.unwrap();

    // What was counted meanwhile is written next; the lost counts stay lost.
    counts.write(&repo, "v1").await;
    assert_eq!(total(&pool, "choice_times").await, 10);

    // Without the table every write fails, and the game plays on.
    sqlx::query("DROP TABLE choice_times")
        .execute(&pool)
        .await
        .unwrap();
    answer_one(&handle, &mut clients).await;
    counts.write(&repo, "v1").await;
    assert!(counts.take().is_empty());
    answer_one(&handle, &mut clients).await;

    let logs = String::from_utf8_lossy(&logs.lock().unwrap()).into_owned();
    let lines: Vec<&str> = logs
        .lines()
        .filter(|line| line.contains("choice_times"))
        .filter(|line| line.contains("WARN"))
        .collect();
    assert!(lines.len() >= 2, "each loss is one warning: {lines:#?}");
    for line in lines {
        for word in ["game=", "seat", "user", "mulligan", "priority"] {
            assert!(!line.contains(word), "{word} in {line}");
        }
    }
}

#[sqlx::test(migrations = false)]
async fn a_server_without_the_tables_plays_and_stops(pool: PgPool) {
    let database = migrated(&pool).await;
    drop(database);
    let server = Server::open(config(), pool.clone()).await.unwrap();
    assert_eq!(server.config().release, "v9.9.9");
    drop(server);
    sqlx::query("DROP TABLE choice_times, flow_times")
        .execute(&pool)
        .await
        .unwrap();
    let mut server = TestServer::start_on(pool.clone(), config()).await;
    play(&server, 4).await;
    server.shutdown();
    server.finished().await.unwrap();
}

#[sqlx::test(migrations = false)]
async fn one_write_adds_to_the_sums_that_are_there(pool: PgPool) {
    let repo = migrated(&pool).await.choice_times();
    let key = ChoiceKey {
        day: chrono::Utc::now().date_naive(),
        kind: "scry",
        device: Device::Larger,
        bucket: 3,
    };
    for _ in 0..3 {
        assert!(repo.add("v1", &[(key, 2)], &[], WRITE_LIMIT).await.unwrap());
    }
    let sums = repo.choices(&["v1".to_owned()], None).await.unwrap();
    assert_eq!(sums.iter().map(|sum| sum.count).collect::<Vec<_>>(), [6]);
}
