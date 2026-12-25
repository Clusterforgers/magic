//! Goal: one account cannot take many cards out of automatic play for everybody: marks and "Reads wrong" together have a limit of the day that neither racing nor taking marks back gets around and that an admin does not have, and an admin takes all of an account's back at once, after which a card is as it was before and other accounts' marks and verdicts stand.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use crate::net;
use crate::pg_admin::roomy_limits;
use crate::pg_reads::{id_of, seeded, without_card};

use mtg_db::{Database, DraftKey, ReadState, Verdict};
use mtg_protocol::rest::MAX_FIX_MARKS_PER_DAY;
use mtg_server::CardSource;
use net::{Browser, PASSWORD, Reply, TestServer, bot_config, login, register};
use serde_json::{Value, json};
use sqlx::PgPool;

const ADMIN: &str = "Chrisser";
const CARD: &str = "Explore";

struct World {
    db: Database,
    key: DraftKey,
    server: TestServer,
    admin: Browser,
    ann: Browser,
    bob: Browser,
}

async fn world(pool: &PgPool) -> World {
    let (db, key) = seeded(pool).await;
    let start = || async {
        let source = CardSource::new(pool.clone()).with_rules(without_card());
        let mut config = bot_config();
        config.auth.limits = roomy_limits();
        config.auth.admins = vec![ADMIN.to_owned()];
        TestServer::start_with_cards(pool.clone(), config, source).await
    };
    let first = start().await;
    for name in [ADMIN, "Ann", "Bob"] {
        register(first.addr, name, PASSWORD).await;
    }
    drop(first);
    let server = start().await;
    let addr = server.addr;
    World {
        db,
        key,
        admin: login(addr, ADMIN, PASSWORD).await,
        ann: login(addr, "Ann", PASSWORD).await,
        bob: login(addr, "Bob", PASSWORD).await,
        server,
    }
}

impl World {
    async fn mark(&self, who: &Browser, card: &str) -> Reply {
        who.put(self.server.addr, &format!("/api/fix-marks/{card}"), "{}")
            .await
    }

    async fn judge(&self, who: &Browser, verdict: &str) -> Reply {
        let body = json!({"read_hash": self.key.read_hash, "verdict": verdict,
            "note": (verdict == "wrong").then_some("it draws two")});
        let path = format!("/api/reads/{}", self.key.oracle_id);
        who.put(self.server.addr, &path, &body.to_string()).await
    }

    async fn state(&self) -> (ReadState, u32, u32) {
        let states = self
            .db
            .reads()
            .state_of(std::slice::from_ref(&self.key.oracle_id))
            .await
            .unwrap();
        (states[0].state, states[0].correct, states[0].wrong)
    }

    /// How everybody's games play the card.
    async fn support(&self) -> Value {
        let path = format!("/api/cards/{}", self.key.oracle_id);
        let detail = self.ann.get(self.server.addr, &path).await.json();
        let support = detail["card"]["support"].clone();
        assert!(support.is_string(), "{detail}");
        support
    }

    async fn accounts(&self) -> Vec<Value> {
        let reply = self
            .admin
            .get(self.server.addr, "/api/admin/card-marks")
            .await;
        assert_eq!(reply.status, 200, "{}", reply.text());
        reply.json()["accounts"].as_array().unwrap().clone()
    }

    async fn take_back(&self, account: &str) -> Reply {
        let path = format!("/api/admin/card-marks/{account}");
        self.admin.delete(self.server.addr, &path).await
    }
}

/// `count` cards of the corpus besides [`CARD`].
async fn cards(pool: &PgPool, count: u32) -> Vec<String> {
    sqlx::query_scalar("SELECT oracle_id::text FROM cards WHERE name <> $1 ORDER BY name LIMIT $2")
        .bind(CARD)
        .bind(i64::from(count))
        .fetch_all(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrations = false)]
