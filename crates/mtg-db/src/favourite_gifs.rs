//! Favourite GIFs: the GIFs an account keeps for the chat, one row per account and name at the service. A row says
//! where a picture lies and never holds it. Every query names the account, so nobody reads another's favourites.

use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use crate::error::DbError;

/// The most GIFs one account keeps.
pub const MAX_FAVOURITE_GIFS: u32 = 200;

/// First half of the advisory-lock key that counts and adds the GIFs of one account in one go ("GIFS").
const ACCOUNT_LOCK_CLASS: i32 = 0x4749_4653;

/// A favourite as stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredGif {
    /// The name at the service.
    pub id: String,
    /// What it shows, in words; may be empty.
    pub title: String,
    /// The address of the picture.
    pub url: String,
    /// The address of the small picture, when one is known.
    pub small: Option<String>,
    /// The width of the picture, in pixels.
    pub width: i32,
    /// The height of the picture, in pixels.
    pub height: i32,
}

/// Reads and writes favourite GIFs.
#[derive(Debug, Clone)]
pub struct FavouriteGifRepo {
    pool: PgPool,
}

impl FavouriteGifRepo {
    pub(crate) fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    /// Keeps `gif` for `user`; keeping it again changes nothing. False when `user` holds `max` others already.
    pub async fn add(&self, user: Uuid, gif: &StoredGif, max: u32) -> Result<bool, DbError> {
        let mut tx = crate::begin(&self.pool).await?;
        sqlx::query!(
            "SELECT pg_advisory_xact_lock($1, hashtext($2::text))",
            ACCOUNT_LOCK_CLASS,
            user.to_string()
        )
        .execute(&mut *tx)
        .await?;
        let others = sqlx::query_scalar!(
            r#"SELECT count(*) AS "others!" FROM favourite_gifs WHERE user_id = $1 AND gif_id <> $2"#,
            user,
            gif.id
        )
        .fetch_one(&mut *tx)
        .await?;
        if others >= i64::from(max) {
            return Ok(false);
        }
        sqlx::query!(
            "INSERT INTO favourite_gifs (user_id, gif_id, title, url, small_url, width, height)
             VALUES ($1, $2, $3, $4, $5, $6, $7) ON CONFLICT (user_id, gif_id) DO NOTHING",
            user,
            gif.id,
            gif.title,
            gif.url,
            gif.small,
            gif.width,
            gif.height
        )
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(true)
    }

    /// Takes the GIF named `id` away; false if `user` did not keep it.
    pub async fn remove(&self, user: Uuid, id: &str) -> Result<bool, DbError> {
        let removed = sqlx::query!(
            "DELETE FROM favourite_gifs WHERE user_id = $1 AND gif_id = $2",
            user,
            id
        )
        .execute(&self.pool)
        .await?;
        Ok(removed.rows_affected() > 0)
    }

    /// What `user` keeps, the newest first.
    pub async fn list(&self, user: Uuid) -> Result<Vec<StoredGif>, DbError> {
        let gifs = sqlx::query_as!(
            StoredGif,
            "SELECT gif_id AS id, title, url, small_url AS small, width, height FROM favourite_gifs
             WHERE user_id = $1 ORDER BY created_at DESC, gif_id",
            user
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(gifs)
    }

    /// Deletes every favourite of `user` inside the caller's transaction `tx` and returns how many went; 0 in a
    /// database whose table is not migrated (the server's accounts can run without card data).
    pub async fn delete_all_of(tx: &mut PgConnection, user: Uuid) -> Result<u64, DbError> {
        let migrated = sqlx::query_scalar!(
            r#"SELECT to_regclass('favourite_gifs') IS NOT NULL AS "migrated!""#
        )
        .fetch_one(&mut *tx)
        .await?;
        if !migrated {
            return Ok(0);
        }
        let deleted = sqlx::query!("DELETE FROM favourite_gifs WHERE user_id = $1", user)
            .execute(&mut *tx)
            .await?;
        Ok(deleted.rows_affected())
    }
}
