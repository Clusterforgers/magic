//! Open seats: a visitor claims one and is given its token, a player gives one back, the host
//! removes a player, changes who may find the game or closes it. All of it only while the game is
//! in its lobby.
//!
//! A seat is claimed in three steps: the row in the database (which decides between racing
//! claims), the actor (which names the seat in the lobby and tells the table) and the registry's
//! own slot. Giving a seat back runs the actor first, because a lobby with an open seat cannot
//! start, so once the actor has emptied the seat nothing can begin the game under the change. A
//! game's changes run one at a time (`Entry::turn`), whichever of these or `bind_seat` makes them.

use std::sync::Arc;

use mtg_core::house::{HouseRuleError, HouseRules};
use mtg_core::ids::PlayerId;
use mtg_core::teams::Teams;
use mtg_protocol::SeatDeck;
use thiserror::Error;

use super::{Entry, Registry, Removal, SeatSlot};
use crate::api::MAX_NAME_CHARS;
use crate::game_id::GameId;
use crate::handle::{DeckRefusal, GameHandle, TeamsRefusal};
use crate::recipe::FormatKind;
use crate::records::{Claimed, GameRecords, RecordError, SeatState, Visibility};
use crate::seat_deck::ChosenDeck;
use crate::secret::{RandomError, SeatToken};
use crate::user_id::UserId;

/// The seat of whoever creates a game, who hosts it. A game played on from a replay is hosted from the seat its player
/// had there ([`Registry::host_of`]).
pub const HOST: PlayerId = PlayerId(0);

/// Who asks for a seat and what they want to be called there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeatClaim {
    /// The name the table sees, 1 to [`MAX_NAME_CHARS`] characters once trimmed. The caller has
    /// checked it for control characters, as for the names of a new game.
    pub name: String,
    /// The signed-in visitor's account, if any: the seat is bound to it, and an account holds one
    /// seat per game.
    pub user: Option<UserId>,
}

/// How a visitor reached the game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entrance {
    /// By the game's id, from the game browser: only a public game lets anybody in this way.
    Listing,
    /// With the game's join code, which the caller has resolved with [`Registry::find_by_code`]:
    /// any game, public or not.
    Code,
}

/// A seat a visitor holds after a claim.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seated {
    /// The game.
    pub game: GameId,
    /// The seat.
    pub seat: PlayerId,
    /// The seat's token, shown here and never again. `None` when the account already held the
    /// seat and is told so: it opens the seat through its session, and no second token is made.
    pub token: Option<SeatToken>,
}

