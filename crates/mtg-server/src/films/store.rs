//! The tables of the films: one row per finished game and one per page of each viewer.

use mtg_protocol::film::FILM_FORMAT;
use mtg_protocol::rest::ReplaySource;
use serde_json::Value;
use sqlx::PgPool;

use super::shoot::Film;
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
        Ok(tx.commit().await?)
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
