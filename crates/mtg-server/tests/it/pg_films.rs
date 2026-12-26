//! Goal: a finished game is watched from its film: one is stored as the game ends, for every seat and the table without hands, and serves the same pages whatever became of the deck, the log and the server since, the game's end never waiting for it; a game without one is folded once when somebody asks, all pages at once however many ask, or in the background after a start while nobody plays, under the cards of today where its own are gone, and says so; where the log stops folding the replay ends and tells why; a game of which nothing folds has none and My games says so; every committed film of an older format is served as today's types and folds to its end.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::io::Read as _;
use std::path::Path;
use std::time::Duration;

use crate::common::bot::{Bot, play_table};
use crate::common::ended;
use crate::net::{Browser, PASSWORD, Reply, TestServer, bot_config, register};
use flate2::read::GzDecoder;
use flate2::write::ZlibEncoder;
use mtg_core::ids::PlayerId;
use mtg_engine::zones::Zone;
use mtg_protocol::film::FILM_FORMAT;
use mtg_protocol::rest::{MomentKind, ReplayHead, ReplaySource};
use mtg_protocol::{ClientMessage, Replay, StateView};
use mtg_server::{DeckRef, GameId, GameRecipe, migrate};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

/// A fingerprint of no deck.
const OTHER: &str = "v1:0000000000000000000000000000000000000000000000000000000000000000";

async fn start(pool: &PgPool) -> TestServer {
    migrate(pool).await.unwrap();
    let mut config = bot_config();
    config.auth.limits.register_per_ip = 10_000;
    TestServer::start_on(pool.clone(), config).await
}

/// The recipe of a game of two built-in decks with the fingerprints of its cards.
fn recipe(seed: u64) -> GameRecipe {
    let decks = ["mono-green", "mono-red"].map(|id| DeckRef::Demo { id: id.to_owned() });
    GameRecipe::normal(seed, decks).with_fingerprints().unwrap()
}

/// The stored form of `recipe` once its first deck changed.
fn changed(recipe: &GameRecipe) -> Value {
    let mut stored = serde_json::to_value(recipe).unwrap();
    stored["fingerprints"][0] = json!(OTHER);
    stored
}

/// The holders of two seats: `browser`'s account and a guest.
fn beside_a_guest(browser: &Browser) -> [Option<Uuid>; 2] {
    [Some(browser.id.parse().unwrap()), None]
}

/// Page `page` of the replay of `game` seen as `seat` says.
async fn page(server: &TestServer, who: &Browser, game: &str, seat: &str, page: usize) -> Reply {
    let path = format!("/api/games/{game}/replay?seat={seat}&page={page}");
    who.get(server.addr, &path).await
}

/// The whole replay of `game` seen as `seat` says.
async fn whole(server: &TestServer, who: &Browser, game: &str, seat: &str) -> Replay {
    let first = page(server, who, game, seat, 0).await;
    assert_eq!(first.status, 200, "{}", first.text());
    let mut replay: Replay = serde_json::from_slice(&first.body).unwrap();
    for number in 1.. {
        if replay.steps.len() >= replay.total as usize {
            break;
        }
        let next = page(server, who, game, seat, number).await;
        assert_eq!(next.status, 200, "{}", next.text());
        let mut next: Replay = serde_json::from_slice(&next.body).unwrap();
        assert_eq!(next.first as usize, replay.steps.len());
        replay.steps.append(&mut next.steps);
    }
    assert_eq!(replay.steps.len(), replay.total as usize);
    replay
}

async fn head(server: &TestServer, who: &Browser, game: &str) -> ReplayHead {
    let reply = who
        .get(server.addr, &format!("/api/games/{game}/replay/head"))
        .await;
    assert_eq!(reply.status, 200, "{}", reply.text());
    serde_json::from_slice(&reply.body).unwrap()
}

/// The view after the last step.
fn end_of(replay: &Replay) -> StateView {
    let mut view = StateView::from_first_batch(&replay.steps[0]).unwrap();
    for step in &replay.steps[1..] {
        view.apply(step);
    }
    view
}

