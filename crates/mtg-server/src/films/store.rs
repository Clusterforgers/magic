//! The tables of the films: one row per finished game and one per page of each viewer.

use std::collections::HashMap;

use mtg_core::ids::ObjectId;
use mtg_protocol::film::FILM_FORMAT;
use mtg_protocol::rest::ReplaySource;
use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

use super::shoot::{Film, Shown};
use crate::game_id::GameId;
use crate::pg_store::unflushed;
use crate::records::RecordError;

/// The stored films; clones share the pool.
#[derive(Debug, Clone)]
pub(crate) struct FilmStore {
    pool: PgPool,
}

/// What is stored of a game's film beside its pages.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct StoredFilm {
    /// The format it was written in.
    pub(crate) format: u32,
    pub(crate) source: ReplaySource,
    /// How many steps it has; 0 for a game of which nothing folds.
    pub(crate) steps: u32,
    /// The head in that format; none without steps.
    pub(crate) head: Option<Value>,
}

/// A page as it is stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StoredPage {
    /// The format of the film.
    pub(crate) format: u32,
    /// How many steps the whole film has.
    pub(crate) steps: u32,
    /// The packed page; none for one the film does not have.
    pub(crate) packed: Option<Vec<u8>>,
}

const fn key(source: ReplaySource) -> &'static str {
    match source {
        ReplaySource::Recorded => "recorded",
        ReplaySource::Rebuilt => "rebuilt",
    }
}

fn source(key: &str) -> Result<ReplaySource, RecordError> {
    [ReplaySource::Recorded, ReplaySource::Rebuilt]
        .into_iter()
        .find(|source| self::key(*source) == key)
        .ok_or_else(|| RecordError::Corrupt(format!("unknown source of a film {key:?}")))
}

fn signed(count: impl TryInto<i32>) -> i32 {
    count.try_into().unwrap_or(i32::MAX)
}

fn unsigned(count: i32) -> u32 {
    u32::try_from(count).unwrap_or(0)
}

/// Lists the moments of the films of `games` under the accounts they belong to. The end of a game counts as the hit that
/// brought it, since every game has one; a game played on from a replay lists none.
async fn list(tx: &mut sqlx::PgConnection, games: &[Uuid]) -> Result<(), RecordError> {
    sqlx::query!(
        "INSERT INTO game_moments (game_id, place, user_id, weight, moment)
         SELECT f.game_id, (m.place - 1)::int4, s.user_id,
                CASE WHEN m.moment ->> 'kind' = 'End' THEN LEAST(95, 40 + (m.moment ->> 'amount')::int8)::int4
                     ELSE (m.moment ->> 'weight')::int4 END,
                m.moment
         FROM game_films f
         CROSS JOIN LATERAL jsonb_array_elements(f.head -> 'moments') WITH ORDINALITY AS m(moment, place)
         JOIN seats s ON s.game_id = f.game_id AND s.seat = (m.moment ->> 'seat')::int4 AND s.user_id IS NOT NULL
         WHERE f.game_id = ANY($1)
           AND (m.moment ->> 'kind' <> 'End' OR m.moment ->> 'amount' IS NOT NULL)
           AND NOT EXISTS (SELECT 1 FROM game_origins o WHERE o.game_id = f.game_id)
         ON CONFLICT DO NOTHING",
        games,
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "UPDATE game_films SET listed = true WHERE game_id = ANY($1)",
        games
    )
    .execute(&mut *tx)
    .await?;
    Ok(())
}

/// A whole film as it is stored.
#[derive(Debug)]
pub(crate) struct FilmPages {
    pub(crate) format: u32,
    /// The packed pages by viewer and number.
    pub(crate) pages: HashMap<(usize, usize), Vec<u8>>,
}

impl FilmStore {
    /// The tables in `pool`.
    pub(crate) fn new(pool: PgPool) -> FilmStore {
        FilmStore { pool }
    }

    /// The film of `game`; none while it was not made.
    pub(crate) async fn get(&self, game: GameId) -> Result<Option<StoredFilm>, RecordError> {
        let row = sqlx::query!(
            "SELECT format, source, steps, head FROM game_films WHERE game_id = $1",
            game.uuid(),
        )
        .fetch_optional(&self.pool)
        .await?;
        row.map(|row| {
            Ok(StoredFilm {
                format: unsigned(row.format),
                source: source(&row.source)?,
                steps: unsigned(row.steps),
                head: row.head,
            })
        })
        .transpose()
    }

