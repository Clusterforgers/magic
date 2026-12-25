//! What watching a game asks the records: whose hand spectators see, and which accounts held a seat of the game.

use std::collections::BTreeSet;

use mtg_core::ids::PlayerId;

use super::{GameRecords, RecordError};
use crate::game_id::GameId;
use crate::user_id::UserId;

impl GameRecords {
    /// Whether spectators see the hand of `user` in a new game; an unknown account hides it.
    pub(crate) async fn shows_hand(&self, user: UserId) -> Result<bool, RecordError> {
        let show = sqlx::query_scalar!("SELECT show_hand FROM users WHERE id = $1", user.uuid())
            .fetch_optional(&self.pool)
            .await?;
        Ok(show.unwrap_or(false))
    }

    /// Sets whether spectators see the hand of `user` in a new game.
    pub(crate) async fn set_shows_hand(&self, user: UserId, show: bool) -> Result<(), RecordError> {
        sqlx::query!(
            "UPDATE users SET show_hand = $2 WHERE id = $1",
            user.uuid(),
            show,
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Notes that `user` took `seat` and answers whether the seat hides its hand: as it was set at the table, else as the
    /// account has it.
    pub(crate) async fn sits_down(
        &self,
        game: GameId,
        seat: PlayerId,
        user: UserId,
    ) -> Result<bool, RecordError> {
        self.held(game, user).await?;
        let number = i32::try_from(seat.index()).unwrap_or(i32::MAX);
        let hides = sqlx::query_scalar!(
            r#"UPDATE seats s SET hides_hand = COALESCE(s.hides_hand, NOT u.show_hand)
               FROM users u
               WHERE s.game_id = $1 AND s.seat = $2 AND u.id = $3
               RETURNING s.hides_hand AS "hides!""#,
            game.uuid(),
            number,
            user.uuid(),
        )
        .fetch_optional(&self.pool)
        .await?;
        Ok(hides.unwrap_or(true))
    }

    /// Notes that `user` took a seat of `game` or opened the link of one.
    pub(crate) async fn held(&self, game: GameId, user: UserId) -> Result<(), RecordError> {
        sqlx::query!(
            "INSERT INTO game_holders (game_id, user_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
            game.uuid(),
            user.uuid(),
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// The accounts that ever took a seat of `game` or opened the link of one.
    pub(crate) async fn holders(&self, game: GameId) -> Result<BTreeSet<UserId>, RecordError> {
        let users = sqlx::query_scalar!(
            "SELECT user_id FROM game_holders WHERE game_id = $1",
            game.uuid(),
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(users.into_iter().map(UserId).collect())
    }

    /// Stores whether `seat` keeps its hand from spectators in `game`.
    pub(crate) async fn set_hides_hand(
        &self,
        game: GameId,
        seat: PlayerId,
        on: bool,
    ) -> Result<(), RecordError> {
        let number = i32::try_from(seat.index()).unwrap_or(i32::MAX);
        sqlx::query!(
            "UPDATE seats SET hides_hand = $3 WHERE game_id = $1 AND seat = $2",
            game.uuid(),
            number,
            on,
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }
}
