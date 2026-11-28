//! Goal: a risky relic is a party vote end to end on Postgres: the asker's pick opens it with its clock, every hero
//! sees it, the bot ally votes at once, the other player's vote closes it with the result in the chronicle; a vote
//! with none open is refused; and a vote whose clock ran out closes with the silent player abstaining.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use crate::{net, pg_commander};

use net::{Browser, PASSWORD, Reply, TestServer, register, request};
use serde_json::{Value, json};
use sqlx::PgPool;

async fn call(
    server: &TestServer,
    method: &str,
    path: &str,
    who: &Browser,
    body: Option<Value>,
) -> Reply {
    let mut headers: Vec<(&str, &str)> = vec![("Cookie", who.cookie.as_str())];
    let body = body.map_or_default(|b| b.to_string());
    if !body.is_empty() {
        headers.push(("Content-Type", "application/json"));
    }
    request(server.addr, method, path, &headers, body.as_bytes()).await
}

async fn act(server: &TestServer, id: &str, who: &Browser, action: Value) -> Reply {
    call(
        server,
        "POST",
        &format!("/api/delves/{id}/act"),
        who,
        Some(action),
    )
    .await
}

async fn read(server: &TestServer, id: &str, who: &Browser) -> Value {
    let reply = call(server, "GET", &format!("/api/delves/{id}"), who, None).await;
    assert_eq!(reply.status, 200, "{}", reply.text());
    reply.json()
}

async fn append(pool: &PgPool, id: &str, event: Value) {
    sqlx::query(
        "INSERT INTO delve_events (delve_id, seq, event)
         SELECT $1, COALESCE(MAX(seq) + 1, 0), $2 FROM delve_events WHERE delve_id = $1",
    )
    .bind(id.parse::<uuid::Uuid>().unwrap())
    .bind(event)
    .execute(pool)
    .await
    .unwrap();
}

/// A run of `host`, `guest` and a bot ally on seed `seed`, its first boss beaten: the loot waits. Gives its id.
async fn looted(
    server: &TestServer,
    pool: &PgPool,
    host: &Browser,
    guest: &Browser,
    seed: u64,
) -> String {
    let body = json!({"heat": 0, "seed": format!("{seed:X}")});
    let created = call(server, "POST", "/api/delves", host, Some(body))
        .await
        .json();
    let id = created["id"].as_str().unwrap().to_owned();
    let code = created["code"].as_str().unwrap();
    let joined = call(
        server,
        "POST",
        &format!("/api/delves/join/{code}"),
        guest,
        None,
    )
    .await;
    assert_eq!(joined.status, 200, "{}", joined.text());
    let bot = act(
        server,
        &id,
        host,
        json!({"kind": "add_bot", "level": "Normal"}),
    )
    .await;
    assert_eq!(bot.status, 200, "{}", bot.text());
    for hero in 0..3 {
        let who = if hero == 1 { guest } else { host };
        let deck = pg_commander::on(pg_commander::BEAST);
        let choose = json!({"kind": "choose_deck", "hero": hero, "deck": deck});
        assert_eq!(act(server, &id, who, choose).await.status, 200);
    }
    assert_eq!(
        act(server, &id, host, json!({"kind": "start"}))
            .await
            .status,
        200
    );
    append(
        pool,
        &id,
        json!({"FightEnded": {"won": true, "lives": [38, 38, 38], "spirits": []}}),
    )
    .await;
    id
}

/// The index of the first risky relic the host's first offer holds, if any.
fn risky_at(view: &Value, risky: &[String]) -> Option<usize> {
    view["run"]["heroes"][0]["offers"][0]["Relics"]["relics"]
        .as_array()?
        .iter()
        .position(|id| risky.iter().any(|r| id == r))
}

/// A run whose host is offered a risky relic after the first boss, searching the seeds in order; its id and the index.
async fn asking_run(
    server: &TestServer,
    pool: &PgPool,
    host: &Browser,
    guest: &Browser,
    risky: &[String],
    from: u64,
) -> (String, usize, u64) {
    for seed in from..from + 60 {
        let id = looted(server, pool, host, guest, seed).await;
        if let Some(at) = risky_at(&read(server, &id, host).await, risky) {
            return (id, at, seed);
        }
    }
    panic!("no seed offered a risky relic");
}

#[sqlx::test(migrations = false)]
async fn the_party_votes_on_a_risky_relic(pool: PgPool) {
    let server = pg_commander::start(&pool).await;
    let host = register(server.addr, "asker", PASSWORD).await;
    let guest = register(server.addr, "voter", PASSWORD).await;
    let content = call(&server, "GET", "/api/delves/content", &host, None)
        .await
        .json();
    let risky: Vec<String> = content["cards"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["role"] == "Risky")
        .map(|c| c["id"].as_str().unwrap().to_owned())
        .collect();
    let (id, at, seed) = asking_run(&server, &pool, &host, &guest, &risky, 1).await;

    let none = act(&server, &id, &guest, json!({"kind": "ballot", "choice": 0})).await;
    assert_eq!(none.status, 409, "no vote open: {}", none.text());

    let asked = act(
        &server,
        &id,
        &host,
        json!({"kind": "pick", "pick": {"Take": at}}),
    )
    .await;
    assert_eq!(asked.status, 200, "{}", asked.text());
    let view = asked.json();
    let ballot = &view["run"]["ballot"];
    assert_eq!(ballot["subject"]["Relic"]["hero"], 0, "{view}");
    assert_eq!(ballot["votes"]["0"], 0, "the asker votes to take it");
    let bot_vote = ballot["votes"]["2"]
        .as_u64()
        .expect("the bot votes at once");
    let seconds = view["ballot_seconds"]
        .as_u64()
        .expect("a clock under Relaxed timers");
    assert!((1..=120).contains(&seconds), "{seconds}");

    let seen = read(&server, &id, &guest).await;
    assert_eq!(
        seen["run"]["ballot"], *ballot,
        "the other player sees the vote"
    );
    let again = act(&server, &id, &host, json!({"kind": "pick", "pick": "Skip"})).await;
    assert_eq!(again.status, 409, "the asker waits: {}", again.text());

    let closed = act(&server, &id, &guest, json!({"kind": "ballot", "choice": 1})).await;
    assert_eq!(closed.status, 200, "{}", closed.text());
    let run = &closed.json()["run"];
    assert!(run.get("ballot").is_none(), "{run}");
    let log: Vec<&str> = run["log"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert!(
        log.iter().any(|l| l.contains("votes to refuse it.")),
        "{log:?}"
    );
    let taken = bot_vote == 0;
    let result = if taken {
        "The party lets"
    } else {
        "The party refuses"
    };
    assert!(log.iter().any(|l| l.starts_with(result)), "{log:?}");
    let holds = run["heroes"][0]["relics"].as_array().unwrap().len();
    assert_eq!(holds, usize::from(taken), "{run}");

    // The clock runs out on the next vote: the silent guest abstains.
    let (id, at, _) = asking_run(&server, &pool, &host, &guest, &risky, seed + 1).await;
    let asked = act(
        &server,
        &id,
        &host,
        json!({"kind": "pick", "pick": {"Take": at}}),
    )
    .await;
    assert_eq!(asked.status, 200, "{}", asked.text());
    append(&pool, &id, json!("BallotClosed")).await;
    let run = read(&server, &id, &host).await["run"].clone();
    assert!(run.get("ballot").is_none(), "{run}");
    let log: Vec<&str> = run["log"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert!(log.contains(&"Time ran out: voter abstains."), "{log:?}");
}