    /// Page `page` of the film of `game` as `viewer` saw it; none while the film was not made.
    pub(crate) async fn page(
        &self,
        game: GameId,
        viewer: usize,
        page: usize,
    ) -> Result<Option<StoredPage>, RecordError> {
        let row = sqlx::query!(
            r#"SELECT f.format, f.steps, p.steps AS "packed?" FROM game_films f
               LEFT JOIN game_film_pages p ON p.game_id = f.game_id AND p.viewer = $2 AND p.page = $3
               WHERE f.game_id = $1"#,
            game.uuid(),
            signed(viewer),
            signed(page),
        )
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.map(|row| StoredPage {
            format: unsigned(row.format),
            steps: unsigned(row.steps),
            packed: row.packed,
        }))
    }

    /// Every page of the film of `game`; none while the film was not made.
    pub(crate) async fn pages(&self, game: GameId) -> Result<Option<FilmPages>, RecordError> {
        let format = sqlx::query_scalar!(
            "SELECT format FROM game_films WHERE game_id = $1",
            game.uuid()
        )
        .fetch_optional(&self.pool)
        .await?;
        let Some(format) = format else {
            return Ok(None);
        };
        let rows = sqlx::query!(
            "SELECT viewer, page, steps FROM game_film_pages WHERE game_id = $1",
            game.uuid(),
        )
        .fetch_all(&self.pool)
        .await?;
        let place = |number: i32| usize::try_from(number).unwrap_or(usize::MAX);
        Ok(Some(FilmPages {
            format: unsigned(format),
            pages: rows
                .into_iter()
                .map(|row| ((place(row.viewer), place(row.page)), row.steps))
                .collect(),
        }))
    }

    /// Writes the film of `game`, in place of any it had. The commit does not wait for the disk: a film lost with the
    /// database's last moments is made again.
    pub(crate) async fn write(&self, game: GameId, film: &Film) -> Result<(), RecordError> {
        let head = if film.steps == 0 {
            None
        } else {
            Some(
                serde_json::to_value(&film.head)
                    .map_err(|error| RecordError::Encode(error.to_string()))?,
            )
        };
        let (mut viewers, mut numbers, mut packed) = (vec![], vec![], vec![]);
        for (viewer, pages) in film.pages.iter().enumerate() {
            for (number, page) in pages.iter().enumerate() {
                viewers.push(signed(viewer));
                numbers.push(signed(number));
                packed.push(page.to_vec());
            }
        }
        let mut tx = unflushed(&self.pool).await?;
        sqlx::query!("DELETE FROM game_films WHERE game_id = $1", game.uuid())
            .execute(&mut *tx)
            .await?;
        sqlx::query!(
            "INSERT INTO game_films (game_id, format, source, steps, head, detail)
             VALUES ($1, $2, $3, $4, $5, $6)",
            game.uuid(),
            signed(FILM_FORMAT),
            key(film.source),
            signed(film.steps),
            head,
            film.detail,
        )
        .execute(&mut *tx)
        .await?;
        sqlx::query!(
            "INSERT INTO game_film_pages (game_id, viewer, page, steps)
             SELECT $1, p.viewer, p.page, p.steps
             FROM unnest($2::int4[], $3::int4[], $4::bytea[]) AS p(viewer, page, steps)",
            game.uuid(),
            &viewers[..],
            &numbers[..],
            &packed[..],
        )
        .execute(&mut *tx)
        .await?;
        list(&mut tx, &[game.uuid()]).await?;
        Ok(tx.commit().await?)
    }

    /// Lists the moments of some of the films whose moments are not listed yet; answers of how many.
    pub(crate) async fn list_moments(&self) -> Result<usize, RecordError> {
        let mut tx = mtg_db::begin(&self.pool).await?;
        let games = sqlx::query_scalar!(
            "SELECT game_id FROM game_films WHERE NOT listed ORDER BY game_id LIMIT 50 FOR UPDATE",
        )
        .fetch_all(&mut *tx)
        .await?;
        if !games.is_empty() {
            list(&mut tx, &games).await?;
        }
        tx.commit().await?;
        Ok(games.len())
    }

    /// Keeps an emoji somebody showed the table of `game`.
    pub(crate) async fn react(&self, game: GameId, shown: &Shown) -> Result<(), RecordError> {
        let by = serde_json::to_value(&shown.by)
            .map_err(|error| RecordError::Encode(error.to_string()))?;
        sqlx::query!(
            "INSERT INTO game_reactions (game_id, events, emoji, said_by, about) VALUES ($1, $2, $3, $4, $5)",
            game.uuid(),
            signed(shown.events),
            shown.emoji,
            by,
            shown.about.and_then(|object| i64::try_from(object.0).ok()),
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// What people showed the table of `game`, in order.
    pub(crate) async fn reactions(&self, game: GameId) -> Result<Vec<Shown>, RecordError> {
        let rows = sqlx::query!(
            "SELECT events, emoji, said_by, about FROM game_reactions WHERE game_id = $1 ORDER BY place",
            game.uuid(),
        )
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter()
            .map(|row| {
                Ok(Shown {
                    events: usize::try_from(row.events).unwrap_or(0),
                    emoji: row.emoji,
                    by: serde_json::from_value(row.said_by)
                        .map_err(|error| RecordError::Corrupt(error.to_string()))?,
                    about: row
                        .about
                        .and_then(|object| object.try_into().ok())
                        .map(ObjectId),
                })
            })
            .collect()
    }

    /// The finished games no film was made of, newest first.
    pub(crate) async fn missing(&self) -> Result<Vec<GameId>, RecordError> {
        let ids = sqlx::query_scalar!(
            "SELECT g.id FROM games g
             WHERE g.status = 'finished'
               AND NOT EXISTS (SELECT 1 FROM game_films f WHERE f.game_id = g.id)
             ORDER BY COALESCE(g.finished_at, g.created_at) DESC, g.id",
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(ids.into_iter().map(GameId).collect())
    }
}
