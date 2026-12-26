//! Play again: the table of a finished game moves to a new lobby with the same players, decks, bots and rules.
//!
//! Everybody opens their new seat with the credential of the old one: the lobby keeps the digests and the accounts, so
//! no secret is handed out again. One table follows a game, whoever presses first ([`Registry::play_again`]); the others
//! hear of it through [`Registry::next_table`] and come in when they want to.

use std::net::IpAddr;
use std::time::Instant;

use mtg_core::house::HouseRules;
use mtg_core::ids::PlayerId;
use thiserror::Error;

use super::claims::HOST;
use super::resume::decode;
use super::{CreateError, GameOptions, Registry, SeatSlot, Seating};
use crate::bots::BotSeat;
use crate::game_id::GameId;
use crate::handle::GameHandle;
use crate::recipe::FormatKind;
use crate::records::{GameRecord, RecordError, RecordStatus, SeatState, Visibility};
use crate::seat_deck::{ChosenDeck, SeatDecks};
use crate::secret::TokenDigest;
use crate::throttle::Blocked;
use crate::user_id::UserId;

/// How somebody shows which seat of a table is theirs.
#[derive(Debug, Clone, Copy)]
pub enum Holder {
    /// By the seat's token.
    Token(TokenDigest),
    /// By a signed-in session.
    Account(UserId),
}

impl Holder {
    /// The seat of `seats` that is theirs; every seat is looked at, so the time taken does not say which one it is.
    fn seat_in(&self, seats: &[SeatSlot]) -> Option<PlayerId> {
        let mut found = None;
        for (seat, slot) in seats.iter().enumerate() {
            let theirs = match self {
                Holder::Token(token) => slot.digest.as_ref().is_some_and(|d| d.matches(token)),
                Holder::Account(user) => slot.user == Some(*user),
            };
            if theirs {
                found = Some(PlayerId::from_index(seat));
            }
        }
        found
    }
}

/// The table that follows a game, as one of its players sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NextTable {
    /// The game to open.
    pub game: GameId,
    /// The asker's seat there; the credential of the old seat opens it.
    pub seat: PlayerId,
    /// The names of the other people who are at the table now, in seat order.
    pub here: Vec<String>,
    /// Whether the game there has begun.
    pub started: bool,
}

