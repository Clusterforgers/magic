//! The tables of the player statistics: facts per game and seat, and who shows theirs.

use std::collections::{BTreeMap, HashMap};

use mtg_protocol::rest::{BestMoment, ReplayMoment, StatsGames};
use mtg_stats::{FACTS_VERSION, GameFacts, SeatFacts};
use sqlx::PgPool;
use uuid::Uuid;

use super::count::Counted;
use crate::game_id::GameId;
use crate::records::RecordError;
use crate::user_id::UserId;

/// The facts and the sharing switches; clones share the pool.
#[derive(Debug, Clone)]
pub(crate) struct StatsStore {
    pool: PgPool,
}

/// An account whose statistics may be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Account {
    pub(crate) id: Uuid,
    pub(crate) name: String,
}

/// A counted game without its facts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CountedGame {
    pub(crate) id: GameId,
    /// When it ended, as `YYYY-MM-DDTHH:MM:SSZ` (UTC).
    pub(crate) date: String,
    pub(crate) kind: StatsGames,
    pub(crate) seats: Vec<SeatRow>,
}

/// Who sat at a seat of a counted game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SeatRow {
    pub(crate) name: String,
    pub(crate) user: Option<Uuid>,
    pub(crate) bot: bool,
    pub(crate) deck: Option<String>,
    pub(crate) deck_public: bool,
}

/// Where the count of one game stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Standing {
    /// Its facts are there.
    Counted,
    /// It is over and its facts are not written yet.
    Waiting,
    /// It cannot be counted.
    Failed,
}

fn version() -> i32 {
    i32::try_from(FACTS_VERSION).unwrap_or(i32::MAX)
}

fn signed(count: u32) -> i32 {
    i32::try_from(count).unwrap_or(i32::MAX)
}

fn unsigned(count: i32) -> u32 {
    u32::try_from(count).unwrap_or(0)
}

const fn key(kind: StatsGames) -> &'static str {
    match kind {
        StatsGames::People => "people",
        StatsGames::Bots => "bots",
        StatsGames::Delves => "delves",
    }
}

fn kind(key: &str) -> Result<StatsGames, RecordError> {
    [StatsGames::People, StatsGames::Bots, StatsGames::Delves]
        .into_iter()
        .find(|kind| self::key(*kind) == key)
        .ok_or_else(|| RecordError::Corrupt(format!("unknown kind of game {key:?}")))
}

/// How many moments of one game, and of one kind, stand among a player's best.
const MOST_OF_A_GAME: usize = 2;
const MOST_OF_A_KIND: usize = 2;

impl StatsStore {
    /// The tables in `pool`.
    pub(crate) fn new(pool: PgPool) -> StatsStore {
        StatsStore { pool }
    }

