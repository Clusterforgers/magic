//! Play on from a replay (`docs/replays.md`, Play on): from a step of a finished game its player opens a game of its own
//! that begins there, against bots or with friends. The position comes from the old game's log, as far as today's code
//! plays that log the way its film shows it.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use mtg_campaign::FightPlan;
use mtg_core::halt::{self, Halt};
use mtg_core::ids::PlayerId;
use mtg_engine::{Event, GameSetup, deal_on};
use mtg_protocol::film;
use mtg_stats::{Agreement, Filmed, agree};
use serde_json::Value;
use thiserror::Error;
use tokio::sync::OnceCell;

use super::again::Carried;
use super::resume::decode;
use super::{CreateError, GameOptions, Registry, SeatSlot, Seating};
use crate::api::MAX_NAME_CHARS;
use crate::bots::{BotLevel, BotSeat};
use crate::cards::off_runtime;
use crate::films::{FilmPages, unpack};
use crate::game_id::GameId;
use crate::recipe::{Catalog, GameRecipe};
use crate::records::{GameRecord, Origin, RecordError, RecordStatus, SeatState, Visibility};
use crate::replay::PAGE_STEPS;
use crate::seat_deck::SeatDecks;
use crate::secret::{SeatToken, random_seed};
use crate::user_id::UserId;

/// How long the check of one game may take; what was compared until then counts.
const LIMIT: Duration = Duration::from_mins(5);
/// Checks kept in memory; past it all are dropped and done again as they are asked for.
const MAX_KEPT: usize = 500;
/// What the name of a bot in a person's place ends in.
const AS_BOT: &str = " (bot)";

const OTHER_RULES: &str = "The rules have changed since this game was played, so it can no longer be played on from here.";
const OTHER_CARDS: &str =
    "Some cards of this game have changed since it was played, so it can no longer be played on.";
const YOU_WERE_OUT: &str = "You were out of the game here. Go back to an earlier step to play on.";
const IT_WAS_OVER: &str = "The game is over here. Go back to an earlier step to play on.";

/// What a seat of a replay is in a game played on from it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayOnSeat {
    /// The seat.
    pub seat: PlayerId,
    /// Its name in the old game.
    pub name: String,
    /// Whether a bot has to play it: one did, or it is the boss of a Delves fight.
    pub bot: bool,
    /// The first step after which it is out of the game.
    pub until: u32,
}

/// From where a replay can be played on, for one of its players.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayOnOffer {
    /// The seat the player had and keeps.
    pub seat: PlayerId,
    /// The game can be played on from every step before this one.
    pub until: u32,
    /// Why not from this one on, in a sentence for the player.
    pub why: String,
    /// The level the bots had, else the usual one.
    pub level: BotLevel,
    /// Every seat, in seat order.
    pub seats: Vec<PlayOnSeat>,
}

/// What a player asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayOn {
    /// The step it goes on after.
    pub step: u32,
    /// The seats kept open for friends; bots play every other one.
    pub friends: Vec<PlayerId>,
    /// How well the bots play.
    pub level: BotLevel,
}

