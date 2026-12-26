//! Goal: `/api/stats` over real HTTP on Postgres: finished games of every kind are counted in the background, a game that ends is counted at once, and stored games are only read; an account sees itself and those it finished a game with, never a stranger, one that hides or one that is gone, each a 404 like a name nobody has; hiding works at once in every answer; a game is told to its seats only, with a code of its own until it is counted; one that cannot be counted, an unknown event and facts of another version are coped with; requests are limited per account, and a server without a database gives no numbers; a guest gets those of its own table by the token of its seat, of itself and of those who show theirs; one answer holds what the circle and each of its players would be told alone.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::time::Duration;

use crate::common::bot::play_table;
use crate::common::ended;
use crate::net::{self, Browser, PASSWORD, TestServer, bot_config, register};
use mtg_core::ids::PlayerId;
use mtg_protocol::ClientMessage;
use mtg_protocol::rest::{
    CircleStats, GameStats, PlayerStats, StatKey, StatsBetween, StatsCircle, StatsSharing,
};
use mtg_server::{DeckRef, GameRecipe, ServerConfig, migrate};
use rstest::rstest;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

/// Who holds a seat of a stored game.
#[derive(Clone, Copy)]
enum Holder<'a> {
    Account(&'a Browser),
    Guest,
    Bot,
}

use Holder::{Account, Bot, Guest};

async fn start_with(pool: &PgPool, change: impl FnOnce(&mut ServerConfig)) -> TestServer {
    migrate(pool).await.unwrap();
    let mut config = bot_config();
    config.auth.limits.register_per_ip = 10_000;
    config.auth.limits.stats_requests_per_user = 10_000;
    change(&mut config);
    TestServer::start_on(pool.clone(), config).await
}

async fn start(pool: &PgPool) -> TestServer {
    start_with(pool, |_| {}).await
}

