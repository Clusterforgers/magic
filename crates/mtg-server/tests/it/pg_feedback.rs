//! Goal: players' feedback works end to end over real HTTP on Postgres: guests and servers without accounts are told so, a writer reads only their own pieces and what became of them, the limits of a day, an account and everybody hold also when sendings race, only an admin reads and plans, a plan has a title of the admin's own, "Me too" counts accounts once, a closed account sends and counts nothing, words go with the piece and the account, a seat's key is refused in every field, and the two views give a reader what `FEEDBACK_REVIEW` allows and nothing else.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use crate::net;
use crate::pg_admin::roomy_limits;

use mtg_db::Database;
use mtg_protocol::rest::FeedbackReview;
use mtg_server::{ServerConfig, migrate};
use net::{Browser, PASSWORD, Reply, TestServer, bot_config, login, register, request};
use serde_json::{Value, json};
use sqlx::{Executor, PgPool};

const ADMIN: &str = "Chrisser";
const UNKNOWN: &str = "00000000-0000-4000-8000-000000000000";
pub(crate) const KEY: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

/// A server with an admin and two players who registered themselves.
pub(crate) struct World {
    pub(crate) pool: PgPool,
    pub(crate) server: TestServer,
    pub(crate) admin: Browser,
    pub(crate) ann: Browser,
    pub(crate) bob: Browser,
}

async fn start(pool: &PgPool, change: impl FnOnce(&mut ServerConfig)) -> TestServer {
    migrate(pool).await.unwrap();
    Database::from_pool(pool.clone()).migrate().await.unwrap();
    let mut config = bot_config();
    config.auth.limits = roomy_limits();
    config.auth.admins = vec![ADMIN.to_owned()];
    "v227".clone_into(&mut config.release);
    change(&mut config);
    TestServer::start_on(pool.clone(), config).await
}

pub(crate) async fn world_with(pool: PgPool, change: impl FnOnce(&mut ServerConfig)) -> World {
    let first = start(&pool, |_| {}).await;
    for name in [ADMIN, "Ann", "Bob"] {
        register(first.addr, name, PASSWORD).await;
    }
    drop(first);
    let server = start(&pool, change).await;
    World {
        admin: login(server.addr, ADMIN, PASSWORD).await,
        ann: login(server.addr, "Ann", PASSWORD).await,
        bob: login(server.addr, "Bob", PASSWORD).await,
        server,
        pool,
    }
}

pub(crate) async fn world(pool: PgPool) -> World {
    world_with(pool, |_| {}).await
}

impl World {
    pub(crate) async fn send(&self, who: &Browser, body: &Value) -> Reply {
        who.post(self.server.addr, "/api/feedback", &body.to_string())
            .await
    }

    /// Sends a piece of `text` that must be taken.
    pub(crate) async fn say(&self, who: &Browser, text: &str) {
        let reply = self
            .send(who, &json!({"kind": "hard", "first": text}))
            .await;
        assert_eq!(reply.status, 201, "{text}: {}", reply.text());
    }

    pub(crate) async fn read(&self, who: &Browser, path: &str) -> Value {
        let reply = who.get(self.server.addr, path).await;
        assert_eq!(reply.status, 200, "{path}: {}", reply.text());
        reply.json()
    }

    /// The pieces of the admin's list under `query`.
    pub(crate) async fn listed(&self, query: &str) -> Vec<Value> {
        self.read(&self.admin, &format!("/api/admin/feedback{query}"))
            .await["items"]
            .as_array()
            .unwrap()
            .clone()
    }

    /// The id of the newest piece whose first box is `text`.
    pub(crate) async fn id_of(&self, text: &str) -> String {
        sqlx::query_scalar(
            "SELECT id::text FROM feedback WHERE first = $1 ORDER BY seq DESC LIMIT 1",
        )
        .bind(text)
        .fetch_one(&self.pool)
        .await
        .unwrap()
    }

    pub(crate) async fn act(&self, path: &str, body: &Value) -> Reply {
        self.admin
            .post(
                self.server.addr,
                &format!("/api/admin/feedback/{path}"),
                &body.to_string(),
            )
            .await
    }