    /// The best moments of `user` over their games of `kind`, the best first, at most `most`.
    pub(crate) async fn best_moments(
        &self,
        user: Uuid,
        kind: StatsGames,
        most: usize,
    ) -> Result<Vec<BestMoment>, RecordError> {
        let rows = sqlx::query!(
            r#"SELECT m.game_id, m.moment,
                      to_char(COALESCE(g.finished_at, g.created_at) AT TIME ZONE 'UTC',
                              'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "date!",
                      ARRAY(SELECT s.name FROM seats s WHERE s.game_id = m.game_id ORDER BY s.seat) AS "names!: Vec<String>"
               FROM (
                   SELECT m.*, row_number() OVER (PARTITION BY m.moment ->> 'kind'
                                                  ORDER BY m.weight DESC, m.game_id, m.place) AS rank
                   FROM game_moments m
                   WHERE m.user_id = $1
                     AND (SELECT f.kind FROM game_facts f WHERE f.game_id = m.game_id) = $2
               ) m
               JOIN games g ON g.id = m.game_id
               -- A few more of each kind than are shown, since those of one great game are thinned out.
               WHERE m.rank <= 8
               ORDER BY m.weight DESC, m.game_id, m.place"#,
            user,
            key(kind),
        )
        .fetch_all(&self.pool)
        .await?;
        // The page shows many sides of a player, not one great game or their ten biggest hits.
        let mut best: Vec<BestMoment> = Vec::new();
        for row in rows {
            // A moment of a kind this server does not know is left out.
            let Ok(moment) = serde_json::from_value::<ReplayMoment>(row.moment) else {
                continue;
            };
            let game = GameId(row.game_id).to_string();
            if best.iter().filter(|one| one.game == game).count() >= MOST_OF_A_GAME
                || best
                    .iter()
                    .filter(|one| one.moment.kind == moment.kind)
                    .count()
                    >= MOST_OF_A_KIND
            {
                continue;
            }
            best.push(BestMoment {
                game,
                date: row.date,
                names: row.names,
                moment,
            });
            if best.len() == most {
                break;
            }
        }
        Ok(best)
    }

    /// The finished games without facts of this version, those that could not be counted before included, newest first.
    pub(crate) async fn uncounted(&self) -> Result<Vec<GameId>, RecordError> {
        let ids = sqlx::query_scalar!(
            "SELECT g.id FROM games g LEFT JOIN game_facts f ON f.game_id = g.id
             WHERE g.status = 'finished'
               AND (f.game_id IS NULL OR f.version <> $1 OR f.failure IS NOT NULL)
               AND NOT EXISTS (SELECT 1 FROM game_origins o WHERE o.game_id = g.id)
             ORDER BY COALESCE(g.finished_at, g.created_at) DESC, g.id",
            version(),
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(ids.into_iter().map(GameId).collect())
    }

    /// Writes the facts of `game`, in place of any it had.
    pub(crate) async fn write(&self, game: GameId, counted: &Counted) -> Result<(), RecordError> {
        let seats = counted.facts.seats.iter().zip(&counted.seats);
        let numbers: Vec<i32> =
            (0..signed(u32::try_from(seats.len()).unwrap_or(u32::MAX))).collect();
        let (mut bots, mut decks, mut public, mut facts) = (vec![], vec![], vec![], vec![]);
        for (seat, told) in seats {
            bots.push(told.bot);
            decks.push(told.deck.clone());
            public.push(told.deck_public);
            facts.push(serde_json::to_value(seat).map_err(|e| RecordError::Encode(e.to_string()))?);
        }
        let teams: Option<Vec<i32>> = counted
            .facts
            .teams
            .as_ref()
            .map(|teams| teams.iter().copied().map(signed).collect());
        let mut tx = mtg_db::begin(&self.pool).await?;
        sqlx::query!("DELETE FROM game_facts WHERE game_id = $1", game.uuid())
            .execute(&mut *tx)
            .await?;
        sqlx::query!(
            "INSERT INTO game_facts (game_id, version, kind, turns, skipped, teams)
             VALUES ($1, $2, $3, $4, $5, $6)",
            game.uuid(),
            signed(counted.facts.version),
            key(counted.kind),
            signed(counted.facts.turns),
            signed(counted.facts.skipped),
            teams.as_deref(),
        )
        .execute(&mut *tx)
        .await?;
        sqlx::query!(
            "INSERT INTO seat_facts (game_id, seat, bot, deck, deck_public, facts)
             SELECT $1, t.seat, t.bot, t.deck, t.deck_public, t.facts
             FROM unnest($2::int4[], $3::bool[], $4::text[], $5::bool[], $6::jsonb[])
                  AS t(seat, bot, deck, deck_public, facts)",
            game.uuid(),
            &numbers[..],
            &bots[..],
            // A deck may have no name: the macro cannot see that elements may be NULL.
            &decks[..] as _,
            &public[..],
            &facts[..],
        )
        .execute(&mut *tx)
        .await?;
        Ok(tx.commit().await?)
    }

    /// Notes that `game` cannot be counted, in place of any facts it had.
    pub(crate) async fn write_failure(
        &self,
        game: GameId,
        detail: &str,
    ) -> Result<(), RecordError> {
        let mut tx = mtg_db::begin(&self.pool).await?;
        sqlx::query!("DELETE FROM game_facts WHERE game_id = $1", game.uuid())
            .execute(&mut *tx)
            .await?;
        sqlx::query!(
            "INSERT INTO game_facts (game_id, version, failure)
             SELECT id, $2, $3 FROM games WHERE id = $1",
            game.uuid(),
            version(),
            detail,
        )
        .execute(&mut *tx)
        .await?;
        Ok(tx.commit().await?)
    }

    /// The accounts `reader` may see: itself, and those it finished a game with that show their statistics.
    pub(crate) async fn visible_to(&self, reader: UserId) -> Result<Vec<Account>, RecordError> {
        let rows = sqlx::query!(
            "SELECT u.id, u.username FROM users u
             WHERE u.id = $1
                OR (u.show_stats AND EXISTS (
                       SELECT 1 FROM seats mine
                       JOIN games g ON g.id = mine.game_id AND g.status = 'finished'
                       JOIN seats theirs ON theirs.game_id = mine.game_id
                       WHERE mine.user_id = $1 AND theirs.user_id = u.id
                         AND NOT EXISTS (SELECT 1 FROM game_origins o WHERE o.game_id = g.id)))
             ORDER BY u.username_key",
            reader.uuid(),
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|row| Account {
                id: row.id,
                name: row.username,
            })
            .collect())
    }

    /// The counted games with a seat of one of `users`, and `game` if it is named and counted, oldest first.
    pub(crate) async fn games_of(
        &self,
        users: &[Uuid],
        game: Option<GameId>,
    ) -> Result<Vec<CountedGame>, RecordError> {
        let rows = sqlx::query!(
            r#"SELECT g.id, f.kind AS "kind!", s.seat, s.name, s.user_id, c.bot, c.deck, c.deck_public,
                      to_char(COALESCE(g.finished_at, g.created_at) AT TIME ZONE 'UTC',
                              'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "date!"
               FROM games g
               JOIN game_facts f ON f.game_id = g.id AND f.version = $2 AND f.failure IS NULL
               JOIN seats s ON s.game_id = g.id
               JOIN seat_facts c ON c.game_id = g.id AND c.seat = s.seat
               WHERE g.status = 'finished'
                 AND g.id IN (SELECT game_id FROM seats WHERE user_id = ANY($1) UNION SELECT $3::uuid)
               ORDER BY COALESCE(g.finished_at, g.created_at), g.id, s.seat"#,
            users,
            version(),
            game.map(GameId::uuid),
        )
        .fetch_all(&self.pool)
        .await?;
        let mut games: Vec<CountedGame> = Vec::new();
        for row in rows {
            let seat = SeatRow {
                name: row.name,
                user: row.user_id,
                bot: row.bot,
                deck: row.deck,
                deck_public: row.deck_public,
            };
            match games.last_mut().filter(|game| game.id.uuid() == row.id) {
                Some(game) => game.seats.push(seat),
                None => games.push(CountedGame {
                    id: GameId(row.id),
                    date: row.date,
                    kind: kind(&row.kind)?,
                    seats: vec![seat],
                }),
            }
        }
        Ok(games)
    }

    /// The facts of `games`; one without facts of this version is left out.
    pub(crate) async fn facts_of(
        &self,
        games: &[GameId],
    ) -> Result<HashMap<GameId, GameFacts>, RecordError> {
        let ids: Vec<Uuid> = games.iter().map(|game| game.uuid()).collect();
        let heads = sqlx::query!(
            "SELECT game_id, turns, skipped, teams FROM game_facts
             WHERE game_id = ANY($1) AND version = $2 AND failure IS NULL",
            &ids[..],
            version(),
        )
        .fetch_all(&self.pool)
        .await?;
        let mut facts: HashMap<GameId, GameFacts> = heads
            .into_iter()
            .map(|row| {
                let facts = GameFacts {
                    version: FACTS_VERSION,
                    ended: true,
                    turns: unsigned(row.turns),
                    skipped: unsigned(row.skipped),
                    teams: row
                        .teams
                        .map(|teams| teams.into_iter().map(unsigned).collect()),
                    seats: Vec::new(),
                };
                (GameId(row.game_id), facts)
            })
            .collect();
        let seats = sqlx::query!(
            r#"SELECT game_id, facts::text AS "facts!" FROM seat_facts
               WHERE game_id = ANY($1) ORDER BY game_id, seat"#,
            &ids[..],
        )
        .fetch_all(&self.pool)
        .await?;
        for row in seats {
            let Some(game) = facts.get_mut(&GameId(row.game_id)) else {
                continue;
            };
            let seat: SeatFacts = serde_json::from_str(&row.facts)
                .map_err(|error| RecordError::Corrupt(format!("facts of a seat: {error}")))?;
            game.seats.push(seat);
        }
        Ok(facts)
    }

    /// How many finished games of each of `users` are still to be counted, by kind, read off their recipes; an account
    /// without any is left out.
    pub(crate) async fn waiting(
        &self,
        users: &[Uuid],
    ) -> Result<HashMap<Uuid, BTreeMap<StatsGames, u32>>, RecordError> {
        let rows = sqlx::query!(
            r#"SELECT user_id AS "user!", kind AS "kind!", count(*) AS "games!" FROM (
                   SELECT s.user_id, CASE
                       WHEN g.recipe ? 'campaign' THEN 'delves'
                       WHEN jsonb_array_length(g.recipe -> 'decks')
                            - COALESCE(jsonb_array_length(g.recipe -> 'bots'), 0) >= 2 THEN 'people'
                       ELSE 'bots' END AS kind
                   FROM seats s JOIN games g ON g.id = s.game_id AND g.status = 'finished'
                   LEFT JOIN game_facts f ON f.game_id = g.id AND f.version = $2
                   WHERE s.user_id = ANY($1) AND f.game_id IS NULL
                     AND NOT EXISTS (SELECT 1 FROM game_origins o WHERE o.game_id = g.id)
               ) waiting GROUP BY user_id, kind"#,
            users,
            version(),
        )
        .fetch_all(&self.pool)
        .await?;
        let mut waiting: HashMap<Uuid, BTreeMap<StatsGames, u32>> = HashMap::new();
        for row in rows {
            let games = u32::try_from(row.games).unwrap_or(u32::MAX);
            let of = waiting.entry(row.user).or_default();
            of.insert(kind(&row.kind)?, games);
        }
        Ok(waiting)
    }

    /// The accounts of `game` that show their statistics to those they finished a game with.
    pub(crate) async fn shown_at(&self, game: GameId) -> Result<Vec<Account>, RecordError> {
        let rows = sqlx::query!(
            "SELECT u.id, u.username FROM seats s JOIN users u ON u.id = s.user_id
             WHERE s.game_id = $1 AND u.show_stats",
            game.uuid(),
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|row| Account {
                id: row.id,
                name: row.username,
            })
            .collect())
    }