async fn a_day_has_a_limit_that_an_admin_does_not_have(pool: PgPool) {
    let w = world(&pool).await;
    let cards = cards(&pool, MAX_FIX_MARKS_PER_DAY + 2).await;
    // The verdict counts, and its mark taken back makes no room.
    assert_eq!(w.judge(&w.ann, "wrong").await.status, 200);
    let own = format!("/api/fix-marks/{}", w.key.oracle_id);
    assert_eq!(w.ann.delete(w.server.addr, &own).await.status, 204);
    for card in cards.iter().take(28) {
        assert_eq!(w.mark(&w.ann, card).await.status, 200);
    }
    let race = tokio::join!(
        w.mark(&w.ann, &cards[28]),
        w.mark(&w.ann, &cards[29]),
        w.mark(&w.ann, &cards[30]),
    );
    let mut answers = [race.0.status, race.1.status, race.2.status];
    answers.sort_unstable();
    assert_eq!(answers, [200, 429, 429], "one place was left");
    let over = w.mark(&w.ann, &cards[31]).await;
    assert_eq!(over.error_code(), "fix_mark_day_limit");
    assert_eq!(
        w.mark(&w.ann, &cards[0]).await.status,
        200,
        "a new note on a marked card"
    );

    // "Reads wrong" stands under the same limit and changes nothing past it; "Reads right" does not.
    for card in cards.iter().take(30) {
        assert_eq!(w.mark(&w.bob, card).await.status, 200);
    }
    let over = w.judge(&w.bob, "wrong").await;
    assert_eq!(
        (over.status, over.error_code().as_str()),
        (429, "fix_mark_day_limit")
    );
    assert_eq!(
        w.state().await,
        (ReadState::Wrong, 0, 1),
        "Ann's verdict alone"
    );
    assert_eq!(w.judge(&w.bob, "correct").await.status, 200);

    // The next day has room again.
    sqlx::query("UPDATE card_fix_marks SET created_at = created_at - interval '25 hours'")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(w.mark(&w.bob, &cards[31]).await.status, 200);

    for card in &cards {
        assert_eq!(w.mark(&w.admin, card).await.status, 200);
    }
}

#[sqlx::test(migrations = false)]
async fn taking_all_back_leaves_each_card_as_it_was_before(pool: PgPool) {
    let w = world(&pool).await;
    assert_eq!(w.judge(&w.bob, "correct").await.status, 200);
    assert_eq!(w.judge(&w.ann, "correct").await.status, 200);
    let (before, support) = (w.state().await, w.support().await);
    assert_eq!(before, (ReadState::Approved, 2, 0));

    // Ann turns: the card is played by hand for everybody, by a mark as by a verdict.
    assert_eq!(
        w.mark(&w.ann, &w.key.oracle_id.to_string()).await.status,
        200
    );
    assert_eq!(w.judge(&w.ann, "wrong").await.status, 200);
    assert_eq!(w.mark(&w.ann, &id_of("Sol Ring")).await.status, 200);
    assert_eq!(w.mark(&w.bob, &id_of("Sol Ring")).await.status, 200);
    assert_eq!(w.state().await.0, ReadState::Wrong);
    assert_ne!(w.support().await, support);

    let accounts = w.accounts().await;
    assert_eq!(accounts.len(), 2);
    let ann = &accounts[0];
    assert_eq!(ann["username"], "Ann", "who stops cards stands first");
    assert_eq!(
        (&ann["marked"], &ann["stopped"], &ann["today"]),
        (&json!(2), &json!(1), &json!(2))
    );
    assert_eq!(ann["cards"], json!(["Sol Ring", CARD]));

    let path = format!("/api/admin/card-marks/{}", ann["account"].as_str().unwrap());
    let theirs = w.bob.delete(w.server.addr, &path).await;
    assert_eq!(theirs.status, 403);
    let account = ann["account"].as_str().unwrap().to_owned();
    assert_eq!(w.take_back(&account).await.status, 204);

    assert_eq!(
        w.state().await,
        before,
        "the card is as it was before, Ann's earlier word too"
    );
    assert_eq!(w.support().await, support);
    let own = w.ann.get(w.server.addr, "/api/fix-marks").await.json();
    assert_eq!(own["marks"], json!([]));
    let left = w.accounts().await;
    assert_eq!(left.len(), 1);
    assert_eq!(
        (&left[0]["username"], &left[0]["marked"]),
        (&json!("Bob"), &json!(1))
    );
    assert_eq!(
        w.take_back(&account).await.status,
        404,
        "nothing is left to take back"
    );
    for nobody in ["not-an-id", "00000000-0000-4000-8000-000000000000"] {
        assert_eq!(w.take_back(nobody).await.status, 404);
    }
}

#[sqlx::test(migrations = false)]
async fn the_server_s_own_verdict_stays(pool: PgPool) {
    let w = world(&pool).await;
    assert_eq!(w.judge(&w.ann, "wrong").await.status, 200);
    w.db.reads()
        .append(None, &w.key, Verdict::Wrong, Some("it failed in a game"))
        .await
        .unwrap();
    let account = w.accounts().await[0]["account"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(w.take_back(&account).await.status, 204);
    assert_eq!(w.state().await, (ReadState::Wrong, 0, 1));
}