/// The recipe of a game of the built-in decks as it is stored.
fn recipe(seed: u64, holders: &[Holder<'_>]) -> (GameRecipe, Value) {
    let ids = ["mono-green", "mono-red"];
    let decks = (0..holders.len()).map(|seat| DeckRef::Demo {
        id: ids[seat % ids.len()].to_owned(),
    });
    let recipe = GameRecipe::normal(seed, decks);
    let mut stored = serde_json::to_value(&recipe).unwrap();
    let bots: Vec<Value> = holders
        .iter()
        .enumerate()
        .filter(|(_, holder)| matches!(holder, Bot))
        .map(|(seat, _)| json!({ "seat": seat, "level": "easy" }))
        .collect();
    if !bots.is_empty() {
        stored["bots"] = json!(bots);
    }
    (recipe, stored)
}

/// Stores a game that bots played to its end, `day` days into December, as a server would have; its events may be
/// changed on the way.
async fn store_with(
    pool: &PgPool,
    day: u32,
    holders: &[Holder<'_>],
    change: impl FnOnce(&mut Vec<Value>),
) -> String {
    let (recipe, stored) = recipe(u64::from(day), holders);
    let (mut events, result) = ended::played(&recipe, u64::from(day));
    change(&mut events);
    let users: Vec<Option<Uuid>> = holders
        .iter()
        .map(|holder| match holder {
            Account(browser) => Some(browser.id.parse().unwrap()),
            Guest | Bot => None,
        })
        .collect();
    ended::insert(pool, day, stored, &users, (events, result)).await
}

async fn store(pool: &PgPool, day: u32, holders: &[Holder<'_>]) -> String {
    store_with(pool, day, holders, |_| {}).await
}

/// Waits until every finished game was looked at with the definitions of now.
async fn all_counted(pool: &PgPool) {
    let left = "SELECT count(*) FROM games g WHERE g.status = 'finished' AND NOT EXISTS
                    (SELECT 1 FROM game_facts f WHERE f.game_id = g.id AND f.version > 0)";
    tokio::time::timeout(Duration::from_secs(60), async {
        while sqlx::query_scalar::<_, i64>(left)
            .fetch_one(pool)
            .await
            .unwrap()
            > 0
        {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("the games were counted");
}

async fn read<T: DeserializeOwned>(server: &TestServer, browser: &Browser, path: &str) -> T {
    let reply = browser.get(server.addr, path).await;
    assert_eq!(reply.status, 200, "{path}: {}", reply.text());
    serde_json::from_slice(&reply.body).unwrap()
}

async fn refused(server: &TestServer, browser: &Browser, path: &str) -> (u16, String) {
    let reply = browser.get(server.addr, path).await;
    (reply.status, reply.error_code())
}

async fn share(server: &TestServer, browser: &Browser, show: bool) {
    let body = json!({ "show": show }).to_string();
    let reply = browser.put(server.addr, "/api/stats/sharing", &body).await;
    assert_eq!(reply.status, 200, "{}", reply.text());
}

fn players(circle: &StatsCircle) -> Vec<&str> {
    circle.players.iter().map(|one| one.user.as_str()).collect()
}

/// Ann, Bo, Cy and Dee: Ann played Bo twice and Cy once; Dee played Cy only.
struct Friends {
    server: TestServer,
    ann: Browser,
    bo: Browser,
    cy: Browser,
    dee: Browser,
    games: Vec<String>,
}

async fn friends(pool: &PgPool) -> Friends {
    // The accounts come first, the games while no server runs, so the next one finds them as older games.
    let mut server = start(pool).await;
    let ann = register(server.addr, "Ann", PASSWORD).await;
    let bo = register(server.addr, "Bo-", PASSWORD).await;
    let cy = register(server.addr, "Cy-", PASSWORD).await;
    let dee = register(server.addr, "Dee", PASSWORD).await;
    server.shutdown();
    server.finished().await.unwrap();
    let mut games = Vec::new();
    games.push(store(pool, 1, &[Account(&ann), Account(&bo)]).await);
    games.push(store(pool, 2, &[Account(&bo), Account(&ann), Account(&cy)]).await);
    games.push(store(pool, 3, &[Account(&cy), Account(&dee)]).await);
    games.push(store(pool, 4, &[Account(&ann), Bot]).await);
    let server = start(pool).await;
    all_counted(pool).await;
    Friends {
        server,
        ann,
        bo,
        cy,
        dee,
        games,
    }
}

/// Every answer that could tell `reader` of `other`, and whether any does.
async fn hears_of(f: &Friends, reader: &Browser, other: &Browser) -> bool {
    let server = &f.server;
    let name = &other.username;
    let own = &reader.username;
    let quoted = format!("\"user\":\"{name}\"");
    let mut heard = Vec::new();
    for path in [
        "/api/stats/players".to_owned(),
        format!("/api/stats/players/{own}"),
    ] {
        let reply = reader.get(server.addr, &path).await;
        assert_eq!(reply.status, 200, "{path}");
        let text = reply.text();
        heard.push(text.contains(&quoted) || text.contains(&format!("\"holder\":\"{name}\"")));
    }
    let hidden = (404, "not_found".to_owned());
    for path in [
        format!("/api/stats/players/{name}"),
        format!("/api/stats/players/{name}?games=bots"),
        format!("/api/stats/between/{own}/{name}"),
        format!("/api/stats/between/{name}/{own}"),
    ] {
        let reply = reader.get(server.addr, &path).await;
        heard.push(reply.status == 200);
        if reply.status != 200 {
            assert_eq!((reply.status, reply.error_code()), hidden, "{path}");
            let nobody = reader.get(server.addr, "/api/stats/players/Nobody").await;
            assert_eq!(reply.text(), nobody.text(), "it reads as a name nobody has");
        }
    }
    let told = heard[0];
    assert!(
        heard.iter().all(|one| *one == told),
        "{own} of {name}: {heard:?}"
    );
    told
}

#[sqlx::test(migrations = false)]
async fn an_account_is_seen_by_those_it_finished_a_game_with_and_nobody_else(pool: PgPool) {
    let f = friends(&pool).await;
    let all = [&f.ann, &f.bo, &f.cy, &f.dee];
    let played = |one: &Browser, other: &Browser| {
        let pair = [one.username.as_str(), other.username.as_str()];
        !matches!(pair, ["Ann" | "Bo-", "Dee"] | ["Dee", "Ann" | "Bo-"])
    };
    for reader in all {
        for other in all.into_iter().filter(|other| other.id != reader.id) {
            let heard = hears_of(&f, reader, other).await;
            assert_eq!(
                heard,
                played(reader, other),
                "{} of {}",
                reader.username,
                other.username
            );
        }
    }
    let circle: StatsCircle = read(&f.server, &f.ann, "/api/stats/players").await;
    assert_eq!(players(&circle), ["Ann", "Bo-", "Cy-"]);
    assert!(circle.sharing);
    assert_eq!(
        (circle.players[0].games, circle.players[1].together),
        (2, 2)
    );
    // Any case finds the account, as at sign-in.
    let bo: PlayerStats = read(&f.server, &f.ann, "/api/stats/players/bO-").await;
    assert_eq!((bo.user.as_str(), bo.games, bo.waiting), ("Bo-", 2, 0));
}

#[sqlx::test(migrations = false)]
async fn hiding_takes_an_account_out_of_every_answer_until_it_shows_itself_again(pool: PgPool) {
    let f = friends(&pool).await;
    assert!(hears_of(&f, &f.ann, &f.bo).await);
    share(&f.server, &f.bo, false).await;
    let told: StatsSharing = read(&f.server, &f.bo, "/api/stats/sharing").await;
    assert!(!told.show);
    for reader in [&f.ann, &f.cy, &f.dee] {
        assert!(!hears_of(&f, reader, &f.bo).await, "{}", reader.username);
    }
    // A pair of others is still told; the hidden account still sees itself and the others.
    let pair: StatsBetween = read(&f.server, &f.ann, "/api/stats/between/Ann/Cy-").await;
    assert_eq!(pair.games, 1);
    let own: StatsCircle = read(&f.server, &f.bo, "/api/stats/players").await;
    assert_eq!(
        (players(&own), own.sharing),
        (vec!["Bo-", "Ann", "Cy-"], false)
    );
    // In a game they shared, its seat keeps the name and the place.
    let path = format!("/api/stats/games/{}", f.games[0]);
    let game: GameStats = read(&f.server, &f.ann, &path).await;
    assert_eq!(
        (game.seats[1].user.clone(), game.seats[1].values.len()),
        (None, 0)
    );
    assert!(game.seats[0].values.contains_key(&StatKey::LowestLife));
    assert_eq!(game.seats[1].name, "Seat 1");
    share(&f.server, &f.bo, true).await;
    assert!(hears_of(&f, &f.ann, &f.bo).await);
}

#[sqlx::test(migrations = false)]
async fn a_deleted_account_is_gone_and_its_seat_tells_nothing_even_if_it_hid(pool: PgPool) {
    let f = friends(&pool).await;
    share(&f.server, &f.bo, false).await;
    let body = json!({ "password": PASSWORD }).to_string();
    let reply =
        f.bo.send(f.server.addr, "DELETE", "/api/auth/account", &body, &[])
            .await;
    assert_eq!(reply.status, 204, "{}", reply.text());
    for reader in [&f.ann, &f.cy] {
        assert!(!hears_of(&f, reader, &f.bo).await);
    }
    let path = format!("/api/stats/games/{}", f.games[0]);
    let game: GameStats = read(&f.server, &f.ann, &path).await;
    assert!(game.seats[1].values.is_empty() && !game.seats[1].bot);
    // The other's own numbers stay as they were.
    let ann: PlayerStats = read(&f.server, &f.ann, "/api/stats/players/Ann").await;
    assert_eq!(ann.games, 2);
    assert_eq!(refused(&f.server, &f.bo, "/api/stats/players").await.0, 401);
}

#[sqlx::test(migrations = false)]
async fn a_game_is_told_to_its_seats_only(pool: PgPool) {
    let f = friends(&pool).await;
    let not_found = (404, "not_found".to_owned());
    for (game, seated) in [
        (0, [true, true, false, false]),
        (1, [true, true, true, false]),
        (2, [false, false, true, true]),
        (3, [true, false, false, false]),
    ] {
        let path = format!("/api/stats/games/{}", f.games[game]);
        for (browser, seated) in [&f.ann, &f.bo, &f.cy, &f.dee].into_iter().zip(seated) {
            if seated {
                let told: GameStats = read(&f.server, browser, &path).await;
                assert_eq!(told.game, f.games[game]);
            } else {
                assert_eq!(refused(&f.server, browser, &path).await, not_found);
            }
        }
    }
    for id in ["nonsense", "00000000-0000-4000-8000-000000000000"] {
        let path = format!("/api/stats/games/{id}");
        assert_eq!(refused(&f.server, &f.ann, &path).await, not_found);
    }
}

#[sqlx::test(migrations = false)]
async fn the_kinds_of_games_are_kept_apart(pool: PgPool) {
    let server = start(&pool).await;
    let ann = register(server.addr, "Ann", PASSWORD).await;
    let bo = register(server.addr, "Bo-", PASSWORD).await;
    store(&pool, 1, &[Account(&ann), Account(&bo)]).await;
    store(&pool, 2, &[Account(&ann), Guest]).await;
    store(&pool, 3, &[Account(&ann), Bot]).await;
    store(&pool, 4, &[Account(&ann), Bot, Bot]).await;
    store(&pool, 5, &[Account(&ann), Account(&bo), Bot]).await;
    // Nothing tells the server of games stored behind its back: they wait, but for one its first look after the start may
    // still find. Counted or waiting, each says of which kind it is.
    let count = async |which: &str| {
        let path = format!("/api/stats/players/Ann?games={which}");
        let stats: PlayerStats = read(&server, &ann, &path).await;
        stats.games + stats.waiting
    };
    assert_eq!((count("people").await, count("bots").await), (3, 2));
    let mut server = server;
    server.shutdown();
    server.finished().await.unwrap();
    let server = start(&pool).await;
    all_counted(&pool).await;
    for (which, games) in [("people", 3), ("bots", 2), ("delves", 0)] {
        let path = format!("/api/stats/players/Ann?games={which}");
        let stats: PlayerStats = read(&server, &ann, &path).await;
        assert_eq!((stats.games, stats.waiting), (games, 0), "{which}");
        assert_eq!(stats.games_by_kind.values().sum::<u32>(), 5);
    }
    let (status, _) = refused(&server, &ann, "/api/stats/players/Ann?games=all").await;
    assert_eq!(status, 400);
    let (status, _) = refused(&server, &ann, "/api/stats/between/Ann/Ann").await;
    assert_eq!(status, 400);
}

/// The stored games as they are, to show that counting changes nothing of them.
async fn stored(pool: &PgPool) -> String {
    sqlx::query_scalar(
        "SELECT md5(string_agg(row::text, '|' ORDER BY row::text)) FROM (
             SELECT g::text AS row FROM games g UNION ALL SELECT s::text FROM seats s
             UNION ALL SELECT e::text FROM game_events e) all_rows",
    )
    .fetch_one(pool)
    .await
    .unwrap()
}

#[sqlx::test(migrations = false)]
async fn older_games_are_counted_whatever_their_log_and_never_changed(pool: PgPool) {
    let mut server = start(&pool).await;
    let ann = register(server.addr, "Ann", PASSWORD).await;
    let bo = register(server.addr, "Bo-", PASSWORD).await;
    server.shutdown();
    server.finished().await.unwrap();
    let pair = [Account(&ann), Account(&bo)];
    let plain = store(&pool, 1, &pair).await;
    store_with(&pool, 2, &pair, |events| {
        events.insert(9, json!({ "type": "of_an_older_server" }));
    })
    .await;
    let cut = store_with(&pool, 3, &pair, |events| events.truncate(20)).await;
    let before = stored(&pool).await;
    server = start(&pool).await;
    all_counted(&pool).await;
    assert_eq!(stored(&pool).await, before);
    let rows: Vec<(i32, bool)> = sqlx::query_as(
        "SELECT f.skipped, f.failure IS NOT NULL FROM game_facts f JOIN games g ON g.id = f.game_id
         ORDER BY g.finished_at",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(rows, [(0, false), (1, false), (0, true)]);
    let ann_stats: PlayerStats = read(&server, &ann, "/api/stats/players/Ann").await;
    // The game that cannot be counted is not awaited either.
    assert_eq!((ann_stats.games, ann_stats.waiting), (2, 0));
    let path = format!("/api/stats/games/{cut}");
    assert_eq!(
        refused(&server, &ann, &path).await,
        (404, "not_found".to_owned())
    );

    // Facts of other definitions count for nothing and are counted again.
    let path = format!("/api/stats/games/{plain}");
    let first: GameStats = read(&server, &ann, &path).await;
    sqlx::query("UPDATE game_facts SET version = -1, turns = 999")
        .execute(&pool)
        .await
        .unwrap();
    let reply = ann.get(server.addr, &path).await;
    assert_eq!(
        (reply.status, reply.error_code().as_str()),
        (404, "not_counted")
    );
    assert_eq!(reply.header("retry-after"), Some("2"));
    let waiting: PlayerStats = read(&server, &ann, "/api/stats/players/Ann").await;
    assert_eq!((waiting.games, waiting.waiting), (0, 3));
    server.shutdown();
    server.finished().await.unwrap();
    server = start(&pool).await;
    all_counted(&pool).await;
    let again: GameStats = read(&server, &ann, &path).await;
    assert_eq!(again, first);
    assert_eq!(stored(&pool).await, before);
}

#[sqlx::test(migrations = false)]
async fn a_game_that_ends_is_counted_at_once(pool: PgPool) {
    let server = start(&pool).await;
    let ann = register(server.addr, "Ann", PASSWORD).await;
    let body = json!({ "format": "normal", "seats": [
        { "name": "Host", "deck": "mono-green" },
        { "name": "Friend", "deck": "mono-red" },
    ]});
    let (game, _) = ann.create_game(server.addr, &body).await;
    let path = format!("/api/stats/games/{game}");
    assert_eq!(
        refused(&server, &ann, &path).await,
        (404, "not_found".to_owned()),
        "nothing is told of a game before its end"
    );
    let handle = server.registry.handle(game.parse().unwrap()).unwrap();
    for seat in 0..2 {
        handle
            .send(PlayerId::from_index(seat), ClientMessage::Ready)
            .await
            .unwrap();
    }
    play_table(&handle, 2, 7).await;
    let told: GameStats = tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            let reply = ann.get(server.addr, &path).await;
            if reply.status == 200 {
                return serde_json::from_slice(&reply.body).unwrap();
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("the game was counted");
    assert_eq!(told.seats.iter().filter(|seat| seat.place == 1).count(), 1);
    let own: PlayerStats = read(&server, &ann, "/api/stats/players/Ann").await;
    assert_eq!(own.games, 1);
    assert_eq!(own.decks[0].name.as_deref(), Some("Mono Green Stompers"));
}

#[sqlx::test(migrations = false)]
async fn requests_are_limited_per_account(pool: PgPool) {
    let server = start_with(&pool, |config| {
        config.auth.limits.stats_requests_per_user = 3;
    })
    .await;
    let ann = register(server.addr, "Ann", PASSWORD).await;
    let bo = register(server.addr, "Bo-", PASSWORD).await;
    for path in ["players", "sharing", "players/Nobody"] {
        let reply = ann.get(server.addr, &format!("/api/stats/{path}")).await;
        assert_ne!(reply.status, 429, "{path}");
    }
    let reply = ann.get(server.addr, "/api/stats/players").await;
    assert_eq!(
        (reply.status, reply.error_code().as_str()),
        (429, "rate_limited")
    );
    assert!(reply.header("retry-after").is_some());
    assert_eq!(bo.get(server.addr, "/api/stats/players").await.status, 200);
}

#[rstest]
#[case::circle("players")]
#[case::player("players/Ann")]
#[case::between("between/Ann/Bo")]
#[case::game("games/00000000-0000-4000-8000-000000000000")]
#[case::sharing("sharing")]
#[tokio::test]
async fn without_a_database_there_are_no_statistics(#[case] path: &str) {
    let server = TestServer::start(bot_config()).await;
    let reply = net::get(server.addr, &format!("/api/stats/{path}")).await;
    assert_eq!(reply.status, 503, "{}", reply.text());
}

#[sqlx::test(migrations = false)]
async fn a_guest_reads_its_own_table_by_the_token_of_its_seat(pool: PgPool) {
    let server = start(&pool).await;
    let ann = register(server.addr, "Ann", PASSWORD).await;
    let body = json!({ "format": "normal", "seats": [
        { "name": "Host", "deck": "mono-green" },
        { "name": "Friend", "deck": "mono-red" },
    ]});
    let (game, tokens) = ann.create_game(server.addr, &body).await;
    let (other, strangers) = ann.create_game(server.addr, &body).await;
    let path = format!("/api/stats/games/{game}");
    let asks = async |token: &str| {
        let bearer = net::lobby::bearer(token);
        let headers = [("Authorization", bearer.as_str())];
        net::request(server.addr, "GET", &path, &headers, b"").await
    };
    assert_eq!(asks(&tokens[1]).await.status, 404, "nothing before its end");
    let handle = server.registry.handle(game.parse().unwrap()).unwrap();
    play_table(&handle, 2, 7).await;
    all_counted_of(&pool, &game).await;

    // The guest sees itself and the host, who shows its numbers, and is told no more once the host hides them.
    for (show, open) in [(true, [true, true]), (false, [false, true])] {
        share(&server, &ann, show).await;
        let reply = asks(&tokens[1]).await;
        assert_eq!(reply.status, 200, "{}", reply.text());
        let told: GameStats = serde_json::from_slice(&reply.body).unwrap();
        assert_eq!(told.game, game);
        let seen: Vec<bool> = told
            .seats
            .iter()
            .map(|seat| !seat.values.is_empty())
            .collect();
        assert_eq!(seen, open);
        assert_eq!(told.seats[1].user, None);
    }
    for token in [strangers[1].as_str(), "nonsense", &"a".repeat(43)] {
        let reply = asks(token).await;
        assert_eq!(
            (reply.status, reply.error_code().as_str()),
            (404, "not_found")
        );
    }
    drop(other);
}

/// Waits until `game` is counted.
async fn all_counted_of(pool: &PgPool, game: &str) {
    let counted = "SELECT count(*) FROM game_facts WHERE game_id = $1::uuid AND version > 0";
    for _ in 0..1000 {
        let found: i64 = sqlx::query_scalar(counted)
            .bind(game)
            .fetch_one(pool)
            .await
            .unwrap();
        if found == 1 {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("the game was never counted");
}

#[sqlx::test(migrations = false)]
async fn one_answer_holds_what_the_circle_is_told_one_by_one(pool: PgPool) {
    let f = friends(&pool).await;
    for reader in [&f.ann, &f.bo, &f.cy, &f.dee] {
        let all: CircleStats = read(&f.server, reader, "/api/stats/circle").await;
        let circle: StatsCircle = read(&f.server, reader, "/api/stats/players").await;
        assert_eq!(all.circle, circle);
        assert_eq!(all.players.len(), circle.players.len());
        for (player, told) in circle.players.iter().zip(&all.players) {
            let path = format!("/api/stats/players/{}", player.user);
            let alone: PlayerStats = read(&f.server, reader, &path).await;
            assert_eq!(*told, alone);
        }
    }
    share(&f.server, &f.bo, false).await;
    let all: CircleStats = read(&f.server, &f.ann, "/api/stats/circle").await;
    assert!(
        all.players
            .iter()
            .all(|player| player.user != f.bo.username)
    );
}

#[sqlx::test(migrations = false)]
async fn nobody_signed_in_gets_no_numbers_and_a_wrong_switch_changes_nothing(pool: PgPool) {
    let server = start(&pool).await;
    for path in [
        "players",
        "circle",
        "players/Ann",
        "between/Ann/Bo",
        "games/x",
        "sharing",
    ] {
        let reply = net::get(server.addr, &format!("/api/stats/{path}")).await;
        assert_eq!(reply.status, 401, "{path}");
    }
    let ann = register(server.addr, "Ann", PASSWORD).await;
    for body in ["{}", r#"{"show":"no"}"#, r#"{"show":false,"to":"all"}"#] {
        let reply = ann.put(server.addr, "/api/stats/sharing", body).await;
        assert_eq!(reply.status, 400, "{body}");
    }
    let told: StatsSharing = read(&server, &ann, "/api/stats/sharing").await;
    assert!(told.show);
}

/// Prints how long the largest answers take with 1,000 counted games of six accounts, first with nothing in memory:
/// `cargo test -p mtg-server --test it pg_stats::bench -- --ignored --nocapture` (add `--release` for real numbers).
#[ignore = "a measurement, not a check"]
#[sqlx::test(migrations = false)]
async fn bench_of_a_thousand_games(pool: PgPool) {
    let mut server = start(&pool).await;
    let mut circle = Vec::new();
    for name in ["Ann", "Bo-", "Cy-", "Dee", "Eve", "Fay"] {
        circle.push(register(server.addr, name, PASSWORD).await);
    }
    server.shutdown();
    server.finished().await.unwrap();
    for day in 0..10 {
        let at = usize::try_from(day).unwrap();
        let seats: Vec<Holder<'_>> = (0..4)
            .map(|seat| Account(&circle[(at + seat) % 6]))
            .collect();
        store(&pool, day, &seats).await;
    }
    server = start(&pool).await;
    all_counted(&pool).await;
    server.shutdown();
    server.finished().await.unwrap();
    for table in [
        "INSERT INTO games (id, status, recipe, result, finished_at)
         SELECT md5(g.id::text || n)::uuid, g.status, g.recipe, g.result, g.finished_at + n * interval '1 hour'
         FROM games g, generate_series(1, 99) n",
        "INSERT INTO seats (game_id, seat, name, state, token_digest, user_id)
         SELECT md5(s.game_id::text || n)::uuid, s.seat, s.name, s.state, s.token_digest, s.user_id
         FROM seats s, generate_series(1, 99) n",
        "INSERT INTO game_facts (game_id, version, kind, turns)
         SELECT md5(f.game_id::text || n)::uuid, f.version, f.kind, f.turns
         FROM game_facts f, generate_series(1, 99) n",
        "INSERT INTO seat_facts (game_id, seat, bot, deck, deck_public, facts)
         SELECT md5(f.game_id::text || n)::uuid, f.seat, f.bot, f.deck, f.deck_public, f.facts
         FROM seat_facts f, generate_series(1, 99) n",
        "ANALYZE",
    ] {
        sqlx::query(table).execute(&pool).await.unwrap();
    }
    server = start(&pool).await;
    for path in [
        "/api/stats/players",
        "/api/stats/players/Bo-",
        "/api/stats/between/Ann/Bo-",
    ] {
        let mut took = Vec::new();
        for _ in 0..5 {
            let began = std::time::Instant::now();
            let reply = circle[0].get(server.addr, path).await;
            took.push(began.elapsed().as_secs_f64() * 1000.0);
            assert_eq!(reply.status, 200, "{}", reply.text());
            if took.len() == 5 {
                let zipped = request_size(&server, &circle[0], path).await;
                println!(
                    "{path}: {took:.1?} ms, {} bytes, {zipped} zipped",
                    reply.body.len()
                );
            }
        }
    }
}

/// How many bytes the answer to `path` has in gzip.
async fn request_size(server: &TestServer, browser: &Browser, path: &str) -> usize {
    let gzip = [("Accept-Encoding", "gzip")];
    browser
        .send(server.addr, "GET", path, "", &gzip)
        .await
        .body
        .len()
}
