//! Feedback in Postgres: the pieces, the plans made of them, "Me too" and the accounts whose feedback is closed.
//! Every query of a writer names the account, so nobody reads another player's words here.

use mtg_engine::turn::Step;
use mtg_protocol::rest::{
    AdminFeedback, AdminPlan, FEEDBACK_PAGE_ROWS, FeedbackContext, FeedbackCounts, FeedbackKind,
    FeedbackMark, FeedbackPage, FeedbackReview, FeedbackState, MAX_FEEDBACK_OPEN,
    MAX_FEEDBACK_OPEN_PER_USER, MAX_FEEDBACK_PER_DAY, MyFeedback, PlannedFeedback,
};
use sqlx::PgPool;
use uuid::Uuid;

use crate::user_id::UserId;

/// Key of the advisory lock under which pieces are counted and written ("MTGFEEDB"), so racing sendings pass no limit.
const SEND_LOCK: i64 = 0x4d54_4746_4545_4442;

/// Most entries of a writer's own list and of the planned titles.
const LIST_ROWS: i64 = 200;

/// Most plans the admin's list holds.
const PLAN_ROWS: i64 = 500;

/// A cleaned piece, ready to be stored.
#[derive(Debug, Clone)]
pub(crate) struct Piece {
    /// What it is about.
    pub(crate) kind: FeedbackKind,
    /// The first box, cleaned.
    pub(crate) first: String,
    /// The second box, cleaned.
    pub(crate) second: String,
    /// What the page added.
    pub(crate) context: FeedbackContext,
    /// The game of the context, parsed.
    pub(crate) game: Option<Uuid>,
    /// The server's own version, unless the writer left it out.
    pub(crate) release: Option<String>,
    /// Why to look closer.
    pub(crate) marks: Vec<FeedbackMark>,
}

/// What became of a sending.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Sent {
    /// It is stored.
    Stored,
    /// An admin closed feedback for the account.
    Closed,
    /// The account sent its pieces of the day.
    DayLimit,
    /// Too many of the account's pieces are unanswered.
    OpenLimit,
    /// Too many pieces of everybody are unanswered.
    BoxFull,
}

/// How an admin's answer to a piece ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Answered {
    /// It is stored.
    Done,
    /// No such piece, plan or account.
    Gone,
    /// The piece has an answer already.
    Already,
    /// The account is an admin's.
    Admin,
}

/// What the admin's list shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shelf {
    /// Unanswered pieces of accounts whose feedback is open.
    New,
    /// Pieces answered with "Not now".
    NotNow,
    /// Every piece of accounts whose feedback is closed.
    Closed,
    /// The pieces of one plan.
    Plan(Uuid),
}

/// The filters of the admin's list.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Filter {
    /// Which pieces.
    pub(crate) shelf: Shelf,
    /// Only this kind.
    pub(crate) kind: Option<FeedbackKind>,
    /// Only this page.
    pub(crate) page: Option<FeedbackPage>,
    /// Only pieces older than this one.
    pub(crate) before: Option<Uuid>,
}

/// What a new plan is made of.
#[derive(Debug, Clone)]
pub(crate) struct NewPlan {
    /// The admin's title, cleaned.
    pub(crate) title: String,
    /// What it is about.
    pub(crate) kind: FeedbackKind,
    /// The page.
    pub(crate) page: Option<FeedbackPage>,
}

/// Reads and writes feedback.
#[derive(Debug, Clone)]
pub(crate) struct FeedbackRepo {
    pool: PgPool,
}

/// The step as its wire text, a word of a fixed list.
fn step_text(step: Step) -> String {
    format!("{step:?}")
}

/// A stored word as the value of its fixed list; one of another release is none.
fn word<T: serde::de::DeserializeOwned>(text: &str) -> Option<T> {
    serde_json::from_value(serde_json::Value::String(text.to_owned())).ok()
}

/// A stored kind; the column's check keeps it to the list.
fn kind_of(text: &str) -> FeedbackKind {
    word(text).unwrap_or(FeedbackKind::Idea)
}

fn page_of(text: Option<&str>) -> Option<FeedbackPage> {
    text.and_then(word)
}

fn number(count: i64) -> u32 {
    u32::try_from(count).unwrap_or(u32::MAX)
}

fn size(pixels: Option<i32>) -> Option<u32> {
    pixels.and_then(|pixels| u32::try_from(pixels).ok())
}