    /// Plans the piece `text` under `title` and returns the plan.
    pub(crate) async fn plan(&self, text: &str, title: &str) -> String {
        let id = self.id_of(text).await;
        let reply = self
            .act(
                &format!("{id}/plan"),
                &json!({"to": "new", "title": title, "kind": "hard", "page": "table"}),
            )
            .await;
        assert_eq!(reply.status, 204, "{}", reply.text());
        let plans = self.read(&self.admin, "/api/admin/feedback/plans").await;
        let plan = plans["plans"]
            .as_array()
            .unwrap()
            .iter()
            .find(|plan| plan["title"] == title)
            .unwrap_or_else(|| panic!("no plan {title}"));
        plan["id"].as_str().unwrap().to_owned()
    }

    /// Everything a view shows, as JSON.
    pub(crate) async fn view(&self, name: &str) -> Vec<Value> {
        sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "SELECT to_jsonb(v) FROM {name} v"
        )))
        .fetch_all(&self.pool)
        .await
        .unwrap()
    }

    async fn account(&self, name: &str) -> String {
        sqlx::query_scalar("SELECT id::text FROM users WHERE username = $1")
            .bind(name)
            .fetch_one(&self.pool)
            .await
            .unwrap()
    }

    /// Lets the pieces sent so far count for another day.
    pub(crate) async fn next_day(&self) {
        sqlx::query("UPDATE feedback SET made_at = made_at - interval '25 hours'")
            .execute(&self.pool)
            .await
            .unwrap();
    }
}

fn refusal(reply: &Reply) -> (u16, String) {
    (reply.status, reply.error_code())
}

const WRITER_ROUTES: [(&str, &str); 6] = [
    ("GET", "/api/feedback"),
    ("POST", "/api/feedback"),
    (
        "DELETE",
        "/api/feedback/00000000-0000-4000-8000-000000000000",
    ),
    ("GET", "/api/feedback/planned"),
    (
        "PUT",
        "/api/feedback/planned/00000000-0000-4000-8000-000000000000/me-too",
    ),
    (
        "DELETE",
        "/api/feedback/planned/00000000-0000-4000-8000-000000000000/me-too",
    ),
];
const ADMIN_ROUTES: [(&str, &str); 12] = [
    ("GET", "/api/admin/feedback"),
    ("GET", "/api/admin/feedback/plans"),
    (
        "POST",
        "/api/admin/feedback/00000000-0000-4000-8000-000000000000/plan",
    ),
    (
        "POST",
        "/api/admin/feedback/00000000-0000-4000-8000-000000000000/not-now",
    ),
    (
        "POST",
        "/api/admin/feedback/00000000-0000-4000-8000-000000000000/reopen",
    ),
    (
        "POST",
        "/api/admin/feedback/plans/00000000-0000-4000-8000-000000000000/done",
    ),
    (
        "PUT",
        "/api/admin/feedback/closed/00000000-0000-4000-8000-000000000000",
    ),
    (
        "DELETE",
        "/api/admin/feedback/closed/00000000-0000-4000-8000-000000000000",
    ),
    (
        "PUT",
        "/api/admin/feedback/friends/00000000-0000-4000-8000-000000000000",
    ),
    (
        "DELETE",
        "/api/admin/feedback/friends/00000000-0000-4000-8000-000000000000",
    ),
    ("GET", "/api/admin/card-marks"),
    (
        "DELETE",
        "/api/admin/card-marks/00000000-0000-4000-8000-000000000000",
    ),
];

#[tokio::test]
async fn a_server_without_accounts_takes_no_feedback() {
    let server = TestServer::start(bot_config()).await;
    for (method, path) in WRITER_ROUTES.iter().chain(&ADMIN_ROUTES) {
        let headers = [("Content-Type", "application/json")];
        let reply = request(server.addr, method, path, &headers, b"{}").await;
        assert_eq!(
            refusal(&reply),
            (503, "accounts_unavailable".to_owned()),
            "{method} {path}"
        );
    }
}

#[sqlx::test(migrations = false)]
async fn a_guest_reaches_nothing_and_a_player_no_route_of_the_admin(pool: PgPool) {
    let w = world(pool).await;
    for (method, path) in WRITER_ROUTES.iter().chain(&ADMIN_ROUTES) {
        let headers = [("Content-Type", "application/json")];
        let reply = request(w.server.addr, method, path, &headers, b"{}").await;
        assert_eq!(
            refusal(&reply),
            (401, "unauthenticated".to_owned()),
            "{method} {path}"
        );
    }
    w.say(&w.ann, "the undo button is hard to find").await;
    for (method, path) in ADMIN_ROUTES {
        let reply = w.ann.send(w.server.addr, method, path, "{}", &[]).await;
        assert_eq!(
            refusal(&reply),
            (403, "forbidden".to_owned()),
            "{method} {path}"
        );
        assert!(!reply.text().contains("undo"), "{method} {path}");
    }
}