    /// Where the count of `game` stands; none unless it is over and `user`, when one is named, held a seat in it.
    pub(crate) async fn standing(
        &self,
        game: GameId,
        user: Option<UserId>,
    ) -> Result<Option<Standing>, RecordError> {
        let row = sqlx::query!(
            r#"SELECT f.version AS "version?", f.failure FROM games g
               LEFT JOIN game_facts f ON f.game_id = g.id
               WHERE g.id = $1 AND g.status = 'finished'
                 AND ($2::uuid IS NULL
                      OR EXISTS (SELECT 1 FROM seats s WHERE s.game_id = g.id AND s.user_id = $2))
                 AND NOT EXISTS (SELECT 1 FROM game_origins o WHERE o.game_id = g.id)"#,
            game.uuid(),
            user.map(UserId::uuid),
        )
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.map(|row| {
            if row.version != Some(version()) {
                Standing::Waiting
            } else if row.failure.is_some() {
                Standing::Failed
            } else {
                Standing::Counted
            }
        }))
    }

    /// Whether `user` shows its statistics to those it played with.
    pub(crate) async fn shares(&self, user: UserId) -> Result<bool, RecordError> {
        let show = sqlx::query_scalar!("SELECT show_stats FROM users WHERE id = $1", user.uuid())
            .fetch_optional(&self.pool)
            .await?;
        Ok(show.unwrap_or(false))
    }

    /// Sets whether `user` shows its statistics.
    pub(crate) async fn set_shares(&self, user: UserId, show: bool) -> Result<(), RecordError> {
        sqlx::query!(
            "UPDATE users SET show_stats = $2 WHERE id = $1",
            user.uuid(),
            show,
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }
}