impl FeedbackRepo {
    /// The feedback of the database behind `pool`.
    pub(crate) fn new(pool: PgPool) -> FeedbackRepo {
        FeedbackRepo { pool }
    }

    /// Writes who gives feedback where the view `feedback_new` reads it.
    pub(crate) async fn set_review(&self, review: FeedbackReview) -> Result<(), sqlx::Error> {
        sqlx::query!("UPDATE feedback_review SET review = $1", review.as_str())
            .execute(&self.pool)
            .await
            .map(drop)
    }

    /// Notes an account as a friend, whose new pieces may be read for the admin, or takes that back.
    pub(crate) async fn set_friend(
        &self,
        account: UserId,
        friend: bool,
    ) -> Result<Answered, sqlx::Error> {
        if friend {
            sqlx::query!(
                "INSERT INTO feedback_friends (user_id) SELECT id FROM users WHERE id = $1 ON CONFLICT DO NOTHING",
                account.uuid()
            )
            .execute(&self.pool)
            .await?;
        } else {
            sqlx::query!(
                "DELETE FROM feedback_friends WHERE user_id = $1",
                account.uuid()
            )
            .execute(&self.pool)
            .await?;
        }
        let there = sqlx::query_scalar!(
            r#"SELECT EXISTS (SELECT 1 FROM users WHERE id = $1) AS "there!""#,
            account.uuid()
        )
        .fetch_one(&self.pool)
        .await?;
        Ok(if there {
            Answered::Done
        } else {
            Answered::Gone
        })
    }

    /// Stores a piece of `user`, unless a limit or an admin says no.
    pub(crate) async fn send(&self, user: UserId, piece: &Piece) -> Result<Sent, sqlx::Error> {
        let mut tx = mtg_db::begin(&self.pool).await?;
        sqlx::query!("SELECT pg_advisory_xact_lock($1)", SEND_LOCK)
            .execute(&mut *tx)
            .await?;
        let counts = sqlx::query!(
            r#"SELECT EXISTS (SELECT 1 FROM feedback_closed WHERE user_id = $1) AS "closed!",
                      count(*) FILTER (WHERE f.user_id = $1 AND f.made_at > now() - interval '24 hours') AS "today!",
                      count(*) FILTER (WHERE f.user_id = $1 AND NOT f.taken_back AND f.plan_id IS NULL AND f.reason IS NULL) AS "mine!",
                      count(*) FILTER (WHERE NOT f.taken_back AND f.plan_id IS NULL AND f.reason IS NULL
                          AND NOT EXISTS (SELECT 1 FROM feedback_closed c WHERE c.user_id = f.user_id)) AS "all!"
               FROM feedback f"#,
            user.uuid()
        )
        .fetch_one(&mut *tx)
        .await?;
        if counts.closed {
            return Ok(Sent::Closed);
        }
        if number(counts.today) >= MAX_FEEDBACK_PER_DAY {
            return Ok(Sent::DayLimit);
        }
        if number(counts.mine) >= MAX_FEEDBACK_OPEN_PER_USER {
            return Ok(Sent::OpenLimit);
        }
        if number(counts.all) >= MAX_FEEDBACK_OPEN {
            return Ok(Sent::BoxFull);
        }
        let marks: Vec<String> = piece
            .marks
            .iter()
            .map(|mark| mark.as_str().to_owned())
            .collect();
        sqlx::query!(
            "INSERT INTO feedback (id, user_id, kind, first, second, page, release, width, height, game, turn, step, marks)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)",
            Uuid::new_v4(),
            user.uuid(),
            piece.kind.as_str(),
            piece.first,
            piece.second,
            piece.context.page.map(FeedbackPage::as_str),
            piece.release,
            piece.context.width.filter(|width| *width > 0).map(i32::from),
            piece.context.height.filter(|height| *height > 0).map(i32::from),
            piece.game,
            piece.context.turn.map(i64::from),
            piece.context.step.map(step_text),
            &marks,
        )
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(Sent::Stored)
    }

