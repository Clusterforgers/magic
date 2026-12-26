//! Goal: the best moments of a player over their games of a kind: each belongs to the seat they held and stands in the
//! head of that game's replay, the best first, no game and no kind crowding out the others, the end of a game only as
//! the hit that brought it; read by those who see the player's statistics and nobody else; the moments of films older
//! than the list are listed after a start. What people showed the table stands in the replay's head at the step it was
//! made, in order, and nothing shown after the end does.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeMap;
use std::time::Duration;

use mtg_core::ids::PlayerId;
use mtg_protocol::chat::ChatWho;
use mtg_protocol::rest::{BestMoments, MomentKind, ReplayHead};
use mtg_protocol::{ClientMessage, ServerMessage};
use mtg_server::{DeckRef, GameRecipe, migrate};
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

use crate::common::bot::{Bot, drive};
use crate::common::ended;
use crate::net::{Browser, PASSWORD, TestServer, bot_config, open, register};

async fn start(pool: &PgPool) -> TestServer {
    migrate(pool).await.unwrap();
    let mut config = bot_config();
    config.auth.limits.register_per_ip = 10_000;
    TestServer::start_on(pool.clone(), config).await
}

/// Stores a finished duel of two accounts.
async fn store(pool: &PgPool, day: u32, seats: [&Browser; 2]) -> String {
    let decks = ["mono-green", "mono-red"].map(|id| DeckRef::Demo { id: id.to_owned() });
    let recipe = GameRecipe::normal(u64::from(day), decks);
    let stored = serde_json::to_value(&recipe).unwrap();
    let users = seats.map(|seat| Some(seat.id.parse::<Uuid>().unwrap()));
    let played = ended::played(&recipe, u64::from(day));
    ended::insert(pool, day, stored, &users, played).await
}

