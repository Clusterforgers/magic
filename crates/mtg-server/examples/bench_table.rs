//! The game server with tables made to order, for the interface benchmark (`docs/ui-measure.md`): the in-memory
//! server on `MTG_BIND` and, on `BENCH_BIND`, `POST /table`, which starts a game from the cards the body names and
//! answers with its seats' tokens. A seat with a `bot` level is played by the server at its live pace. An example, so
//! no release build holds it.

use std::collections::BTreeMap;
use std::error::Error;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::post;
use axum::{Json, Router};
use mtg_cards::support::Support;
use mtg_cards::value::CounterKind;
use mtg_cards::{CardDefinition, CardIdentity, builtin};
use mtg_core::house::HouseRules;
use mtg_core::ids::PlayerId;
use mtg_engine::boss_sheet::{BossSheet, SheetCard};
use mtg_engine::phases::{BossPhase, PhaseStart};
use mtg_engine::setup::{GameSetup, PlayerSetup, PresetPermanent, Start};
use mtg_engine::turn::Step;
use mtg_import::scryfall::cards;
use mtg_server::bots::{BotLevel, BotPace, BotSeat, Thinkers, spawn_bot_seat};
use mtg_server::registry::Removal;
use mtg_server::{FormatKind, Registry, Server, ServerConfig};
use mtg_testkit::corpus::printed_card;
use serde::{Deserialize, Serialize};
use tokio::net::TcpListener;

type Failure = Box<dyn Error + Send + Sync>;

/// A permanent in play from the start.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Permanent {
    card: String,
    #[serde(default)]
    tapped: bool,
    #[serde(default)]
    sick: bool,
    #[serde(default)]
    counters: Vec<(CounterKind, u32)>,
    /// The permanent it is attached to, as (seat, place in that seat's list).
    attached: Option<(usize, usize)>,
}

/// One seat.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Seat {
    name: String,
    life: Option<i32>,
    #[serde(default)]
    hand: Vec<String>,
    #[serde(default)]
    battlefield: Vec<Permanent>,
    #[serde(default)]
    graveyard: Vec<String>,
    #[serde(default)]
    library: Vec<String>,
    #[serde(default)]
    commanders: Vec<String>,
    /// The seat is the boss of a Delves fight.
    boss: Option<Boss>,
    /// The seat is played by a bot of this level.
    bot: Option<BotLevel>,
}

/// What a boss brings to its fight, by id in the campaign's content.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Boss {
    innate: Option<String>,
    modifier: Option<String>,
    #[serde(default)]
    relics: Vec<String>,
    /// Its phases with the round each begins at.
    #[serde(default)]
    phases: Vec<(String, u32)>,
}

impl Boss {
    /// The seat `player` with these cards as emblems and on its public sheet, as a fight sets it up.
    fn seated(&self, mut player: PlayerSetup) -> Result<PlayerSetup, Failure> {
        let content = mtg_campaign::content()?;
        let line = |id: &String| -> Result<SheetCard, Failure> {
            let card = content.card(id)?;
            Ok(SheetCard {
                name: card.name.clone(),
                text: card.text.clone(),
            })
        };
        let level = |id: &String| content.card(id).map(|card| card.level);
        let brought = self.innate.iter().chain(&self.modifier).chain(&self.relics);
        for id in brought {
            player.emblems.push(content.card(id)?.definition());
        }
        for (id, round) in &self.phases {
            player.phases.push(BossPhase {
                begins: PhaseStart::AtRound(*round),
                emblem: content.card(id)?.definition(),
            });
        }
        let phases = self.phases.iter().map(|(id, _)| line(id));
        player.boss_sheet = Some(Arc::new(BossSheet {
            innate: self.innate.as_ref().map(line).transpose()?,
            level: self.innate.as_ref().map(level).transpose()?.unwrap_or(0),
            modifier: self.modifier.as_ref().map(line).transpose()?,
            relics: self.relics.iter().map(line).collect::<Result<_, _>>()?,
            phases: phases.collect::<Result<_, _>>()?,
        }));
        Ok(player)
    }
}

/// The table asked for. Without `at` it starts at the opening hands, dealt from the libraries in order.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Table {
    seed: u64,
    format: FormatKind,
    #[serde(default)]
    house_rules: HouseRules,
    /// Turn, active seat and step.
    at: Option<(u32, u64, Step)>,
    /// The libraries are shuffled by the seed, as in a real game.
    #[serde(default)]
    shuffled: bool,
    seats: Vec<Seat>,
    /// The Scryfall record of every card the seats name.
    cards: Vec<serde_json::Value>,
}

/// The game that started.
#[derive(Debug, Serialize)]
struct Started {
    game: String,
    tokens: Vec<String>,
}

/// The cards of a table by name.
struct Pile(BTreeMap<String, Arc<CardDefinition>>);