/// Why a replay is not played on.
#[derive(Debug, Error)]
pub enum PlayOnError {
    /// No finished recorded game of that id, or the asker held no seat in it.
    #[error("no such game")]
    NotFound,
    /// Not from this step, with the sentence for the player.
    #[error("{0}")]
    NotHere(String),
    /// A friend was asked for a seat no friend can take.
    #[error("that seat cannot be kept for a friend")]
    NoFriendSeat,
    /// The game could not be made.
    #[error(transparent)]
    Create(#[from] CreateError),
    /// The old game could not be read.
    #[error("the game could not be read: {0}")]
    Unavailable(String),
}

impl From<RecordError> for PlayOnError {
    fn from(error: RecordError) -> PlayOnError {
        PlayOnError::Unavailable(error.to_string())
    }
}

/// What a new game goes on from.
pub(super) struct Opening {
    pub(super) origin: Origin,
    /// The account that sat at each seat.
    pub(super) sat: Vec<Option<UserId>>,
    /// The old log up to the step, and the libraries shuffled anew.
    pub(super) events: Arc<Vec<Event>>,
}

/// How far today's code plays each finished game asked about as its film shows it.
#[derive(Debug, Default)]
pub(super) struct Checks {
    done: Mutex<HashMap<GameId, Arc<OnceCell<Arc<Checked>>>>>,
}

/// The outcome of one check.
#[derive(Debug)]
struct Checked {
    agreement: Agreement,
    /// Why the steps past the agreement are not to be had.
    why: &'static str,
}

impl Checks {
    fn of(&self, game: GameId) -> Arc<OnceCell<Arc<Checked>>> {
        // A map of finished cells is sound whatever thread panicked with it.
        let mut done = self.done.lock().unwrap_or_else(PoisonError::into_inner);
        if done.len() >= MAX_KEPT && !done.contains_key(&game) {
            done.clear();
        }
        Arc::clone(done.entry(game).or_default())
    }
}

/// The stored pages of a film, brought to today's format as they are asked for.
struct Stored(FilmPages);

impl Filmed for Stored {
    fn page(&mut self, viewer: usize, page: usize) -> Option<Vec<Value>> {
        let packed = self.0.pages.get(&(viewer, page))?;
        let json = film::page_of_today(self.0.format, unpack(packed).ok()?).ok()?;
        serde_json::from_str(&json).ok()
    }
}

/// The steps of a count as the wire has them.
fn number(count: usize) -> u32 {
    u32::try_from(count).unwrap_or(u32::MAX)
}

/// The seat bots have to play: theirs, and the boss's.
fn bots_of(recipe: &GameRecipe) -> Vec<BotSeat> {
    let mut bots = recipe.bots.clone();
    if let Some(boss) = recipe.campaign.as_ref().map(FightPlan::boss_seat)
        && !bots.iter().any(|bot| bot.seat == boss)
    {
        bots.push(BotSeat {
            seat: boss,
            level: BotLevel::default(),
        });
    }
    bots
}

/// The bots of the game `asked` for: every seat but the asker's and the friends', at the level chosen; the boss keeps its.
fn bots_beside(
    recipe: &GameRecipe,
    offer: &PlayOnOffer,
    seat: PlayerId,
    asked: &PlayOn,
) -> Vec<BotSeat> {
    let before = bots_of(recipe);
    let boss = recipe.campaign.as_ref().map(FightPlan::boss_seat);
    offer
        .seats
        .iter()
        .map(|other| other.seat)
        .filter(|other| *other != seat && !asked.friends.contains(other))
        .map(|other| BotSeat {
            seat: other,
            level: before
                .iter()
                .find(|bot| bot.seat == other && boss == Some(other))
                .map_or(asked.level, |bot| bot.level),
        })
        .collect()
}

/// The seats of the new game: `asker` in the seat it held, an open one for each of `friends`, bots in the others.
fn seats_beside(
    record: &GameRecord,
    offer: &PlayOnOffer,
    (asker, user): (PlayerId, UserId),
    friends: &[PlayerId],
) -> Result<Vec<SeatSlot>, CreateError> {
    let mut seats = Vec::with_capacity(record.seats.len());
    for (index, slot) in record.seats.iter().enumerate() {
        let at = PlayerId::from_index(index);
        if at != asker && friends.contains(&at) {
            seats.push(SeatSlot::open());
            continue;
        }
        let was_bot = offer.seats.get(index).is_some_and(|seat| seat.bot);
        // A taken seat has a token; nobody is told this one, and the old game's opens nothing here.
        let token = SeatToken::generate()?;
        seats.push(SeatSlot {
            state: SeatState::Issued,
            name: if at == asker || was_bot {
                slot.name.clone()
            } else {
                as_bot(&slot.name)
            },
            digest: Some(token.digest()),
            user: (at == asker).then_some(user),
        });
    }
    Ok(seats)
}

/// The name of the bot that plays for `name`.
fn as_bot(name: &str) -> String {
    let kept: String = name
        .chars()
        .take(MAX_NAME_CHARS - AS_BOT.chars().count())
        .collect();
    format!("{}{AS_BOT}", kept.trim_end())
}

impl Registry {
    /// From where the player `user` may play the finished `game` on. The first question about a game plays its log again
    /// beside the film, on a thread of its own; the answer is kept.
    pub async fn play_on_offer(
        &self,
        game: GameId,
        user: UserId,
    ) -> Result<PlayOnOffer, PlayOnError> {
        let record = self.ended_game(game).await?;
        let seat = held_by(&record, user)?;
        let recipe =
            decode(&record).map_err(|error| PlayOnError::Unavailable(error.detail.clone()))?;
        let checked = self.checked(game, &record, &recipe).await?;
        Ok(offer(&record, &recipe, seat, &checked))
    }