/// The films stored now: each game with its source, its steps and how many pages it has.
async fn films(pool: &PgPool) -> Vec<(Uuid, String, i64, i64)> {
    sqlx::query_as(
        "SELECT f.game_id, f.source, f.steps::int8, count(p.page) FROM game_films f
         LEFT JOIN game_film_pages p USING (game_id) GROUP BY f.game_id ORDER BY f.game_id",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

/// Waits until `count` films are stored.
async fn filmed(pool: &PgPool, count: usize) -> Vec<(Uuid, String, i64, i64)> {
    tokio::time::timeout(Duration::from_mins(1), async {
        loop {
            let films = films(pool).await;
            if films.len() >= count {
                return films;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("the films were made")
}

/// Whether My games of `who` offers a replay of `game`.
async fn offered(server: &TestServer, who: &Browser, game: &str) -> bool {
    let games = who.games(server.addr).await;
    let row = games.iter().find(|row| row["game"] == game).unwrap();
    assert_eq!(row["status"], "finished");
    row.get("replay").is_some_and(|replay| replay == true)
}

#[sqlx::test(migrations = false)]
async fn a_game_that_ends_is_kept_as_a_film_that_needs_nothing_else(pool: PgPool) {
    let mut server = start(&pool).await;
    let ann = register(server.addr, "Ann", PASSWORD).await;
    let body = json!({ "format": "normal", "seats": [
        { "name": "Ann", "deck": "mono-green" },
        { "name": "Bo", "deck": "mono-red" },
    ]});
    let (game, _) = ann.create_game(server.addr, &body).await;
    let id: GameId = game.parse().unwrap();
    assert_eq!(films(&pool).await, []);
    play_table(&server.registry.handle(id).unwrap(), 2, 5).await;
    // Watched while it may still be made.
    let seats = [
        whole(&server, &ann, &game, "0").await,
        whole(&server, &ann, &game, "1").await,
    ];
    let film = filmed(&pool, 1).await.remove(0);
    let total = i64::from(seats[0].total);
    assert_eq!(
        (film.1.as_str(), film.2, film.3),
        ("recorded", total, 3 * ((total + 49) / 50))
    );
    let told = head(&server, &ann, &game).await;
    assert_eq!(told.seat, Some(PlayerId::from_index(0)));
    assert_eq!((told.total, &told.names), (seats[0].total, &seats[0].names));
    assert_eq!(
        (told.result, told.source),
        (seats[0].result, ReplaySource::Recorded)
    );
    assert_eq!(told.cut_short, None);
    let last = told.moments.last().unwrap();
    assert_eq!((last.kind, last.to), (MomentKind::End, told.total - 1));
    assert!(told.turns.len() > 3 && told.life.len() == 2);
    let end = end_of(&seats[1]);
    for (seat, life) in told.life.iter().enumerate() {
        assert_eq!(life.last().unwrap().life, end.table.players[seat].life);
    }

    // The deck changes, the log goes, the server is another one.
    let broken =
        "UPDATE games SET recipe = jsonb_set(recipe, '{fingerprints,0}', to_jsonb($1::text))";
    sqlx::query(broken)
        .bind(OTHER)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM game_events")
        .execute(&pool)
        .await
        .unwrap();
    server.shutdown();
    server.finished().await.unwrap();
    server = start(&pool).await;
    assert!(offered(&server, &ann, &game).await);
    for (seat, before) in seats.iter().enumerate() {
        assert_eq!(
            whole(&server, &ann, &game, &seat.to_string()).await,
            *before
        );
    }
    assert_eq!(head(&server, &ann, &game).await, told);

    let table = whole(&server, &ann, &game, "table").await;
    assert_eq!(table.viewer, PlayerId::from_index(2));
    assert!(
        table
            .steps
            .iter()
            .flat_map(|step| &step.objects)
            .all(|object| { !matches!(object.zone, Zone::Hand(_)) || object.name.is_empty() })
    );
    assert_eq!(films(&pool).await.len(), 1);
}

#[sqlx::test(migrations = false)]
async fn a_game_without_a_film_is_folded_once_for_all_who_ask(pool: PgPool) {
    let mut server = start(&pool).await;
    let ann = register(server.addr, "Ann", PASSWORD).await;
    let recipe = recipe(3);
    let game = ended::insert(
        &pool,
        1,
        changed(&recipe),
        &beside_a_guest(&ann),
        ended::played(&recipe, 3),
    )
    .await;
    assert!(
        offered(&server, &ann, &game).await,
        "it can still be folded"
    );
    let asked = tokio::join!(
        whole(&server, &ann, &game, "0"),
        whole(&server, &ann, &game, "0"),
        whole(&server, &ann, &game, "1"),
        head(&server, &ann, &game),
    );
    assert_eq!(asked.0, asked.1);
    assert_eq!(asked.0.total, asked.2.total);
    assert_eq!(
        (asked.3.total, asked.3.source),
        (asked.0.total, ReplaySource::Rebuilt)
    );
    assert_eq!(asked.3.cut_short, None);
    let film = filmed(&pool, 1).await;
    assert_eq!(film[0].1, "rebuilt");

    // Asked again it is read and not made anew.
    let made = "SELECT made_at::text FROM game_films";
    let first: String = sqlx::query_scalar(made).fetch_one(&pool).await.unwrap();
    server.shutdown();
    server.finished().await.unwrap();
    server = start(&pool).await;
    assert_eq!(whole(&server, &ann, &game, "0").await, asked.0);
    let again: String = sqlx::query_scalar(made).fetch_one(&pool).await.unwrap();
    assert_eq!(again, first);
}

#[sqlx::test(migrations = false)]
async fn the_games_without_a_film_are_filmed_after_a_start(pool: PgPool) {
    let mut server = start(&pool).await;
    let ann = register(server.addr, "Ann", PASSWORD).await;
    server.shutdown();
    server.finished().await.unwrap();
    // One whose cards are as they were, as after a stop in the middle of its film; one whose deck changed; one whose log
    // starts no game.
    let mut games = Vec::new();
    for (day, change) in [(1, false), (2, true), (3, true)] {
        let recipe = recipe(day);
        let stored = if change {
            changed(&recipe)
        } else {
            serde_json::to_value(&recipe).unwrap()
        };
        let mut log = ended::played(&recipe, day);
        if day == 3 {
            log.0[0] = json!({ "Nonsense": 1 });
        }
        let day = u32::try_from(day).unwrap();
        games.push(ended::insert(&pool, day, stored, &beside_a_guest(&ann), log).await);
    }
    server = start(&pool).await;
    let films = filmed(&pool, 3).await;
    let kept = |game: &str| {
        let film = films
            .iter()
            .find(|film| film.0.to_string() == game)
            .unwrap();
        (film.1.as_str(), film.2 > 0, film.3 > 0)
    };
    assert_eq!(kept(&games[0]), ("recorded", true, true));
    assert_eq!(kept(&games[1]), ("rebuilt", true, true));
    assert_eq!(kept(&games[2]), ("rebuilt", false, false));
    for (game, replay) in games.iter().zip([true, true, false]) {
        assert_eq!(offered(&server, &ann, game).await, replay);
        let status = if replay { 200 } else { 404 };
        assert_eq!(page(&server, &ann, game, "0", 0).await.status, status);
        let head = format!("/api/games/{game}/replay/head");
        assert_eq!(ann.get(server.addr, &head).await.status, status);
    }
    let detail: String = sqlx::query_scalar("SELECT detail FROM game_films WHERE steps = 0")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(detail.contains("does not decode"), "{detail}");
}

#[sqlx::test(migrations = false)]
async fn nothing_is_filmed_unasked_while_somebody_plays(pool: PgPool) {
    const OLD: usize = 12;
    let mut server = start(&pool).await;
    let ann = register(server.addr, "Ann", PASSWORD).await;
    server.shutdown();
    server.finished().await.unwrap();
    let recipe = recipe(6);
    let log = ended::played(&recipe, 6);
    let mut oldest = String::new();
    for day in (1..=OLD).rev() {
        let day = u32::try_from(day).unwrap();
        let users = beside_a_guest(&ann);
        oldest = ended::insert(&pool, day, changed(&recipe), &users, log.clone()).await;
    }
    server = start(&pool).await;
    let body = json!({ "format": "normal", "seats": [
        { "name": "Ann", "deck": "mono-green" },
        { "name": "Bo", "deck": "mono-red" },
    ]});
    let (game, _) = ann.create_game(server.addr, &body).await;
    let table = server.registry.handle(game.parse().unwrap()).unwrap();
    let mut players = Vec::new();
    for seat in 0..2 {
        players.push(Bot::join(&table, seat, 1).await);
    }
    for player in &players {
        table.send(player.seat, ClientMessage::Ready).await.unwrap();
    }
    // What was all but done as the game began may still be stored.
    tokio::time::sleep(Duration::from_millis(700)).await;
    let before = films(&pool).await.len();
    assert!(
        before < OLD - 1,
        "{before} were filmed before the game began"
    );
    tokio::time::sleep(Duration::from_millis(1_500)).await;
    assert_eq!(films(&pool).await.len(), before);
    // One that is asked for does not wait.
    assert_eq!(page(&server, &ann, &oldest, "0", 0).await.status, 200);
    assert_eq!(filmed(&pool, before + 1).await.len(), before + 1);
}

#[sqlx::test(migrations = false)]
async fn a_replay_ends_where_the_log_stops_folding(pool: PgPool) {
    let server = start(&pool).await;
    let ann = register(server.addr, "Ann", PASSWORD).await;
    let recipe = recipe(4);
    let stored = serde_json::to_value(&recipe).unwrap();
    let users = beside_a_guest(&ann);
    let log = ended::played(&recipe, 4);
    let mut torn = log.clone();
    let half = torn.0.len() / 2;
    torn.0[half] = json!({ "Nonsense": 1 });
    let good = ended::insert(&pool, 1, stored.clone(), &users, log).await;
    let bad = ended::insert(&pool, 2, stored, &users, torn).await;
    let good = whole(&server, &ann, &good, "1").await;
    let short = whole(&server, &ann, &bad, "1").await;
    assert!(short.total > 5 && short.total < good.total);
    assert_eq!(short.steps, good.steps[..short.steps.len()]);
    let told = head(&server, &ann, &bad).await;
    assert_eq!(
        (told.total, told.source),
        (short.total, ReplaySource::Rebuilt)
    );
    assert!(told.cut_short.unwrap().contains("cannot be followed"));
    assert!(told.turns.iter().all(|turn| turn.step < short.total));
    let past = (short.total as usize).div_ceil(50);
    assert_eq!(page(&server, &ann, &bad, "1", past).await.status, 404);
    assert!(offered(&server, &ann, &bad).await);
}

/// A film as a server of `format` stored it: `{format, steps, head, pages}`, the pages of each viewer in order.
fn committed(format: u32) -> Value {
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../mtg-protocol/tests/fixtures/films")
        .join(format!("format-{format}.json.gz"));
    let packed = std::fs::read(&file).unwrap_or_else(|_| {
        panic!("no film of format {format}: run MTG_UPDATE_FILM=1 cargo test -p mtg-server --lib films::")
    });
    let mut json = String::new();
    GzDecoder::new(&packed[..])
        .read_to_string(&mut json)
        .unwrap();
    serde_json::from_str(&json).unwrap()
}

#[sqlx::test(migrations = false)]
async fn a_film_of_every_format_is_served_as_todays_and_folds_to_its_end(pool: PgPool) {
    let server = start(&pool).await;
    let ann = register(server.addr, "Ann", PASSWORD).await;
    for format in 1..=FILM_FORMAT {
        let film = committed(format);
        assert_eq!(film["format"], json!(format));
        let pages: Vec<Vec<Value>> = serde_json::from_value(film["pages"].clone()).unwrap();
        let seats = pages.len() - 1;
        // Neither its recipe nor its log is of any use.
        let mut users = vec![None; seats];
        users[..2].copy_from_slice(&beside_a_guest(&ann));
        let result = json!({ "Winner": 0 });
        let game = ended::insert(&pool, format, json!({}), &users, (Vec::new(), result)).await;
        sqlx::query(
            "INSERT INTO game_films (game_id, format, source, steps, head)
             VALUES ($1::text::uuid, $2, 'recorded', $3, $4)",
        )
        .bind(&game)
        .bind(i32::try_from(format).unwrap())
        .bind(i32::try_from(film["steps"].as_i64().unwrap()).unwrap())
        .bind(&film["head"])
        .execute(&pool)
        .await
        .unwrap();
        for (viewer, pages) in pages.iter().enumerate() {
            for (number, page) in pages.iter().enumerate() {
                let mut packer = ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
                serde_json::to_writer(&mut packer, page).unwrap();
                sqlx::query("INSERT INTO game_film_pages VALUES ($1::text::uuid, $2, $3, $4)")
                    .bind(&game)
                    .bind(i32::try_from(viewer).unwrap())
                    .bind(i32::try_from(number).unwrap())
                    .bind(packer.finish().unwrap())
                    .execute(&pool)
                    .await
                    .unwrap();
            }
        }
        let told = head(&server, &ann, &game).await;
        assert!(told.total > 0 && !told.turns.is_empty());
        for viewer in 0..=seats {
            let seat = if viewer == seats {
                "table".to_owned()
            } else {
                viewer.to_string()
            };
            let end = end_of(&whole(&server, &ann, &game, &seat).await);
            assert_eq!(end.table.viewer, PlayerId::from_index(viewer));
            assert!(end.table.result.is_some(), "the game is over at the end");
            for (seat, life) in told.life.iter().enumerate() {
                assert_eq!(life.last().unwrap().life, end.table.players[seat].life);
            }
        }
    }
}