    /// The writer's own list, newest first: their pieces and what they said "Me too" to.
    pub(crate) async fn mine(&self, user: UserId) -> Result<Vec<MyFeedback>, sqlx::Error> {
        let rows = sqlx::query!(
            r#"SELECT i.id AS "id!", i.me_too AS "me_too!", i.kind AS "kind!", i.first AS "first!", i.second AS "second!",
                      to_char(i.made_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "created_at!",
                      p.title AS "title?", p.done_in AS "done_in?", i.reason
               FROM (SELECT f.id, false AS me_too, f.kind, f.first, f.second, f.made_at, f.plan_id, f.reason
                     FROM feedback f WHERE f.user_id = $1 AND NOT f.taken_back
                     UNION ALL
                     SELECT m.plan_id, true, q.kind, '', '', m.made_at, m.plan_id, NULL
                     FROM feedback_me_too m JOIN feedback_plans q ON q.id = m.plan_id WHERE m.user_id = $1) i
               LEFT JOIN feedback_plans p ON p.id = i.plan_id
               ORDER BY i.made_at DESC, i.id LIMIT $2"#,
            user.uuid(),
            LIST_ROWS,
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|row| MyFeedback {
                id: row.id.to_string(),
                me_too: row.me_too,
                kind: kind_of(&row.kind),
                first: row.first,
                second: row.second,
                created_at: row.created_at,
                state: state_of(
                    row.title.is_some(),
                    row.done_in.is_some(),
                    row.reason.is_some(),
                ),
                title: row.title,
                reason: row.reason,
                done_in: row.done_in,
            })
            .collect())
    }

    /// How many pieces the account may still send today, and whether its feedback is closed.
    pub(crate) async fn allowance(&self, user: UserId) -> Result<(u32, bool), sqlx::Error> {
        let row = sqlx::query!(
            r#"SELECT count(*) AS "today!",
                      EXISTS (SELECT 1 FROM feedback_closed WHERE user_id = $1) AS "closed!"
               FROM feedback WHERE user_id = $1 AND made_at > now() - interval '24 hours'"#,
            user.uuid()
        )
        .fetch_one(&self.pool)
        .await?;
        Ok((
            MAX_FEEDBACK_PER_DAY.saturating_sub(number(row.today)),
            row.closed,
        ))
    }

    /// Takes back a piece of `user`: its words go, and it still counts for the day. False when they have none such.
    pub(crate) async fn take_back(&self, user: UserId, id: Uuid) -> Result<bool, sqlx::Error> {
        let taken = sqlx::query!(
            "UPDATE feedback SET taken_back = true, first = '', second = '', game = NULL, marks = '{}'
             WHERE id = $1 AND user_id = $2 AND NOT taken_back",
            id,
            user.uuid()
        )
        .execute(&self.pool)
        .await?;
        Ok(taken.rows_affected() > 0)
    }