    /// Opens the game `asked` for: a lobby that begins once its people are there, at once when bots play every other seat.
    /// Answers its id and the asker's seat, which its account opens.
    pub async fn play_on(
        &self,
        game: GameId,
        user: UserId,
        asked: &PlayOn,
    ) -> Result<(GameId, PlayerId), PlayOnError> {
        let record = self.ended_game(game).await?;
        let seat = held_by(&record, user)?;
        let recipe =
            decode(&record).map_err(|error| PlayOnError::Unavailable(error.detail.clone()))?;
        let checked = self.checked(game, &record, &recipe).await?;
        let offer = offer(&record, &recipe, seat, &checked);
        if asked.step >= offer.until {
            return Err(PlayOnError::NotHere(offer.why));
        }
        let free = |friend: &PlayerId| {
            *friend != seat
                && offer
                    .seats
                    .get(friend.index())
                    .is_some_and(|seat| !seat.bot && asked.step < seat.until)
        };
        if !asked.friends.iter().all(free) {
            return Err(PlayOnError::NoFriendSeat);
        }
        let at = usize::try_from(asked.step).unwrap_or(usize::MAX);
        let (Some(events), Some(turn)) = (
            checked.agreement.ends.get(at).copied(),
            checked.agreement.turns.get(at).copied(),
        ) else {
            return Err(PlayOnError::NotHere(offer.why));
        };

        let players = bots_beside(&recipe, &offer, seat, asked);
        let mut recipe = recipe;
        recipe.seed = match self.shared.fixed_seed {
            Some(seed) => seed,
            None => random_seed().map_err(CreateError::from)?,
        };
        recipe.bots.clone_from(&players);
        if let Some(plan) = &mut recipe.campaign {
            plan.run = None;
        }
        let (recipe, catalog) = self.with_cards_of_today(recipe).await?;
        let setup = recipe.build_with(&catalog).map_err(CreateError::from)?;
        let decks = SeatDecks::of_recipe(&recipe, &catalog, &setup.conjurable)
            .map_err(CreateError::from)?
            .played();
        let origin = Origin {
            game,
            step: asked.step,
            turn,
            events: number(events),
            host: seat,
        };
        let events = self.opening(&origin, &setup).await?;
        let seats = seats_beside(&record, &offer, (seat, user), &asked.friends)?;
        let seating = Seating {
            names: Vec::new(),
            host: None,
            carried: Some(Carried {
                seats,
                follows: Vec::new(),
            }),
            opening: Some(Opening {
                origin,
                sat: record.seats.iter().map(|slot| slot.user).collect(),
                events: Arc::new(events),
            }),
        };
        let options = GameOptions {
            visibility: Visibility::Invite,
            house_rules: recipe.house_rules.clone(),
            format: recipe.format,
            bots: players.clone(),
            ..GameOptions::default()
        };
        let seed = recipe.seed;
        // Boxed: a setup and a recipe side by side make a large future.
        let admitted = self.admit(setup, seating, Some(recipe), options, Some(decks));
        let (created, handle) = Box::pin(admitted).await?;
        for (index, _) in record
            .seats
            .iter()
            .enumerate()
            .filter(|(_, slot)| slot.hides_hand)
        {
            // A game that is gone already has no hand to hide.
            let _ = handle.start_hidden(PlayerId::from_index(index), true).await;
        }
        self.spawn_bots(created.id, &handle, &players, seed);
        tracing::info!(game = %created.id, from = %game, step = asked.step, "a replay is played on");
        Ok((created.id, seat))
    }

    /// The record of `game` once it is over.
    async fn ended_game(&self, game: GameId) -> Result<GameRecord, PlayOnError> {
        let records = self.shared.records.as_ref().ok_or(PlayOnError::NotFound)?;
        records
            .get(game)
            .await?
            .filter(|record| record.status == RecordStatus::Finished)
            .ok_or(PlayOnError::NotFound)
    }