impl Pile {
    fn read(records: &[serde_json::Value]) -> Result<Pile, Failure> {
        let (rules, caps) = (builtin::library()?, mtg_engine::caps());
        let text = serde_json::to_vec(records)?;
        let mut pile = BTreeMap::new();
        for record in cards(text.as_slice()) {
            let record = record?;
            let built = rules.assemble(&printed_card(&record), &caps);
            // A card the engine does not play in full would make a table that lies about what it shows.
            if matches!(built.support.support, Support::Manual | Support::Partial) {
                return Err(format!("the engine does not play {:?} in full", record.name).into());
            }
            let mut card = built.definition;
            let identity = Some(CardIdentity {
                oracle_id: record.oracle_id.to_string(),
                printing_id: Some(record.printing_id.to_string()),
            });
            for face in &mut card.faces {
                face.identity.clone_from(&identity);
            }
            card.identity = identity;
            pile.insert(record.name, Arc::new(card));
        }
        Ok(Pile(pile))
    }

    fn one(&self, name: &str) -> Result<Arc<CardDefinition>, Failure> {
        let found = self.0.get(name).cloned();
        found.ok_or_else(|| format!("no record of {name:?}").into())
    }

    fn all(&self, names: &[String]) -> Result<Vec<Arc<CardDefinition>>, Failure> {
        names.iter().map(|name| self.one(name)).collect()
    }

    fn permanent(&self, from: &Permanent) -> Result<PresetPermanent, Failure> {
        Ok(PresetPermanent {
            tapped: from.tapped,
            summoning_sick: from.sick,
            counters: from.counters.clone(),
            attached_to: from.attached,
            ..PresetPermanent::new(self.one(&from.card)?)
        })
    }

    fn player(&self, seat: &Seat) -> Result<PlayerSetup, Failure> {
        let battlefield = seat.battlefield.iter().map(|one| self.permanent(one));
        let player = PlayerSetup {
            library: self.all(&seat.library)?,
            hand: self.all(&seat.hand)?,
            battlefield: battlefield.collect::<Result<_, _>>()?,
            graveyard: self.all(&seat.graveyard)?,
            commanders: self.all(&seat.commanders)?,
            life: seat.life,
            ..PlayerSetup::default()
        };
        seat.boss
            .as_ref()
            .map_or(Ok(player.clone()), |boss| boss.seated(player))
    }
}

/// The registry the tables start in and how their bots answer.
#[derive(Clone)]
struct House {
    registry: Registry,
    delay: Duration,
    thinkers: Thinkers,
}

impl House {
    /// Seats the bots of a game that has started.
    fn seat(&self, id: mtg_server::GameId, seed: u64, bots: Vec<BotSeat>) -> Result<(), Failure> {
        let handle = self.registry.handle(id).ok_or("the game ended at once")?;
        let thinkers = self.thinkers.for_game();
        for bot in bots {
            let pace = BotPace {
                delay: self.delay,
                thinkers: thinkers.clone(),
            };
            // The game outlives the request: its closed handle ends the bot, never this channel.
            let (kept, removed) = tokio::sync::watch::channel(Removal::Dropped);
            let seat = spawn_bot_seat(handle.clone(), bot, seed, pace, removed);
            tokio::spawn(async move {
                let _ = seat.await;
                drop(kept);
            });
        }
        Ok(())
    }
}

/// Starts the game `table` describes.
async fn start(house: &House, table: Table) -> Result<Started, Failure> {
    let pile = Pile::read(&table.cards)?;
    let mut setup = GameSetup::new(table.format.rules(), table.seed, Vec::new());
    setup.house_rules = table.house_rules;
    setup.players = (table.seats.iter().map(|seat| pile.player(seat))).collect::<Result<_, _>>()?;
    setup.validate_decks = false;
    match table.at {
        Some((turn, active, step)) => {
            let active = PlayerId(active);
            setup.start = Start::At { turn, active, step };
        }
        None => setup.stacked = !table.shuffled,
    }
    let bots = table.seats.iter().enumerate().filter_map(|(at, seat)| {
        let seat_id = PlayerId::from_index(at);
        seat.bot.map(|level| BotSeat {
            seat: seat_id,
            level,
        })
    });
    let bots: Vec<BotSeat> = bots.collect();
    let names = table.seats.into_iter().map(|seat| seat.name).collect();
    let created = house.registry.register(setup, names).await?;
    house.seat(created.id, table.seed, bots)?;
    let tokens = created.seats.iter();
    Ok(Started {
        game: created.id.to_string(),
        tokens: (tokens.map(|(_, token)| token.expose().to_owned())).collect(),
    })
}

#[tokio::main]
async fn main() -> Result<(), Failure> {
    let config = ServerConfig::from_env()?;
    let games = TcpListener::bind(config.bind).await?;
    let orders = TcpListener::bind(std::env::var("BENCH_BIND")?).await?;
    let delay = config.bot_delay;
    let server = Server::new(config);
    let house = House {
        registry: server.registry(),
        delay,
        thinkers: Thinkers::new(Thinkers::for_machine()),
    };
    let app = Router::new()
        .route(
            "/table",
            post(
                |State(house): State<House>, Json(table): Json<Table>| async move {
                    let started = start(&house, table).await;
                    started
                        .map(Json)
                        .map_err(|error| (StatusCode::BAD_REQUEST, error.to_string()))
                },
            ),
        )
        .with_state(house);
    // The library is read once, before the first table is asked for.
    builtin::library()?;
    tokio::spawn(async move { axum::serve(orders, app).await });
    server.serve(games, std::future::pending()).await?;
    Ok(())
}