/// Why a table does not play again.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum AgainError {
    /// No such game, or the asker holds no seat of it.
    #[error("no such game")]
    NotFound,
    /// The game is not over.
    #[error("the game is not over")]
    NotOver,
    /// A lesson, a Delves fight or a tournament match: another place says what follows it.
    #[error("the game is not one to play again")]
    NotAgain,
    /// The table that follows is there and the asker's seat of it was given up.
    #[error("the asker's seat at the next table was given up")]
    SeatGone,
    /// The new table could not be made.
    #[error(transparent)]
    Create(#[from] CreateError),
    /// The finished game could not be read.
    #[error(transparent)]
    Record(#[from] RecordError),
}

/// What the seats of a new lobby bring from the table it follows.
#[derive(Debug, Clone)]
pub(super) struct Carried {
    /// The seats with their names, credentials and accounts.
    pub(super) seats: Vec<SeatSlot>,
    /// The games the lobby follows.
    pub(super) follows: Vec<GameId>,
}

/// A table as its last game left it.
struct Table {
    format: FormatKind,
    house_rules: HouseRules,
    seats: Vec<SeatSlot>,
    bots: Vec<BotSeat>,
    /// The deck each seat played.
    decks: Vec<Option<ChosenDeck>>,
    /// The seats that kept their hand from spectators.
    hidden: Vec<bool>,
}

impl Table {
    /// Turns the table until `head` is seat 0: everybody keeps their neighbours and all that is theirs.
    fn turn_to(&mut self, head: usize) {
        let seats = self.seats.len();
        let turned = |seat: PlayerId| match seat.index() {
            at if at < seats => PlayerId::from_index((at + seats - head) % seats),
            _ => seat,
        };
        self.seats.rotate_left(head);
        self.decks.rotate_left(head);
        self.hidden.rotate_left(head);
        for bot in &mut self.bots {
            bot.seat = turned(bot.seat);
        }
        self.bots.sort_by_key(|bot| bot.seat);
        if let Some(teams) = &mut self.house_rules.teams
            && teams.seats.len() == seats
        {
            teams.seats.rotate_left(head);
        }
        for handicap in &mut self.house_rules.handicaps {
            handicap.seat = turned(handicap.seat);
        }
    }

    /// Seats `host` at the head of the table. The host and the bots are there from the start; everybody else holds a
    /// seat as after a join, which they may give up and the host may free.
    fn hosted_by(&mut self, host: PlayerId) {
        self.turn_to(host.index());
        for (seat, slot) in self.seats.iter_mut().enumerate() {
            let bot = self.bots.iter().any(|bot| bot.seat.index() == seat);
            slot.state = if bot || seat == HOST.index() {
                SeatState::Issued
            } else {
                SeatState::Claimed
            };
        }
    }
}

/// A game in memory that follows another.
struct Follower {
    game: GameId,
    handle: GameHandle,
    seats: Vec<SeatSlot>,
    bots: Vec<PlayerId>,
}

impl Registry {
    /// The table `holder` finds when the last game of theirs, `game`, is played again: the lobby or game that follows it,
    /// while they hold a seat there. `None` when nobody pressed Play again yet, and the same for a stranger and an
    /// unknown game.
    pub fn next_table(&self, game: GameId, holder: &Holder) -> Option<NextTable> {
        let next = self.latest(game)?;
        next_for(&next, holder)
    }

    /// The running game that follows `game`, for the account `user` that watched it; `None` for who did not, and until it
    /// runs: a lobby is its players' own.
    pub fn next_to_watch(&self, game: GameId, user: UserId) -> Option<GameId> {
        let next = self.latest(game)?;
        let status = next.handle.glance()?;
        let watched = self
            .games()
            .get(&next.game)
            .is_some_and(|entry| entry.watched.contains(&user));
        (watched && status.started && status.result.is_none()).then_some(next.game)
    }

    /// Counts a press of Play again from `address` (`AttemptLimits::again_per_ip`), or says to wait.
    pub fn admit_again(&self, address: IpAddr, now: Instant) -> Result<(), Blocked> {
        self.shared.throttle.begin_again(now, address)
    }

    /// Opens the table of the finished `game` again for `holder`, who becomes its host, or finds the one another player
    /// opened: the presses of a table are answered one at a time, so all of them lead to one lobby. The lobby is
    /// invite-only and has the seats, decks, bots, format, house rules and teams of the finished game. Nobody but the
    /// asker is moved, and nobody is ready.
    pub async fn play_again(&self, game: GameId, holder: &Holder) -> Result<NextTable, AgainError> {
        let _one = self.shared.again.lock().await;
        if let Some(next) = self.latest(game) {
            if let Some(table) = next_for(&next, holder) {
                if !is_over(&next.handle) {
                    return Ok(table);
                }
                return self.open_again(next.game, holder).await;
            }
            // Only somebody who sat at the table hears that there is a next one.
            self.seat_of(game, holder).await?;
            return Err(AgainError::SeatGone);
        }
        self.open_again(game, holder).await
    }

    async fn open_again(&self, game: GameId, holder: &Holder) -> Result<NextTable, AgainError> {
        let mut table = self.last_table(game, holder).await?;
        let seat = holder
            .seat_in(&table.seats)
            .filter(|seat| !table.bots.iter().any(|bot| bot.seat == *seat))
            .ok_or(AgainError::NotFound)?;
        table.hosted_by(seat);
        self.open(table, vec![game]).await
    }

    /// Makes the lobby of `table`, which follows `follows`, and answers it as its host sees it.
    async fn open(&self, table: Table, follows: Vec<GameId>) -> Result<NextTable, AgainError> {
        let Table {
            format,
            house_rules,
            seats,
            bots,
            decks,
            hidden,
        } = table;
        let options = GameOptions {
            visibility: Visibility::Invite,
            house_rules,
            format,
            bots,
            ..GameOptions::default()
        };
        let seating = Seating {
            names: Vec::new(),
            host: None,
            carried: Some(Carried { seats, follows }),
            opening: None,
        };
        let created = self.create_seated(seating, decks, options).await?;
        if let Some(handle) = self.handle(created.id) {
            for seat in (0..hidden.len()).filter(|seat| hidden[*seat]) {
                // A game that is gone already has no hand to hide.
                let _ = handle.start_hidden(PlayerId::from_index(seat), true).await;
            }
        }
        Ok(NextTable {
            game: created.id,
            seat: HOST,
            here: Vec::new(),
            started: false,
        })
    }

    /// The last game in memory that follows `game`, through every game played again since.
    fn latest(&self, game: GameId) -> Option<Follower> {
        let games = self.games();
        let mut last = None;
        let mut from = game;
        // A game follows only older ones, so the walk ends; the bound holds even if it did not.
        for _ in 0..games.len() {
            let Some((id, entry)) = games
                .iter()
                .find(|(_, entry)| entry.follows.contains(&from))
            else {
                break;
            };
            from = *id;
            last = Some(Follower {
                game: *id,
                handle: entry.handle.clone(),
                seats: entry.seats.clone(),
                bots: entry.bots.clone(),
            });
        }
        last
    }

    /// The seat `holder` has in `game`, live or stored.
    pub(crate) async fn seat_of(
        &self,
        game: GameId,
        holder: &Holder,
    ) -> Result<PlayerId, AgainError> {
        let live = self.games().get(&game).map(|entry| entry.seats.clone());
        let seats = match live {
            Some(seats) => seats,
            None => slots_of(&self.stored(game).await?),
        };
        holder.seat_in(&seats).ok_or(AgainError::NotFound)
    }

    async fn stored(&self, game: GameId) -> Result<GameRecord, AgainError> {
        match &self.shared.records {
            Some(records) => records.get(game).await?.ok_or(AgainError::NotFound),
            None => Err(AgainError::NotFound),
        }
    }

    /// The table of the finished `game`, from its actor while it lives and from its record afterwards.
    async fn last_table(&self, game: GameId, holder: &Holder) -> Result<Table, AgainError> {
        let live = {
            let games = self.games();
            games.get(&game).map(|entry| {
                (
                    entry.handle.clone(),
                    entry.seats.clone(),
                    entry.format,
                    entry.house_rules.clone(),
                    entry.practice.is_some(),
                )
            })
        };
        let Some((handle, seats, format, house_rules, practice)) = live else {
            return self.stored_table(game, holder).await;
        };
        holder.seat_in(&seats).ok_or(AgainError::NotFound)?;
        let status = handle.status().await.map_err(|_| AgainError::NotFound)?;
        if status.result.is_none() {
            return Err(AgainError::NotOver);
        }
        let decks = handle.decks().await.map_err(|_| AgainError::NotFound)?;
        // A game made without decks to choose has none to bring along.
        let decks = decks.filter(|decks| !practice && !decks.is_campaign());
        let decks = decks.ok_or(AgainError::NotAgain)?;
        Ok(Table {
            format,
            house_rules,
            hidden: (0..seats.len())
                .map(|seat| handle.hides_hand(PlayerId::from_index(seat)))
                .collect(),
            bots: decks.bots().to_vec(),
            decks: decks.played(),
            seats,
        })
    }

    async fn stored_table(&self, game: GameId, holder: &Holder) -> Result<Table, AgainError> {
        let record = self.stored(game).await?;
        let seats = slots_of(&record);
        holder.seat_in(&seats).ok_or(AgainError::NotFound)?;
        match record.status {
            RecordStatus::Finished => {}
            RecordStatus::Lobby | RecordStatus::Running => return Err(AgainError::NotOver),
            RecordStatus::Expired | RecordStatus::Failed | RecordStatus::Aborted => {
                return Err(AgainError::NotAgain);
            }
        }
        let recipe = decode(&record).map_err(|_| AgainError::NotAgain)?;
        if recipe.campaign.is_some() || recipe.decks.len() != seats.len() {
            return Err(AgainError::NotAgain);
        }
        let decks = match self.catalog_of(&recipe).await {
            Ok(catalog) => SeatDecks::of_recipe(&recipe, &catalog, catalog.conjured())
                .map_err(|error| error.to_string()),
            Err(unloadable) => Err(unloadable.detail),
        };
        // The table still meets when a deck cannot be had any more: its seats choose again.
        let decks = decks.map_or_else(
            |error| {
                tracing::warn!(%game, %error, "a table plays again without its decks");
                vec![None; seats.len()]
            },
            |decks| decks.played(),
        );
        Ok(Table {
            format: recipe.format,
            house_rules: recipe.house_rules,
            hidden: record.seats.iter().map(|seat| seat.hides_hand).collect(),
            bots: recipe.bots,
            decks,
            seats,
        })
    }
}

/// Whether the game has a result, as its actor last said.
fn is_over(handle: &GameHandle) -> bool {
    handle
        .glance()
        .is_some_and(|status| status.result.is_some())
}

/// `next` as `holder` sees it; none when no seat there is theirs.
fn next_for(next: &Follower, holder: &Holder) -> Option<NextTable> {
    let seat = holder.seat_in(&next.seats)?;
    let status = next.handle.glance()?;
    let here = status
        .connected
        .iter()
        .filter(|at| **at != seat && !next.bots.contains(at))
        .filter_map(|at| next.seats.get(at.index()))
        .map(|slot| slot.name.clone())
        .collect();
    Some(NextTable {
        game: next.game,
        seat,
        here,
        started: status.started,
    })
}

/// The seats of a stored game.
pub(super) fn slots_of(record: &GameRecord) -> Vec<SeatSlot> {
    record
        .seats
        .iter()
        .map(|seat| SeatSlot {
            state: seat.state,
            name: seat.name.clone(),
            digest: seat.token_digest.map(TokenDigest::from_bytes),
            user: seat.user,
        })
        .collect()
}