    /// `recipe` with its cards as they are today, whose fingerprints it takes.
    async fn with_cards_of_today(
        &self,
        recipe: GameRecipe,
    ) -> Result<(GameRecipe, Catalog), CreateError> {
        let ids = recipe.oracle_ids();
        let (catalog, reads) = match &self.shared.cards {
            Some(cards) if !ids.is_empty() => {
                let (catalog, reads) = cards.catalog_pinned(&ids).await?;
                let manual = cards.by_hand(&recipe.by_hand_ids()).await?;
                (catalog.with_by_hand(manual), reads)
            }
            _ => Default::default(),
        };
        let mut recipe = recipe.unchecked().with_fingerprints_from(&catalog)?;
        recipe.reads = reads;
        Ok((recipe, catalog))
    }

    /// How far today's code plays `game` as its film shows it.
    async fn checked(
        &self,
        game: GameId,
        record: &GameRecord,
        recipe: &GameRecipe,
    ) -> Result<Arc<Checked>, PlayOnError> {
        let cell = self.shared.checks.of(game);
        cell.get_or_try_init(|| async {
            let checked = self.check(game, recipe).await?;
            tracing::info!(
                %game,
                seats = record.seats.len(),
                agreed = checked.agreement.ends.len(),
                steps = checked.agreement.steps,
                detail = checked.agreement.detail.as_deref(),
                "a finished game was played again beside its film"
            );
            Ok(Arc::new(checked))
        })
        .await
        .map(Arc::clone)
    }

    async fn check(&self, game: GameId, recipe: &GameRecipe) -> Result<Checked, PlayOnError> {
        let none = |why| Checked {
            agreement: Agreement::default(),
            why,
        };
        let (Some(records), Some(films)) = (&self.shared.records, &self.shared.films) else {
            return Err(PlayOnError::NotFound);
        };
        // The replay page has the film made; one that is still under way is waited for.
        self.replay_head(game, None)
            .await
            .map_err(|_| PlayOnError::Unavailable("its film could not be read".to_owned()))?;
        let film = loop {
            if let Some(making) = films.making(game) {
                making.finished().await;
            }
            match films.store().pages(game).await? {
                Some(film) => break film,
                None if films.making(game).is_some() => {}
                None => {
                    return Err(PlayOnError::Unavailable(
                        "its film is not stored".to_owned(),
                    ));
                }
            }
        };
        let (recipe, catalog) = match self.with_cards_of_today(recipe.clone()).await {
            Ok(cards) => cards,
            Err(CreateError::Cards(crate::cards::CatalogError::Database(detail))) => {
                return Err(PlayOnError::Unavailable(detail));
            }
            Err(error) => {
                tracing::info!(%game, %error, "the cards of a finished game are not to be had");
                return Ok(none(OTHER_CARDS));
            }
        };
        let setup = match recipe.build_with(&catalog) {
            Ok(setup) => setup,
            Err(error) => {
                tracing::info!(%game, %error, "the table of a finished game cannot be laid out");
                return Ok(none(OTHER_CARDS));
            }
        };
        let log = records
            .store()
            .read_raw(game)
            .await
            .map_err(|error| PlayOnError::Unavailable(error.to_string()))?;
        // One at a time, and never on the threads the games compute on.
        let _lane = films.lane().await;
        let (send, done) = tokio::sync::oneshot::channel();
        let checking = std::thread::Builder::new()
            .name("play-on".to_owned())
            .spawn(move || {
                let events: Vec<Event> = log
                    .into_iter()
                    .map_while(|event| serde_json::from_value(event).ok())
                    .collect();
                let mut film = Stored(film);
                let agreement = halt::until(Halt::at(Instant::now() + LIMIT), || {
                    agree(&setup, &events, &mut film, PAGE_STEPS, &|| {})
                });
                // Nobody waits for it once the server stops.
                let _ = send.send(agreement);
            });
        checking.map_err(|error| PlayOnError::Unavailable(error.to_string()))?;
        // A thread that panicked in the rules has shown that they no longer play this log.
        let agreement = done.await.unwrap_or_default();
        Ok(Checked {
            agreement,
            why: OTHER_RULES,
        })
    }