    /// What is planned and not done, newest first.
    pub(crate) async fn planned(&self, user: UserId) -> Result<Vec<PlannedFeedback>, sqlx::Error> {
        let rows = sqlx::query!(
            r#"SELECT p.id, p.title, p.kind,
                      (EXISTS (SELECT 1 FROM feedback f WHERE f.plan_id = p.id AND f.user_id = $1 AND NOT f.taken_back)
                       OR EXISTS (SELECT 1 FROM feedback_me_too m WHERE m.plan_id = p.id AND m.user_id = $1)) AS "mine!"
               FROM feedback_plans p WHERE p.done_in IS NULL
               ORDER BY p.made_at DESC, p.id LIMIT $2"#,
            user.uuid(),
            LIST_ROWS,
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|row| PlannedFeedback {
                id: row.id.to_string(),
                title: row.title,
                kind: kind_of(&row.kind),
                mine: row.mine,
            })
            .collect())
    }

    /// Counts `user` for a plan that is not done, once however often they say it. False when there is no such plan.
    pub(crate) async fn me_too(&self, user: UserId, plan: Uuid) -> Result<bool, sqlx::Error> {
        let mut tx = mtg_db::begin(&self.pool).await?;
        let there = sqlx::query!(
            "SELECT id FROM feedback_plans WHERE id = $1 AND done_in IS NULL FOR SHARE",
            plan
        )
        .fetch_optional(&mut *tx)
        .await?
        .is_some();
        if there {
            sqlx::query!(
                "INSERT INTO feedback_me_too (plan_id, user_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
                plan,
                user.uuid()
            )
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(there)
    }

    /// Takes a "Me too" of `user` back; false when there was none.
    pub(crate) async fn not_me(&self, user: UserId, plan: Uuid) -> Result<bool, sqlx::Error> {
        let gone = sqlx::query!(
            "DELETE FROM feedback_me_too WHERE plan_id = $1 AND user_id = $2",
            plan,
            user.uuid()
        )
        .execute(&self.pool)
        .await?;
        Ok(gone.rows_affected() > 0)
    }

    /// The admin's list: the pieces `filter` lets through, newest first, and whether older ones follow.
    pub(crate) async fn list(
        &self,
        filter: &Filter,
    ) -> Result<(Vec<AdminFeedback>, bool), sqlx::Error> {
        let (which, plan) = match filter.shelf {
            Shelf::New => ("new", None),
            Shelf::NotNow => ("not_now", None),
            Shelf::Closed => ("closed", None),
            Shelf::Plan(plan) => ("plan", Some(plan)),
        };
        let rows = sqlx::query!(
            r#"SELECT f.id, f.user_id, u.username, (c.user_id IS NOT NULL) AS "closed!",
                      (u.is_admin OR EXISTS (SELECT 1 FROM feedback_friends k WHERE k.user_id = f.user_id)) AS "friend!", f.kind, f.first, f.second, f.page,
                      f.release, f.width, f.height, f.game, f.turn, f.step, f.marks, f.reason,
                      (p.id IS NOT NULL) AS "planned!", (p.done_in IS NOT NULL) AS "done!",
                      to_char(f.made_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "created_at!"
               FROM feedback f
               JOIN users u ON u.id = f.user_id
               LEFT JOIN feedback_closed c ON c.user_id = f.user_id
               LEFT JOIN feedback_plans p ON p.id = f.plan_id
               WHERE NOT f.taken_back
                 AND CASE $1::text
                       WHEN 'new' THEN f.plan_id IS NULL AND f.reason IS NULL AND c.user_id IS NULL
                       WHEN 'not_now' THEN f.reason IS NOT NULL
                       WHEN 'closed' THEN c.user_id IS NOT NULL
                       ELSE f.plan_id = $2::uuid
                     END
                 AND ($3::text IS NULL OR f.kind = $3)
                 AND ($4::text IS NULL OR f.page = $4)
                 AND ($5::uuid IS NULL OR f.seq < (SELECT b.seq FROM feedback b WHERE b.id = $5))
               ORDER BY f.seq DESC LIMIT $6"#,
            which,
            plan,
            filter.kind.map(FeedbackKind::as_str),
            filter.page.map(FeedbackPage::as_str),
            filter.before,
            i64::from(FEEDBACK_PAGE_ROWS) + 1,
        )
        .fetch_all(&self.pool)
        .await?;
        let rows_a_page = usize::try_from(FEEDBACK_PAGE_ROWS).unwrap_or(usize::MAX);
        let more = rows.len() > rows_a_page;
        let items = rows
            .into_iter()
            .take(rows_a_page)
            .map(|row| AdminFeedback {
                id: row.id.to_string(),
                account: row.user_id.to_string(),
                username: row.username,
                closed: row.closed,
                friend: row.friend,
                kind: kind_of(&row.kind),
                first: row.first,
                second: row.second,
                page: page_of(row.page.as_deref()),
                version: row.release,
                width: size(row.width),
                height: size(row.height),
                game: row.game.map(|game| game.to_string()),
                turn: row.turn.and_then(|turn| u32::try_from(turn).ok()),
                step: row.step.as_deref().and_then(word),
                marks: row.marks.iter().filter_map(|mark| word(mark)).collect(),
                created_at: row.created_at,
                state: state_of(row.planned, row.done, row.reason.is_some()),
                reason: row.reason,
            })
            .collect();
        Ok((items, more))
    }

    /// How much stands in each state.
    pub(crate) async fn counts(&self) -> Result<FeedbackCounts, sqlx::Error> {
        let row = sqlx::query!(
            r#"SELECT (SELECT count(*) FROM feedback f WHERE NOT f.taken_back AND f.plan_id IS NULL AND f.reason IS NULL
                         AND NOT EXISTS (SELECT 1 FROM feedback_closed c WHERE c.user_id = f.user_id)) AS "new!",
                      (SELECT count(*) FROM feedback_plans WHERE done_in IS NULL) AS "planned!",
                      (SELECT count(*) FROM feedback WHERE NOT taken_back AND reason IS NOT NULL) AS "not_now!",
                      (SELECT count(*) FROM feedback_plans WHERE done_in IS NOT NULL) AS "done!",
                      (SELECT count(*) FROM feedback_closed) AS "closed!""#
        )
        .fetch_one(&self.pool)
        .await?;
        Ok(FeedbackCounts {
            new: number(row.new),
            planned: number(row.planned),
            not_now: number(row.not_now),
            done: number(row.done),
            closed: number(row.closed),
        })
    }

    /// Every plan, newest first.
    pub(crate) async fn plans(&self) -> Result<Vec<AdminPlan>, sqlx::Error> {
        let rows = sqlx::query!(
            r#"SELECT p.id, p.title, p.kind, p.page, p.release, p.done_in,
                      (SELECT count(*) FROM feedback_said s WHERE s.plan_id = p.id) AS "count!",
                      to_char(p.made_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "created_at!"
               FROM feedback_plans p ORDER BY p.done_in IS NOT NULL, p.made_at DESC, p.id LIMIT $1"#,
            PLAN_ROWS
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|row| AdminPlan {
                id: row.id.to_string(),
                title: row.title,
                kind: kind_of(&row.kind),
                page: page_of(row.page.as_deref()),
                version: row.release,
                count: number(row.count),
                done_in: row.done_in,
                created_at: row.created_at,
            })
            .collect())
    }

    /// The two texts of an unanswered or answered piece, for comparing a title with them.
    pub(crate) async fn texts(&self, id: Uuid) -> Result<Option<(String, String)>, sqlx::Error> {
        let row = sqlx::query!(
            "SELECT first, second FROM feedback WHERE id = $1 AND NOT taken_back",
            id
        )
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.map(|row| (row.first, row.second)))
    }

    /// Plans a piece under a new plan.
    pub(crate) async fn plan_new(&self, id: Uuid, plan: &NewPlan) -> Result<Answered, sqlx::Error> {
        let mut tx = mtg_db::begin(&self.pool).await?;
        if let Some(stop) = lock_open(&mut tx, id).await? {
            return Ok(stop);
        }
        let made = Uuid::new_v4();
        sqlx::query!(
            "INSERT INTO feedback_plans (id, title, kind, page, release)
             SELECT $1, $2, $3, $4, f.release FROM feedback f WHERE f.id = $5",
            made,
            plan.title,
            plan.kind.as_str(),
            plan.page.map(FeedbackPage::as_str),
            id
        )
        .execute(&mut *tx)
        .await?;
        sqlx::query!("UPDATE feedback SET plan_id = $2 WHERE id = $1", id, made)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(Answered::Done)
    }

    /// Puts a piece under a plan that exists.
    pub(crate) async fn plan_under(&self, id: Uuid, plan: Uuid) -> Result<Answered, sqlx::Error> {
        let mut tx = mtg_db::begin(&self.pool).await?;
        if let Some(stop) = lock_open(&mut tx, id).await? {
            return Ok(stop);
        }
        let put = sqlx::query!(
            "UPDATE feedback SET plan_id = p.id FROM feedback_plans p WHERE feedback.id = $1 AND p.id = $2",
            id,
            plan
        )
        .execute(&mut *tx)
        .await?;
        if put.rows_affected() == 0 {
            return Ok(Answered::Gone);
        }
        tx.commit().await?;
        Ok(Answered::Done)
    }

    /// Answers a piece with "Not now" and why.
    pub(crate) async fn not_now(&self, id: Uuid, reason: &str) -> Result<Answered, sqlx::Error> {
        let mut tx = mtg_db::begin(&self.pool).await?;
        if let Some(stop) = lock_open(&mut tx, id).await? {
            return Ok(stop);
        }
        sqlx::query!("UPDATE feedback SET reason = $2 WHERE id = $1", id, reason)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(Answered::Done)
    }

    /// Makes a piece new again. A plan it leaves with nobody behind it goes.
    pub(crate) async fn reopen(&self, id: Uuid) -> Result<Answered, sqlx::Error> {
        let mut tx = mtg_db::begin(&self.pool).await?;
        let Some(row) = sqlx::query!(
            "SELECT plan_id FROM feedback WHERE id = $1 AND NOT taken_back FOR UPDATE",
            id
        )
        .fetch_optional(&mut *tx)
        .await?
        else {
            return Ok(Answered::Gone);
        };
        sqlx::query!(
            "UPDATE feedback SET plan_id = NULL, reason = NULL WHERE id = $1",
            id
        )
        .execute(&mut *tx)
        .await?;
        if let Some(plan) = row.plan_id {
            sqlx::query!(
                "DELETE FROM feedback_plans p WHERE p.id = $1
                 AND NOT EXISTS (SELECT 1 FROM feedback f WHERE f.plan_id = p.id)
                 AND NOT EXISTS (SELECT 1 FROM feedback_me_too m WHERE m.plan_id = p.id)",
                plan
            )
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(Answered::Done)
    }

    /// Marks a plan done in `version`, or planned again with none.
    pub(crate) async fn set_done(
        &self,
        plan: Uuid,
        version: Option<&str>,
    ) -> Result<Answered, sqlx::Error> {
        let set = sqlx::query!(
            "UPDATE feedback_plans SET done_in = $2 WHERE id = $1",
            plan,
            version
        )
        .execute(&self.pool)
        .await?;
        Ok(if set.rows_affected() == 0 {
            Answered::Gone
        } else {
            Answered::Done
        })
    }

    /// Closes the feedback of an account, or opens it again. An admin's stays open.
    pub(crate) async fn set_closed(
        &self,
        account: UserId,
        closed: bool,
    ) -> Result<Answered, sqlx::Error> {
        let mut tx = mtg_db::begin(&self.pool).await?;
        let Some(row) = sqlx::query!(
            "SELECT is_admin FROM users WHERE id = $1 FOR UPDATE",
            account.uuid()
        )
        .fetch_optional(&mut *tx)
        .await?
        else {
            return Ok(Answered::Gone);
        };
        if row.is_admin && closed {
            return Ok(Answered::Admin);
        }
        if closed {
            sqlx::query!(
                "INSERT INTO feedback_closed (user_id) VALUES ($1) ON CONFLICT DO NOTHING",
                account.uuid()
            )
            .execute(&mut *tx)
            .await?;
        } else {
            sqlx::query!(
                "DELETE FROM feedback_closed WHERE user_id = $1",
                account.uuid()
            )
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(Answered::Done)
    }
}

/// What became of a piece, from what stands beside it.
fn state_of(planned: bool, done: bool, reason: bool) -> FeedbackState {
    match (planned, done, reason) {
        (true, true, _) => FeedbackState::Done,
        (true, false, _) => FeedbackState::Planned,
        (false, _, true) => FeedbackState::NotNow,
        (false, _, false) => FeedbackState::New,
    }
}

/// Locks an unanswered piece until `tx` ends; `Some` says to stop.
async fn lock_open(tx: &mut sqlx::PgConnection, id: Uuid) -> Result<Option<Answered>, sqlx::Error> {
    let row = sqlx::query!(
        r#"SELECT (plan_id IS NOT NULL OR reason IS NOT NULL) AS "answered!"
           FROM feedback WHERE id = $1 AND NOT taken_back FOR UPDATE"#,
        id
    )
    .fetch_optional(&mut *tx)
    .await?;
    Ok(match row {
        None => Some(Answered::Gone),
        Some(row) if row.answered => Some(Answered::Already),
        Some(_) => None,
    })
}

#[cfg(test)]
mod tests {
    //! Goal: a stored word reads back as the value it was written from, one of no list as none, and a piece's state follows from its plan and reason.
    use rstest::rstest;

    use super::*;

    #[test]
    fn steps_and_pages_come_back_as_they_were_written() {
        for step in [
            Step::Untap,
            Step::Main1,
            Step::FirstStrikeDamage,
            Step::Cleanup,
        ] {
            assert_eq!(word::<Step>(&step_text(step)), Some(step));
        }
        for page in FeedbackPage::ALL {
            assert_eq!(page_of(Some(page.as_str())), Some(page));
        }
        assert_eq!(page_of(Some("no_such_page")), None);
        assert_eq!(page_of(None), None);
    }

    #[rstest]
    #[case(false, false, false, FeedbackState::New)]
    #[case(false, false, true, FeedbackState::NotNow)]
    #[case(true, false, false, FeedbackState::Planned)]
    #[case(true, true, false, FeedbackState::Done)]
    fn the_state_follows_from_plan_and_reason(
        #[case] planned: bool,
        #[case] done: bool,
        #[case] reason: bool,
        #[case] state: FeedbackState,
    ) {
        assert_eq!(state_of(planned, done, reason), state);
    }
}