#[sqlx::test(migrations = false)]
async fn a_writer_reads_only_their_own_and_sees_what_became_of_it(pool: PgPool) {
    let w = world(pool).await;
    for text in ["undo hides away", "the log is long", "sort my hand"] {
        w.say(&w.ann, text).await;
    }
    w.say(&w.bob, "bobs secret wish").await;

    let plan = w.plan("undo hides away", "Undo stands beside Pass").await;
    let id = w.id_of("the log is long").await;
    let reply = w
        .act(
            &format!("{id}/not-now"),
            &json!({"reason": " It folds \n already. "}),
        )
        .await;
    assert_eq!(reply.status, 204, "{}", reply.text());

    let mine = w.read(&w.ann, "/api/feedback").await;
    assert_eq!(
        (&mine["left_today"], &mine["closed"]),
        (&json!(2), &json!(false))
    );
    let items = mine["items"].as_array().unwrap();
    let told: Vec<(&str, &str)> = items
        .iter()
        .map(|item| {
            (
                item["first"].as_str().unwrap(),
                item["state"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        told,
        [
            ("sort my hand", "new"),
            ("the log is long", "not_now"),
            ("undo hides away", "planned")
        ]
    );
    assert_eq!(items[1]["reason"], "It folds already.");
    assert_eq!(items[2]["title"], "Undo stands beside Pass");

    let done = w
        .act(&format!("plans/{plan}/done"), &json!({"version": "v228"}))
        .await;
    assert_eq!(done.status, 204, "{}", done.text());
    let mine = w.read(&w.ann, "/api/feedback").await;
    assert_eq!(mine["items"][2]["state"], "done");
    assert_eq!(mine["items"][2]["done_in"], "v228");

    // Bob learns nothing of Ann's, and cannot touch it.
    let theirs = w.read(&w.bob, "/api/feedback").await;
    assert_eq!(theirs["items"].as_array().unwrap().len(), 1);
    let id = w.id_of("sort my hand").await;
    let path = format!("/api/feedback/{id}");
    assert_eq!(w.bob.delete(w.server.addr, &path).await.status, 404);
    assert_eq!(w.ann.delete(w.server.addr, &path).await.status, 204);
    assert_eq!(w.ann.delete(w.server.addr, &path).await.status, 404);
    let mine = w.read(&w.ann, "/api/feedback").await;
    assert_eq!(mine["items"].as_array().unwrap().len(), 2);
    assert_eq!(mine["left_today"], 2, "taking back makes no room for more");
    let kept: String =
        sqlx::query_scalar("SELECT string_agg(first || second, '') FROM feedback WHERE taken_back")
            .fetch_one(&w.pool)
            .await
            .unwrap();
    assert_eq!(kept, "", "the words are gone from the database");
}

#[sqlx::test(migrations = false)]
async fn the_limits_hold_when_sendings_race(pool: PgPool) {
    let w = world(pool).await;
    let body = json!({"kind": "wrong", "first": "again"});
    let all = tokio::join!(
        w.send(&w.ann, &body),
        w.send(&w.ann, &body),
        w.send(&w.ann, &body),
        w.send(&w.ann, &body),
        w.send(&w.ann, &body),
        w.send(&w.ann, &body),
        w.send(&w.ann, &body),
        w.send(&w.ann, &body),
    );
    let all = [all.0, all.1, all.2, all.3, all.4, all.5, all.6, all.7];
    let taken = all.iter().filter(|reply| reply.status == 201).count();
    assert_eq!(taken, 5);
    for reply in all.iter().filter(|reply| reply.status != 201) {
        assert_eq!(refusal(reply), (429, "day_limit".to_owned()));
    }

    // Four days of five are twenty unanswered; the fifth day takes none until an admin answers.
    for _ in 0..3 {
        w.next_day().await;
        for _ in 0..5 {
            assert_eq!(w.send(&w.ann, &body).await.status, 201);
        }
    }
    w.next_day().await;
    assert_eq!(
        refusal(&w.send(&w.ann, &body).await),
        (429, "open_limit".to_owned())
    );
    let id = w.id_of("again").await;
    w.act(&format!("{id}/not-now"), &json!({"reason": "No."}))
        .await;
    assert_eq!(w.send(&w.ann, &body).await.status, 201);

    // Everybody together: 500.
    sqlx::query(
        "INSERT INTO feedback (id, user_id, kind, first, second, made_at)
         SELECT gen_random_uuid(), u.id, 'idea', 'full', '', now() - interval '3 days'
         FROM users u, generate_series(1, 480) WHERE u.username = 'Chrisser'",
    )
    .execute(&w.pool)
    .await
    .unwrap();
    assert_eq!(
        refusal(&w.send(&w.bob, &body).await),
        (429, "box_full".to_owned())
    );
    // Closing the feedback of whoever filled the box makes room for the others.
    let ann = w.account("Ann").await;
    let closed = w
        .admin
        .put(
            w.server.addr,
            &format!("/api/admin/feedback/closed/{ann}"),
            "",
        )
        .await;
    assert_eq!(closed.status, 204, "{}", closed.text());
    assert_eq!(w.send(&w.bob, &body).await.status, 201);
}

#[sqlx::test(migrations = false)]
async fn requests_count_against_a_budget_per_account(pool: PgPool) {
    let w = world_with(pool, |config| {
        config.auth.limits.feedback_requests_per_user = 3;
    })
    .await;
    for _ in 0..3 {
        w.read(&w.ann, "/api/feedback/planned").await;
    }
    let over = w.ann.get(w.server.addr, "/api/feedback").await;
    assert_eq!(refusal(&over), (429, "rate_limited".to_owned()));
    assert!(over.header("retry-after").is_some());
    w.read(&w.bob, "/api/feedback").await;
}

#[sqlx::test(migrations = false)]
async fn me_too_counts_accounts_once_and_a_closed_account_not_at_all(pool: PgPool) {
    let w = world(pool).await;
    w.say(&w.ann, "undo hides away").await;
    w.say(&w.ann, "where is undo").await;
    let plan = w.plan("undo hides away", "Undo is easy to find").await;
    let second = w.id_of("where is undo").await;
    let under = w
        .act(
            &format!("{second}/plan"),
            &json!({"to": "existing", "plan": plan}),
        )
        .await;
    assert_eq!(under.status, 204, "{}", under.text());
    assert_eq!(
        w.view("feedback_planned").await[0]["count"],
        1,
        "one account, two pieces"
    );

    let path = format!("/api/feedback/planned/{plan}/me-too");
    for who in [&w.ann, &w.bob, &w.bob] {
        assert_eq!(who.put(w.server.addr, &path, "").await.status, 204);
    }
    assert_eq!(w.view("feedback_planned").await[0]["count"], 2);
    let titles = w.read(&w.bob, "/api/feedback/planned").await;
    assert_eq!(
        titles["planned"],
        json!([{"id": plan, "title": "Undo is easy to find", "kind": "hard", "mine": true}])
    );
    let own = w.read(&w.bob, "/api/feedback").await;
    assert_eq!(own["items"][0]["me_too"], true);
    assert_eq!(own["items"][0]["title"], "Undo is easy to find");
    assert_eq!(own["left_today"], 5, "a Me too is no sending");

    let bob = w.account("Bob").await;
    let closing = format!("/api/admin/feedback/closed/{bob}");
    assert_eq!(w.admin.put(w.server.addr, &closing, "").await.status, 204);
    assert_eq!(w.view("feedback_planned").await[0]["count"], 1);
    for reply in [
        w.send(&w.bob, &json!({"kind": "idea", "first": "more"}))
            .await,
        w.bob.put(w.server.addr, &path, "").await,
    ] {
        assert_eq!(refusal(&reply), (403, "feedback_closed".to_owned()));
    }
    assert_eq!(w.read(&w.bob, "/api/feedback").await["closed"], true);
    assert_eq!(w.admin.delete(w.server.addr, &closing).await.status, 204);
    assert_eq!(w.view("feedback_planned").await[0]["count"], 2);
    assert_eq!(w.bob.delete(w.server.addr, &path).await.status, 204);
    assert_eq!(w.bob.delete(w.server.addr, &path).await.status, 404);

    // Something done or unknown takes no "Me too".
    w.act(&format!("plans/{plan}/done"), &json!({"version": "v228"}))
        .await;
    assert_eq!(w.bob.put(w.server.addr, &path, "").await.status, 404);
    let unknown = format!("/api/feedback/planned/{UNKNOWN}/me-too");
    assert_eq!(w.bob.put(w.server.addr, &unknown, "").await.status, 404);

    let admin = w.account(ADMIN).await;
    let own = w
        .admin
        .put(
            w.server.addr,
            &format!("/api/admin/feedback/closed/{admin}"),
            "",
        )
        .await;
    assert_eq!(refusal(&own), (409, "admin_account".to_owned()));
}

#[sqlx::test(migrations = false)]
async fn an_admin_reads_by_state_kind_and_page_and_changes_their_mind(pool: PgPool) {
    let w = world(pool).await;
    let context = json!({"page": "table", "version": true, "width": 390, "height": 844,
        "game": UNKNOWN, "turn": 4, "step": "Main1"});
    let sent = w
        .send(&w.ann, &json!({"kind": "wrong", "first": "mana gone", "second": "mana stays", "context": context}))
        .await;
    assert_eq!(sent.status, 201, "{}", sent.text());
    w.say(&w.bob, "small letters").await;

    let all = w.listed("").await;
    assert_eq!(all.len(), 2);
    let piece = &w.listed("?kind=wrong&page=table").await[0];
    for (field, value) in [
        ("username", json!("Ann")),
        ("first", json!("mana gone")),
        ("second", json!("mana stays")),
        ("page", json!("table")),
        ("version", json!("v227")),
        ("width", json!(390)),
        ("game", json!(UNKNOWN)),
        ("turn", json!(4)),
        ("step", json!("Main1")),
        ("friend", json!(false)),
        ("state", json!("new")),
    ] {
        assert_eq!(piece[field], value, "{field}");
    }
    let bare = &w.listed("?kind=hard").await[0];
    for field in ["page", "version", "width", "game", "turn", "step"] {
        assert_eq!(bare[field], Value::Null, "{field} was left out");
    }
    assert_eq!(w.listed("?page=decks").await.len(), 0);

    let id = w.id_of("small letters").await;
    let twice = format!("{id}/not-now");
    assert_eq!(
        w.act(&twice, &json!({"reason": "Later."})).await.status,
        204
    );
    assert_eq!(
        refusal(&w.act(&twice, &json!({"reason": "Later."})).await),
        (409, "answered".to_owned())
    );
    assert_eq!(w.listed("?state=not_now").await.len(), 1);
    assert_eq!(w.act(&format!("{id}/reopen"), &json!({})).await.status, 204);
    let plan = w.plan("small letters", "Bigger type on phones").await;
    assert_eq!(w.listed(&format!("?plan={plan}")).await.len(), 1);
    assert_eq!(w.act(&format!("{id}/reopen"), &json!({})).await.status, 204);
    assert!(
        w.view("feedback_planned").await.is_empty(),
        "a plan nobody stands behind goes"
    );
    assert_eq!(w.listed("").await.len(), 2);

    // The list comes in pages, the newest first and none twice.
    sqlx::query(
        "INSERT INTO feedback (id, user_id, kind, first, second)
         SELECT gen_random_uuid(), u.id, 'idea', n::text, '' FROM users u, generate_series(1, 60) n
         WHERE u.username = 'Ann'",
    )
    .execute(&w.pool)
    .await
    .unwrap();
    let first = w.read(&w.admin, "/api/admin/feedback").await;
    assert_eq!(
        (first["items"].as_array().unwrap().len(), &first["more"]),
        (50, &json!(true))
    );
    assert_eq!(first["counts"]["new"], 62);
    let last = first["items"][49]["id"].as_str().unwrap();
    let rest = w
        .read(&w.admin, &format!("/api/admin/feedback?before={last}"))
        .await;
    assert_eq!(
        (rest["items"].as_array().unwrap().len(), &rest["more"]),
        (12, &json!(false))
    );
}

#[sqlx::test(migrations = false)]
async fn a_bad_field_is_refused_and_stores_nothing(pool: PgPool) {
    let w = world(pool).await;
    let long = "x".repeat(201);
    let link = format!("look https://m.example/game/{UNKNOWN}#{KEY}");
    for (body, code) in [
        (
            json!({"kind": "wrong", "first": " \u{200b}\u{2800} "}),
            "blank",
        ),
        (json!({"kind": "wrong", "first": "?!"}), "blank"),
        (json!({"kind": "wrong", "first": long}), "too_long"),
        (
            json!({"kind": "wrong", "first": "a", "second": long}),
            "too_long",
        ),
        (json!({"kind": "wrong", "first": link}), "holds_key"),
        (
            json!({"kind": "wrong", "first": "a", "second": link}),
            "holds_key",
        ),
        (
            json!({"kind": "wrong", "first": "a", "context": {"game": KEY}}),
            "invalid_request",
        ),
        (
            json!({"kind": "wrong", "first": "a", "context": {"page": link}}),
            "invalid_request",
        ),
        (json!({"kind": "planned", "first": "a"}), "invalid_request"),
        (
            json!({"kind": "wrong", "first": "a", "user": "Bob"}),
            "invalid_request",
        ),
    ] {
        let reply = w.send(&w.ann, &body).await;
        assert_eq!(refusal(&reply), (400, code.to_owned()), "{body}");
        assert!(
            !reply.text().contains(KEY),
            "an answer repeats no key: {body}"
        );
    }
    let raw = w
        .ann
        .post(
            w.server.addr,
            "/api/feedback",
            r#"{"kind":"wrong","first":"\ud800 half"}"#,
        )
        .await;
    assert_eq!(refusal(&raw), (400, "invalid_request".to_owned()));
    let size = w
        .send(
            &w.ann,
            &json!({"kind": "wrong", "first": "\u{200b}".repeat(9_000)}),
        )
        .await;
    assert_eq!(size.status, 413);
    assert_eq!(w.listed("").await.len(), 0);

    // The admin's own fields hold no key either, and a title is not the writer's sentence.
    w.say(&w.ann, "please make the undo button a lot bigger")
        .await;
    let id = w.id_of("please make the undo button a lot bigger").await;
    let title = |title: &str| json!({"to": "new", "title": title, "kind": "hard"});
    for (path, body, code) in [
        ("plan", title(&link), "holds_key"),
        ("not-now", json!({"reason": link}), "holds_key"),
        (
            "plan",
            title("Make the undo button a lot bigger"),
            "copied_words",
        ),
        ("plan", title("..."), "blank"),
        ("plan", title("ab"), "invalid_request"),
        ("plan", title(&long), "too_long"),
        ("not-now", json!({"reason": " "}), "blank"),
        (
            "plan",
            json!({"to": "existing", "plan": UNKNOWN}),
            "not_found",
        ),
    ] {
        let reply = w.act(&format!("{id}/{path}"), &body).await;
        assert_eq!(reply.error_code(), code, "{path} {body}");
    }
    let plan = w
        .plan("please make the undo button a lot bigger", "A bigger undo")
        .await;
    let version = w
        .act(&format!("plans/{plan}/done"), &json!({"version": KEY}))
        .await;
    assert_eq!(refusal(&version), (400, "invalid_request".to_owned()));
}

#[sqlx::test(migrations = false)]
async fn words_go_with_the_account_and_the_plan_stays(pool: PgPool) {
    let w = world(pool).await;
    w.say(&w.ann, "undo hides away").await;
    w.say(&w.ann, "sort my hand").await;
    let plan = w.plan("undo hides away", "Undo is easy to find").await;
    let path = format!("/api/feedback/planned/{plan}/me-too");
    w.bob.put(w.server.addr, &path, "").await;
    let body = json!({"password": PASSWORD}).to_string();
    let gone = w
        .ann
        .send(w.server.addr, "DELETE", "/api/auth/account", &body, &[])
        .await;
    assert_eq!(gone.status, 204, "{}", gone.text());
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM feedback")
        .fetch_one(&w.pool)
        .await
        .unwrap();
    assert_eq!(left, 0);
    let planned = w.view("feedback_planned").await;
    assert_eq!(
        (&planned[0]["title"], &planned[0]["count"]),
        (&json!("Undo is easy to find"), &json!(1))
    );
}

#[sqlx::test(migrations = false)]
async fn among_friends_a_reviewer_reads_the_friends_and_no_stranger(pool: PgPool) {
    let shown = [
        "by the admin",
        "by a friend an admin made",
        "by one vouched for",
    ];
    reviewer_reads(pool, FeedbackReview::Friends, &shown).await;
}

#[sqlx::test(migrations = false)]
async fn a_reviewer_reads_nothing_of_the_public(pool: PgPool) {
    reviewer_reads(pool, FeedbackReview::Public, &[]).await;
}

/// Everybody sends a piece under `review`; the view `feedback_new` shows `shown` and no more.
async fn reviewer_reads(pool: PgPool, review: FeedbackReview, shown: &[&str]) {
    let mut expected: Vec<String> = shown.iter().map(|&text| text.to_owned()).collect();
    let w = world_with(pool, |config| config.feedback_review = review).await;
    let made = w
        .admin
        .post(
            w.server.addr,
            "/api/admin/users",
            &json!({"username": "Friend", "password": PASSWORD}).to_string(),
        )
        .await;
    assert_eq!(made.status, 201, "{}", made.text());
    let friend = login(w.server.addr, "Friend", PASSWORD).await;
    let bob = w.account("Bob").await;
    let vouch = format!("/api/admin/feedback/friends/{bob}");
    assert_eq!(w.admin.put(w.server.addr, &vouch, "").await.status, 204);
    w.say(&w.ann, "by a stranger who registered").await;
    w.say(&w.admin, "by the admin").await;
    w.say(&friend, "by a friend an admin made").await;
    w.say(&w.bob, "by one vouched for").await;
    w.say(&friend, "answered already").await;
    let id = w.id_of("answered already").await;
    w.act(&format!("{id}/not-now"), &json!({"reason": "Later."}))
        .await;

    let texts = |rows: Vec<Value>| -> Vec<String> {
        let mut texts: Vec<String> = rows
            .iter()
            .map(|row| row["first"].as_str().unwrap().to_owned())
            .collect();
        texts.sort();
        texts
    };
    expected.sort();
    let rows = w.view("feedback_new").await;
    for row in &rows {
        let row = row.as_object().unwrap();
        let mut names: Vec<&str> = row.keys().map(String::as_str).collect();
        names.sort_unstable();
        assert_eq!(
            names,
            [
                "first",
                "id",
                "kind",
                "look_closer",
                "made_at",
                "page",
                "second",
                "version"
            ],
            "no account, name or game"
        );
    }
    assert_eq!(texts(rows), expected);
    assert_eq!(w.listed("").await.len(), 4, "the admin reads all of them");

    // Taking the word back, or closing, hides them at once.
    assert_eq!(w.admin.delete(w.server.addr, &vouch).await.status, 204);
    expected.retain(|text| text != "by one vouched for");
    assert_eq!(texts(w.view("feedback_new").await), expected);
    let account = w.account("Friend").await;
    let closing = format!("/api/admin/feedback/closed/{account}");
    w.admin.put(w.server.addr, &closing, "").await;
    expected.retain(|text| text != "by a friend an admin made");
    assert_eq!(texts(w.view("feedback_new").await), expected);
}

#[sqlx::test(migrations = false)]
async fn before_a_server_says_who_gives_feedback_nothing_is_shown(pool: PgPool) {
    migrate(&pool).await.unwrap();
    let review: String = sqlx::query_scalar("SELECT review FROM feedback_review")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(review, "public");
}

#[sqlx::test(migrations = false)]
async fn a_role_with_the_views_alone_reads_no_table_and_writes_nothing(pool: PgPool) {
    let w = world(pool).await;
    w.say(&w.ann, "undo hides away").await;
    w.plan("undo hides away", "Undo is easy to find").await;
    for (statement, allowed) in [
        ("SELECT * FROM feedback_planned", true),
        ("SELECT * FROM feedback_new", true),
        ("SELECT * FROM feedback", false),
        ("SELECT * FROM feedback_plans", false),
        ("SELECT * FROM users", false),
        ("DELETE FROM feedback_new", false),
        ("UPDATE feedback_planned SET title = 'x'", false),
        ("UPDATE feedback_review SET review = 'friends'", false),
    ] {
        // Rolled back, so the role never outlives the test.
        let mut tx = mtg_db::begin(&w.pool).await.unwrap();
        for setup in [
            "CREATE ROLE feedback_test_reader NOLOGIN",
            "GRANT SELECT ON feedback_planned, feedback_new TO feedback_test_reader",
            "SET LOCAL ROLE feedback_test_reader",
        ] {
            tx.execute(setup).await.unwrap();
        }
        let done = tx.execute(statement).await;
        assert_eq!(done.is_ok(), allowed, "{statement}: {done:?}");
        tx.rollback().await.unwrap();
    }
}