    /// The log a game of `origin` begins with, dealt anew under the seed of its `setup`.
    async fn opening(&self, origin: &Origin, setup: &GameSetup) -> Result<Vec<Event>, PlayOnError> {
        let records = self.shared.records.as_ref().ok_or(PlayOnError::NotFound)?;
        let log = records
            .store()
            .read_raw(origin.game)
            .await
            .map_err(|error| PlayOnError::Unavailable(error.to_string()))?;
        let (setup, count) = (
            setup.clone(),
            usize::try_from(origin.events).unwrap_or(usize::MAX),
        );
        off_runtime(move || {
            let mut events: Vec<Event> = log
                .into_iter()
                .take(count)
                .map(serde_json::from_value)
                .collect::<Result<_, _>>()
                .map_err(|error| error.to_string())?;
            if events.len() < count {
                return Err("the old log is shorter than it was".to_owned());
            }
            let dealt = deal_on(&setup, &events).map_err(|error| error.to_string())?;
            events.extend(dealt);
            Ok(events)
        })
        .await
        .map_err(|error| PlayOnError::Unavailable(error.to_string()))?
        .map_err(PlayOnError::Unavailable)
    }

    /// What the lobby of `record` goes on from, made again after a restart, and who sat where in the old game; nothing for
    /// a game that began or that no replay led to.
    pub(super) async fn opening_again(
        &self,
        record: &GameRecord,
        setup: &GameSetup,
    ) -> Result<(Option<Arc<Vec<Event>>>, Vec<Option<UserId>>), String> {
        let Some(origin) = record
            .origin
            .filter(|_| record.status == RecordStatus::Lobby)
        else {
            return Ok((None, Vec::new()));
        };
        let old = self
            .ended_game(origin.game)
            .await
            .map_err(|error| error.to_string())?;
        let events = self
            .opening(&origin, setup)
            .await
            .map_err(|error| error.to_string())?;
        let sat = old.seats.iter().map(|slot| slot.user).collect();
        Ok((Some(Arc::new(events)), sat))
    }
}

/// The seat `user` held in the game of `record`.
fn held_by(record: &GameRecord, user: UserId) -> Result<PlayerId, PlayOnError> {
    record
        .seats
        .iter()
        .find(|slot| slot.user == Some(user))
        .map(|slot| PlayerId::from_index(slot.seat))
        .ok_or(PlayOnError::NotFound)
}

/// What the player at `seat` may do with a game that was `checked`.
fn offer(
    record: &GameRecord,
    recipe: &GameRecipe,
    seat: PlayerId,
    checked: &Checked,
) -> PlayOnOffer {
    let agreement = &checked.agreement;
    let agreed = agreement.ends.len();
    let bots = bots_of(recipe);
    let out = |seat: PlayerId| agreement.out.get(seat.index()).copied().flatten();
    // Once a seat goes out because the game ends, they all do.
    let over = agreement
        .out
        .iter()
        .copied()
        .collect::<Option<Vec<usize>>>()
        .and_then(|steps| steps.into_iter().max());
    let (until, why) = match out(seat) {
        Some(step) if Some(step) == over => (step, IT_WAS_OVER),
        Some(step) => (step, YOU_WERE_OUT),
        None if agreed >= agreement.steps && agreed > 0 => (agreed - 1, IT_WAS_OVER),
        None => (agreed, checked.why),
    };
    let level = bots
        .iter()
        .find(|bot| recipe.campaign.as_ref().map(FightPlan::boss_seat) != Some(bot.seat))
        .map_or_else(BotLevel::default, |bot| bot.level);
    PlayOnOffer {
        seat,
        until: number(until),
        why: why.to_owned(),
        level,
        seats: record
            .seats
            .iter()
            .enumerate()
            .map(|(index, slot)| {
                let at = PlayerId::from_index(index);
                PlayOnSeat {
                    seat: at,
                    name: slot.name.clone(),
                    bot: bots.iter().any(|bot| bot.seat == at),
                    until: number(out(at).unwrap_or(agreed)),
                }
            })
            .collect(),
    }
}