/// Waits until `query`, a count, answers `wanted`.
async fn until(pool: &PgPool, query: &'static str, wanted: i64) {
    tokio::time::timeout(Duration::from_mins(2), async {
        while sqlx::query_scalar::<_, i64>(query)
            .fetch_one(pool)
            .await
            .unwrap()
            != wanted
        {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .expect(query);
}

const LISTED: &str =
    "SELECT count(*) FROM game_films f JOIN game_facts USING (game_id) WHERE f.listed";

async fn best(server: &TestServer, reader: &Browser, of: &str) -> BestMoments {
    let path = format!("/api/stats/players/{of}/moments");
    let reply = reader.get(server.addr, &path).await;
    assert_eq!(reply.status, 200, "{}", reply.text());
    serde_json::from_slice(&reply.body).unwrap()
}

async fn head(server: &TestServer, who: &Browser, game: &str) -> ReplayHead {
    let path = format!("/api/games/{game}/replay/head");
    let reply = who.get(server.addr, &path).await;
    assert_eq!(reply.status, 200, "{}", reply.text());
    serde_json::from_slice(&reply.body).unwrap()
}

#[sqlx::test(migrations = false)]
async fn the_best_moments_of_a_player_come_from_all_their_games(pool: PgPool) {
    let server = start(&pool).await;
    let ann = register(server.addr, "Ann", PASSWORD).await;
    let bo = register(server.addr, "Bob", PASSWORD).await;
    let cy = register(server.addr, "Cyd", PASSWORD).await;
    // Ann sits first in one half of the games and second in the other.
    let mut seat_of = BTreeMap::new();
    for day in 1..=8 {
        let first = day % 2 == 0;
        let seats = if first { [&ann, &bo] } else { [&bo, &ann] };
        seat_of.insert(store(&pool, day, seats).await, usize::from(!first));
    }
    drop(server);
    let server = start(&pool).await;
    until(&pool, LISTED, 8).await;

    let told = best(&server, &ann, "Ann").await;
    assert!(told.moments.len() > 2, "{told:?}");
    let mut worth = Vec::new();
    for one in &told.moments {
        assert_eq!(one.moment.seat, PlayerId::from_index(seat_of[&one.game]));
        assert!(
            head(&server, &ann, &one.game)
                .await
                .moments
                .contains(&one.moment)
        );
        assert_eq!(one.names.len(), 2);
        let same = |of: &dyn Fn(&&mtg_protocol::rest::BestMoment) -> bool| {
            told.moments.iter().filter(of).count()
        };
        assert!(same(&|other| other.game == one.game) <= 2);
        assert!(same(&|other| other.moment.kind == one.moment.kind) <= 2);
        worth.push(match (one.moment.kind, one.moment.amount) {
            (MomentKind::End, amount) => (40 + amount.expect("a hit ended it")).min(95),
            _ => one.moment.weight,
        });
    }
    assert!(worth.is_sorted_by(|one, next| one >= next), "{worth:?}");

    // Bo met Ann and reads the same; Cy met nobody and learns nothing.
    assert_eq!(best(&server, &bo, "Ann").await, told);
    let refused = cy.get(server.addr, "/api/stats/players/Ann/moments").await;
    let nobody = cy.get(server.addr, "/api/stats/players/Zed/moments").await;
    assert_eq!((refused.status, refused.text()), (404, nobody.text()));
    let bots = ann
        .get(server.addr, "/api/stats/players/Ann/moments?games=bots")
        .await;
    assert_eq!(bots.text(), r#"{"moments":[]}"#);

    // Films that are older than the list.
    drop(server);
    for change in [
        "DELETE FROM game_moments",
        "UPDATE game_films SET listed = false",
    ] {
        sqlx::query(change).execute(&pool).await.unwrap();
    }
    let server = start(&pool).await;
    until(&pool, LISTED, 8).await;
    assert_eq!(best(&server, &ann, "Ann").await, told);
}

#[sqlx::test(migrations = false)]
async fn what_was_shown_to_the_table_stands_in_the_replay(pool: PgPool) {
    let server = start(&pool).await;
    let ann = register(server.addr, "Ann", PASSWORD).await;
    let eve = register(server.addr, "Eve", PASSWORD).await;
    let body = json!({ "format": "normal", "seats": [
        { "name": "Ann", "deck": "mono-green" },
        { "name": "Bob", "deck": "mono-red" },
    ]});
    let (game, tokens) = ann.create_game(server.addr, &body).await;
    let path = format!("/ws/{game}/{}", tokens[0]);
    let mut socket = open(server.addr, &path, &[("Cookie", &ann.cookie)]).await;
    socket.welcome(&game).await;
    let react = |emoji: &str| ClientMessage::TableReact {
        emoji: emoji.to_owned(),
        about: None,
    };
    // Nothing of the lobby is kept.
    socket.send(&react("😴")).await;
    let handle = server.registry.handle(game.parse().unwrap()).unwrap();
    let mut bots = Vec::new();
    for seat in 0..2 {
        bots.push(Bot::join(&handle, seat, 5).await);
    }
    for bot in &bots {
        handle.send(bot.seat, ClientMessage::Ready).await.unwrap();
    }
    assert_eq!(drive(&mut bots, &handle, 10).await, None);
    // The bots took the seats over, so somebody who watches reacts, each time at a standstill further on.
    let path = format!("/ws/{game}/watch");
    let mut watching = open(server.addr, &path, &[("Cookie", &eve.cookie)]).await;
    watching.welcome(&game).await;
    let shown = ["🔥", "😂", "🔥"];
    for (times, emoji) in shown.into_iter().enumerate() {
        watching.send(&react(emoji)).await;
        while !matches!(watching.message().await, ServerMessage::TableReacted { .. }) {}
        // An answer held back is asked for again.
        for bot in &mut bots {
            bot.rejoin(&handle).await;
        }
        let answers = 10 * (times + 2);
        assert_eq!(drive(&mut bots, &handle, answers).await, None);
    }
    for bot in &mut bots {
        bot.rejoin(&handle).await;
    }
    assert!(drive(&mut bots, &handle, usize::MAX).await.is_some());

    let head = head(&server, &ann, &game).await;
    let told: Vec<&str> = head
        .reactions
        .iter()
        .map(|one| one.emoji.as_str())
        .collect();
    assert_eq!(told, shown);
    assert!(head.reactions.iter().all(|one| one.step < head.total
        && one.by.name == "Eve"
        && one.by.who == ChatWho::Watcher(0)));
    assert!(
        head.reactions
            .is_sorted_by(|one, next| one.step < next.step)
    );
}