/// Why a seat could not be claimed.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ClaimError {
    /// No such game, or a game this entrance does not show: an invite game reached by its id.
    #[error("no such game")]
    NotFound,
    /// Every seat is held.
    #[error("every seat is taken")]
    Full,
    /// The game has begun.
    #[error("the game has started")]
    Started,
    /// The name is empty or longer than [`MAX_NAME_CHARS`] characters.
    #[error("the name must be 1 to {MAX_NAME_CHARS} characters")]
    BadName,
    /// The claim could not be saved.
    #[error(transparent)]
    Record(#[from] RecordError),
    /// The operating system could not supply random bytes for the token.
    #[error(transparent)]
    Random(#[from] RandomError),
}

/// Why a change to the table was refused.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum TableError {
    /// No such game.
    #[error("no such game")]
    NotFound,
    /// Only the seat's holder and the host may do this.
    #[error("not allowed")]
    NotAllowed,
    /// The seat is not one a join claimed: it is open, or its token was made with the game.
    #[error("the seat was not claimed by a join")]
    NotClaimed,
    /// The game has begun.
    #[error("the game has started")]
    Started,
    /// The seat pressed Ready; it takes that back before it changes its deck.
    #[error("the seat is ready")]
    Ready,
    /// Somebody sits there already.
    #[error("the seat is taken")]
    Taken,
    /// The change could not be saved.
    #[error(transparent)]
    Record(#[from] RecordError),
    /// The operating system could not supply random bytes for the seat's token.
    #[error(transparent)]
    Random(#[from] RandomError),
    /// The teams do not fit the table.
    #[error("house_rules.{0}")]
    Teams(HouseRuleError),
    /// A Delves fight plays the decks its run chose, a game played on from a replay the decks and teams it had.
    #[error("the decks and teams of this game are fixed")]
    Fixed,
}

/// What a change to one game's table works with, taken from its entry so no lock is held across
/// an await.
pub(super) struct Table {
    pub(super) handle: GameHandle,
    pub(super) turn: Arc<tokio::sync::Mutex<()>>,
    /// The format the game is played under, which judges the decks its seats choose.
    pub(super) format: FormatKind,
    /// What the creator set in place of the format's values, which the decks are judged under.
    pub(super) house_rules: HouseRules,
    /// The records to write to: present when the game is in the database.
    pub(super) records: Option<GameRecords>,
    /// The seat of the host.
    pub(super) host: PlayerId,
    /// Whether the game goes on from a replay, so its decks and teams are those of the old game.
    pub(super) played_on: bool,
}

impl Registry {
    /// A visitor takes the first open seat of a game in its lobby, under `claim.name`, and is
    /// given its token; the table is told. A signed-in visitor who already holds a seat of the
    /// game gets that seat back, without a token.
    ///
    /// `Listing` finds public games only; for any other game it answers [`ClaimError::NotFound`],
    /// as for a game that does not exist. A started game answers [`ClaimError::Started`] to
    /// everybody but an account that holds a seat, a full lobby [`ClaimError::Full`].
    pub async fn claim(
        &self,
        game: GameId,
        entrance: Entrance,
        claim: SeatClaim,
    ) -> Result<Seated, ClaimError> {
        self.claim_with(game, entrance, claim, None).await
    }

    /// Like [`Registry::claim`], with the visitor bringing `deck`: the seat plays it instead of the
    /// deck the game was made with. A signed-in visitor who already holds a seat of the game is
    /// handed it back as it is, the deck included.
    pub async fn claim_with(
        &self,
        game: GameId,
        entrance: Entrance,
        claim: SeatClaim,
        deck: Option<ChosenDeck>,
    ) -> Result<Seated, ClaimError> {
        let name = claim.name.trim().to_owned();
        if name.is_empty() || name.chars().count() > MAX_NAME_CHARS {
            return Err(ClaimError::BadName);
        }
        let table = self
            .table(game, |entry| {
                entrance == Entrance::Code || entry.visibility == Visibility::Public
            })
            .ok_or(ClaimError::NotFound)?;
        let _turn = table.turn.lock().await;
        let status = table.handle.status().await;
        let started = status.map_err(|_| ClaimError::NotFound)?.started;
        // The table's rules only warn: the seat is told how many it breaks.
        let deck = deck
            .filter(|_| !table.played_on)
            .map(|deck| deck.for_table(table.format, &table.house_rules).0);

        let seat = {
            let games = self.games();
            let entry = games.get(&game).ok_or(ClaimError::NotFound)?;
            let own = claim
                .user
                .and_then(|user| entry.seats.iter().position(|slot| slot.user == Some(user)));
            if let Some(own) = own {
                return Ok(Seated {
                    game,
                    seat: PlayerId::from_index(own),
                    token: None,
                });
            }
            if started {
                return Err(ClaimError::Started);
            }
            let open = |seat: &usize| entry.seats[*seat].state == SeatState::Open;
            // Who sat at the table a game is played on from gets the seat it had there.
            let sat =
                |seat: &usize| claim.user.is_some() && entry.sat.get(*seat) == Some(&claim.user);
            let mut seats = 0..entry.seats.len();
            let open = seats
                .clone()
                .find(|seat| open(seat) && sat(seat))
                .or_else(|| seats.find(open));
            PlayerId::from_index(open.ok_or(ClaimError::Full)?)
        };
        let token = SeatToken::generate()?;
        let digest = token.digest();

        if let Some(records) = &table.records {
            match records
                .claim_seat(game, seat, &name, digest.as_bytes(), claim.user)
                .await?
            {
                Claimed::Done => {}
                Claimed::NotOpen => return Err(ClaimError::Full),
                Claimed::Holds(own) => {
                    return Ok(Seated {
                        game,
                        seat: PlayerId::from_index(own),
                        token: None,
                    });
                }
            }
        }
        let refusal = match table.handle.occupy_with(seat, name.clone(), deck).await {
            Ok(true) => None,
            Ok(false) => Some(ClaimError::Started),
            Err(_) => Some(ClaimError::NotFound),
        };
        if let Some(refusal) = refusal {
            self.undo_claim(&table, game, seat).await;
            return Err(refusal);
        }
        {
            let mut games = self.games();
            let slot = games
                .get_mut(&game)
                .and_then(|entry| entry.seats.get_mut(seat.index()))
                .ok_or(ClaimError::NotFound)?;
            *slot = SeatSlot {
                state: SeatState::Claimed,
                name,
                digest: Some(digest),
                user: claim.user,
            };
        }
        if let Some(user) = claim.user {
            self.sits_down(game, seat, user).await;
        }
        tracing::info!(%game, seat = seat.get(), bound = claim.user.is_some(), "seat claimed");
        Ok(Seated {
            game,
            seat,
            token: Some(token),
        })
    }

    /// Opens a claimed seat again before the game starts: its token stops working, its connection
    /// closes, its `Ready` and account are gone and the table is told. `by` is the seat that asks
    /// (the caller has authenticated it): a player may give up their own seat, and the host
    /// may remove anybody. Only seats a join claimed can be given back.
    pub async fn release(
        &self,
        game: GameId,
        seat: PlayerId,
        by: PlayerId,
    ) -> Result<(), TableError> {
        let table = self.table(game, |_| true).ok_or(TableError::NotFound)?;
        if by != seat && by != table.host {
            return Err(TableError::NotAllowed);
        }
        let _turn = table.turn.lock().await;
        let name = {
            let games = self.games();
            let entry = games.get(&game).ok_or(TableError::NotFound)?;
            match entry.seats.get(seat.index()) {
                Some(slot) if slot.state == SeatState::Claimed => slot.name.clone(),
                Some(_) => return Err(TableError::NotClaimed),
                None => return Err(TableError::NotFound),
            }
        };
        match table.handle.vacate(seat).await {
            Ok(true) => {}
            Ok(false) => return Err(TableError::Started),
            Err(_) => return Err(TableError::NotFound),
        }
        if let Some(records) = &table.records {
            let freed = records.release_seat(game, seat).await;
            if !matches!(freed, Ok(true)) {
                // The record still shows the seat claimed, so the table goes back to match it.
                let _ = table.handle.occupy(seat, name).await;
                return Err(freed
                    .err()
                    .map_or(TableError::NotClaimed, TableError::Record));
            }
        }
        if let Some(slot) = self
            .games()
            .get_mut(&game)
            .and_then(|entry| entry.seats.get_mut(seat.index()))
        {
            *slot = SeatSlot::open();
        }
        self.bot_gone(game, seat);
        tracing::info!(%game, seat = seat.get(), by = by.get(), "seat released");
        Ok(())
    }

    /// Sets the deck `seat` plays while the game is in its lobby, and tells the table. Only the
    /// seat's own holder may (`by`, whom the caller has authenticated, must be `seat`). A seat that
    /// pressed Ready answers [`TableError::Ready`] and keeps its deck; once the game runs the answer
    /// is [`TableError::Started`]. The actor decides, so a deck and a `Ready` of one seat have one
    /// winner. Returns what the table now knows of the deck.
    pub async fn choose_deck(
        &self,
        game: GameId,
        seat: PlayerId,
        by: PlayerId,
        deck: ChosenDeck,
    ) -> Result<SeatDeck, TableError> {
        let table = self.table(game, |_| true).ok_or(TableError::NotFound)?;
        if by != seat {
            return Err(TableError::NotAllowed);
        }
        if table.played_on || self.delve_of(game).is_some() {
            return Err(TableError::Fixed);
        }
        let (deck, _) = deck.for_table(table.format, &table.house_rules);
        match table.handle.choose_deck(seat, deck).await {
            Ok(Ok(note)) => Ok(note),
            Ok(Err(DeckRefusal::Started)) => Err(TableError::Started),
            Ok(Err(DeckRefusal::Ready)) => Err(TableError::Ready),
            Ok(Err(DeckRefusal::Gone)) | Err(_) => Err(TableError::NotFound),
        }
    }

    /// Lists the game, or hides it again, before it starts. Only the host (as `by`) may.
    pub async fn set_visibility(
        &self,
        game: GameId,
        by: PlayerId,
        visibility: Visibility,
    ) -> Result<(), TableError> {
        let table = self.table(game, |_| true).ok_or(TableError::NotFound)?;
        if by != table.host {
            return Err(TableError::NotAllowed);
        }
        let _turn = table.turn.lock().await;
        let status = table.handle.status().await;
        if status.map_err(|_| TableError::NotFound)?.started {
            return Err(TableError::Started);
        }
        if let Some(records) = &table.records
            && !records.set_visibility(game, visibility).await?
        {
            return Err(TableError::NotFound);
        }
        match self.games().get_mut(&game) {
            Some(entry) => entry.visibility = visibility,
            None => return Err(TableError::NotFound),
        }
        Ok(())
    }

    /// Sets the teams before the game starts; every seat takes Ready back. Only the host (as `by`) may.
    pub async fn set_teams(
        &self,
        game: GameId,
        by: PlayerId,
        teams: Option<Teams>,
    ) -> Result<(), TableError> {
        let table = self.table(game, |_| true).ok_or(TableError::NotFound)?;
        if by != table.host {
            return Err(TableError::NotAllowed);
        }
        let _turn = table.turn.lock().await;
        self.install_teams(&table, game, teams).await
    }

    /// Puts `seat` on `team` before the game starts, every other seat staying where it is, and answers the teams now in
    /// force. The host moves any seat and a player their own; a table without teams has none to choose.
    pub async fn set_seat_team(
        &self,
        game: GameId,
        by: PlayerId,
        seat: PlayerId,
        team: u32,
    ) -> Result<Teams, TableError> {
        let table = self.table(game, |_| true).ok_or(TableError::NotFound)?;
        if by != table.host && by != seat {
            return Err(TableError::NotAllowed);
        }
        let _turn = table.turn.lock().await;
        let current = self
            .games()
            .get(&game)
            .map(|entry| entry.house_rules.teams.clone())
            .ok_or(TableError::NotFound)?;
        let mut teams = current.ok_or(TableError::NotAllowed)?;
        let place = teams
            .seats
            .get_mut(seat.index())
            .ok_or(TableError::NotFound)?;
        *place = team;
        self.install_teams(&table, game, Some(teams.clone()))
            .await?;
        Ok(teams)
    }

    async fn install_teams(
        &self,
        table: &Table,
        game: GameId,
        teams: Option<Teams>,
    ) -> Result<(), TableError> {
        if table.played_on {
            return Err(TableError::Fixed);
        }
        match table.handle.set_teams(teams.clone()).await {
            Ok(Ok(())) => {}
            Ok(Err(TeamsRefusal::Started)) => return Err(TableError::Started),
            Ok(Err(TeamsRefusal::Invalid(error))) => return Err(TableError::Teams(error)),
            Err(_) => return Err(TableError::NotFound),
        }
        // The lobby already plays with them: a failed write is logged and only a restart before the start loses them.
        if let Some(records) = &table.records
            && let Err(error) = records.set_lobby_teams(game, teams.as_ref()).await
        {
            tracing::warn!(%error, %game, "could not store a lobby's teams");
        }
        match self.games().get_mut(&game) {
            Some(entry) => entry.house_rules.teams = teams,
            None => return Err(TableError::NotFound),
        }
        Ok(())
    }

    /// Closes a game that is still in its lobby, for good. It leaves the registry, so its listing,
    /// links and code reach nothing at once; its record is marked `expired`; every socket of the
    /// game is closed with 4002. Only the host (as `by`) may, and once the game runs the
    /// answer is [`TableError::Started`].
    ///
    /// The actor decides whether the game began: from its answer on no `Ready` starts it. The
    /// record is written next, and a write that fails takes the answer back, so the lobby goes on
    /// as it was.
    pub async fn close(&self, game: GameId, by: PlayerId) -> Result<(), TableError> {
        let table = self.table(game, |_| true).ok_or(TableError::NotFound)?;
        if by != table.host {
            return Err(TableError::NotAllowed);
        }
        let _turn = table.turn.lock().await;
        // A close that held the turn before this one, or the janitor, may have taken the game.
        if !self.games().contains_key(&game) {
            return Err(TableError::NotFound);
        }
        match table.handle.close_lobby().await {
            Ok(true) => {}
            Ok(false) => return Err(TableError::Started),
            Err(_) => return Err(TableError::NotFound),
        }
        if let Some(records) = &table.records
            && let Err(error) = records.mark_expired(game).await
        {
            // The record still shows the lobby, so the lobby goes on.
            let _ = table.handle.reopen_lobby().await;
            return Err(TableError::Record(error));
        }
        let entry = self.games().remove(&game).ok_or(TableError::NotFound)?;
        // Said before the entry is dropped, which is what closes the sockets.
        entry.alive.send_replace(Removal::ClosedByHost);
        tracing::info!(%game, "lobby closed by the host");
        Ok(())
    }

    /// The parts of a game's entry a change to its table needs, if the game is alive and `shown`
    /// accepts it.
    pub(super) fn table(&self, game: GameId, shown: impl Fn(&Entry) -> bool) -> Option<Table> {
        let games = self.games();
        let entry = games.get(&game).filter(|entry| shown(entry))?;
        let records = self.shared.records.clone().filter(|_| entry.recorded);
        Some(Table {
            handle: entry.handle.clone(),
            turn: Arc::clone(&entry.turn),
            format: entry.format,
            house_rules: entry.house_rules.clone(),
            records,
            host: entry.host(),
            played_on: entry.origin.is_some(),
        })
    }

    /// Gives a seat back in the database after the actor refused it; the claim failed either way.
    pub(super) async fn undo_claim(&self, table: &Table, game: GameId, seat: PlayerId) {
        if let Some(records) = &table.records
            && let Err(error) = records.release_seat(game, seat).await
        {
            tracing::warn!(%game, seat = seat.get(), %error, "could not take back a claim");
        }
    }
}
