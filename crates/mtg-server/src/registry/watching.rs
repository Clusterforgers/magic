//! Spectators: any signed-in user may watch any running game, holding no seat; an account that holds or held a seat of it
//! sees the table's side only.

use mtg_core::ids::PlayerId;

use super::{Entry, Registry, SeatAccess};
use crate::game_id::GameId;
use crate::records::RecordError;
use crate::seats::Watcher;
use crate::user_id::UserId;

impl Entry {
    /// Whether `user` holds or held a seat of the game, or may have: while the records could not say who did, every
    /// account counts.
    fn was_held_by(&self, user: UserId) -> bool {
        self.holders
            .as_ref()
            .is_none_or(|holders| holders.contains(&user))
            || self.seats.iter().any(|slot| slot.user == Some(user))
    }
}

impl Registry {
    /// A spectator's access to `game` for the signed-in account `user`, called `name`; `None` for an unknown game.
    /// Whether the game runs is the actor's to say when the spectator joins.
    pub fn authenticate_spectator(
        &self,
        game: GameId,
        user: UserId,
        name: &str,
    ) -> Option<SeatAccess> {
        let mut games = self.games();
        let entry = games.get_mut(&game)?;
        entry.watched.insert(user);
        Some(SeatAccess {
            game,
            handle: entry.handle.clone(),
            seat: PlayerId::from_index(entry.seats.len()),
            removed: entry.alive.subscribe(),
            watcher: Some(Watcher {
                name: name.to_owned(),
                user: Some(user),
                table_only: entry.was_held_by(user),
            }),
        })
    }

    /// Notes that `user` has seen a seat of `game` from the inside, by its link: from now on it watches the game from the
    /// table's side only, also where it watches already.
    pub(crate) async fn note_holder(&self, game: GameId, user: UserId) {
        let handle = {
            let mut games = self.games();
            let Some(entry) = games.get_mut(&game) else {
                return;
            };
            if let Some(holders) = &mut entry.holders {
                holders.insert(user);
            }
            entry.handle.clone()
        };
        // A closed game has nobody to turn away.
        let _ = handle.table_only(user).await;
        if let Some(records) = &self.shared.records
            && let Err(error) = records.held(game, user).await
        {
            tracing::warn!(%game, %error, "could not record who saw a seat");
        }
    }

    /// Whether spectators see the hand of `user` in a new game; `None` on a server that keeps no accounts' settings.
    pub(crate) async fn shows_hand(&self, user: UserId) -> Option<Result<bool, RecordError>> {
        Some(self.shared.records.as_ref()?.shows_hand(user).await)
    }

    /// Sets whether spectators see the hand of `user` in a new game; the games it plays now stay as they are. `None` on a
    /// server that keeps no accounts' settings.
    pub(crate) async fn set_shows_hand(
        &self,
        user: UserId,
        show: bool,
    ) -> Option<Result<(), RecordError>> {
        Some(
            self.shared
                .records
                .as_ref()?
                .set_shows_hand(user, show)
                .await,
        )
    }

    /// Has `seat` start as the account `user`, which just took it, wants: its hand open to spectators or not, unless the
    /// table has said so already. A setting that cannot be read hides the hand.
    pub(super) async fn sits_down(&self, game: GameId, seat: PlayerId, user: UserId) {
        let Some(handle) = self.handle(game) else {
            return;
        };
        let hides = match &self.shared.records {
            Some(records) => records
                .sits_down(game, seat, user)
                .await
                .unwrap_or_else(|error| {
                    tracing::warn!(%game, %error, "could not read whether an account shows its hand");
                    true
                }),
            None => false,
        };
        if hides {
            // A closed game has no hand to hide.
            let _ = handle.start_hidden(seat, true).await;
        }
        self.note_holder(game, user).await;
    }
}
