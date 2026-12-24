//! A table described in a few lines of JSON, and the game dealt from it.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use mtg_cards::card::Card;
use mtg_cards::definition::CardIdentity;
use mtg_cards::draft::{DraftRules, ReadState};
use mtg_cards::load::slug;
use mtg_cards::support::read_hash;
use mtg_cards::value::CounterKind;
use mtg_cards::{CardDefinition, builtin};
use mtg_core::house::HouseRules;
use mtg_core::ids::PlayerId;
use mtg_engine::setup::{GameSetup, PresetPermanent};
use mtg_engine::turn::Step;
use mtg_protocol::{ClientMessage, ServerMessage};
use mtg_server::bots::{BotLevel, BotPace, BotSeat, Thinkers, safe_answer, spawn_bot_seat};
use mtg_server::{FormatKind, GameHandle, Registry};
use mtg_testkit::Scenario;
use mtg_testkit::corpus::{self, printed_card};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// A table to deal: only `seats` is needed.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Deal {
    /// The seats, the first one the player's.
    pub seats: Vec<Seat>,
    /// The turn number.
    #[serde(default = "first_turn")]
    pub turn: u32,
    /// The seat whose turn it is.
    #[serde(default)]
    pub active: usize,
    /// The step the game starts in.
    #[serde(default = "main_phase")]
    pub step: Step,
    /// The game's seed.
    #[serde(default)]
    pub seed: u64,
    /// Whether the game is Commander; a normal game when left out.
    #[serde(default)]
    pub commander: bool,
    /// House rules, teams among them.
    #[serde(default)]
    pub house_rules: HouseRules,
    /// Scryfall records of cards the corpus lacks: each is played with the draft of its name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub records: Vec<Value>,
}

fn first_turn() -> u32 {
    5
}

fn main_phase() -> Step {
    Step::Main1
}

/// What one seat starts with. A card is its name, "Forest*4" for four of them.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Seat {
    /// The seat's name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Who plays it.
    pub by: Plays,
    /// The hand.
    pub hand: Vec<String>,
    /// The library, top card first; Forests when empty.
    pub library: Vec<String>,
    /// The graveyard.
    pub graveyard: Vec<String>,
    /// The battlefield.
    pub battlefield: Vec<Permanent>,
    /// The commanders.
    pub commanders: Vec<String>,
    /// The life total; the format's when left out.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub life: Option<i32>,
}

/// Who answers for a seat.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Plays {
    /// A person, through the seat's link.
    #[default]
    Person,
    /// Nobody: every question gets the answer that decides least, and priority is passed.
    Passes,
    /// A bot of the Normal level.
    Bot,
}

/// A permanent: its card's name, or the name with its state.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Permanent {
    /// Untapped and ready.
    Ready(String),
    /// With a state.
    With {
        /// The card's name.
        card: String,
        /// Starts tapped.
        #[serde(default)]
        tapped: bool,
        /// Entered this turn.
        #[serde(default)]
        sick: bool,
        /// Its counters.
        #[serde(default)]
        counters: Vec<(CounterKind, u32)>,
        /// The permanent it is attached to, as seat and place in that seat's battlefield.
        #[serde(default)]
        on: Option<(usize, usize)>,
    },
}

/// `text` split into a card's name and how many of it: "Forest*4" is four Forests.
fn counted(text: &str) -> (&str, usize) {
    text.rsplit_once('*')
        .and_then(|(name, count)| Some((name.trim(), count.trim().parse().ok()?)))
        .unwrap_or((text.trim(), 1))
}

/// `card` named as the stored card `oracle_id`, so the client can say which card it is.
fn identified(card: &CardDefinition, oracle_id: &str) -> Arc<CardDefinition> {
    let identity = CardIdentity {
        oracle_id: oracle_id.to_owned(),
        printing_id: None,
    };
    let mut card = card.clone();
    for face in &mut card.faces {
        face.identity = Some(identity.clone());
    }
    card.identity = Some(identity);
    Arc::new(card)
}

/// The draft of the card `record` describes, as the engine plays it once a player approved it.
fn draft(record: &Value) -> Result<(String, Arc<CardDefinition>), String> {
    let text = Value::Array(vec![record.clone()]).to_string();
    let record = mtg_import::scryfall::cards(text.as_bytes())
        .next()
        .ok_or("an empty record")?
        .map_err(|error| error.to_string())?;
    let printed = printed_card(&record);
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../mtg-cli/drafts")
        .join(format!("{}.json", slug(&record.name)));
    let rules = std::fs::read_to_string(&path)
        .map_err(|error| format!("no draft of {}: {error}", record.name))?;
    let card: Card = serde_json::from_str(&rules).map_err(|error| error.to_string())?;
    let row = DraftRules {
        oracle_id: printed.oracle_id.clone(),
        read_hash: read_hash(&printed, &card),
        rules: serde_json::to_value(&card).map_err(|error| error.to_string())?,
        read: ReadState::Approved,
        forge: false,
        proof: None,
        differs: false,
    };
    let library = builtin::library().map_err(ToString::to_string)?;
    let (library, left_out) = library.with_drafts(&[row]);
    if let Some(problem) = left_out.first() {
        return Err(format!("{}: {}", record.name, problem.message));
    }
    let played = library.assemble(&printed, &mtg_engine::caps()).definition;
    Ok((record.name, identified(&played, &printed.oracle_id)))
}

/// The cards a table can name: its own drafts, then the corpus.
struct Cards {
    drafts: Vec<(String, Arc<CardDefinition>)>,
}

impl Cards {
    fn find(&self, name: &str) -> Result<Arc<CardDefinition>, String> {
        if let Some((_, card)) = self.drafts.iter().find(|(known, _)| known == name) {
            return Ok(Arc::clone(card));
        }
        let card = corpus::card(name).map_err(|error| error.to_string())?;
        let library = builtin::library().map_err(ToString::to_string)?;
        Ok(match library.card_by_name(&card.name) {
            Some(known) => identified(&card, &known.oracle_id),
            None => card,
        })
    }

    fn list(&self, names: &[String]) -> Result<Vec<Arc<CardDefinition>>, String> {
        let mut found = Vec::new();
        for text in names {
            let (name, count) = counted(text);
            found.extend(std::iter::repeat_n(self.find(name)?, count));
        }
        Ok(found)
    }

    fn permanents(&self, asked: &[Permanent]) -> Result<Vec<PresetPermanent>, String> {
        let mut found = Vec::new();
        for permanent in asked {
            match permanent {
                Permanent::Ready(text) => {
                    let (name, count) = counted(text);
                    let card = self.find(name)?;
                    found.extend(std::iter::repeat_n(PresetPermanent::new(card), count));
                }
                Permanent::With {
                    card,
                    tapped,
                    sick,
                    counters,
                    on,
                } => {
                    let (name, count) = counted(card);
                    let preset = PresetPermanent {
                        tapped: *tapped,
                        summoning_sick: *sick,
                        counters: counters.clone(),
                        attached_to: *on,
                        ..PresetPermanent::new(self.find(name)?)
                    };
                    found.extend(std::iter::repeat_n(preset, count));
                }
            }
        }
        Ok(found)
    }
}

impl Deal {
    /// The engine's setup of the table.
    pub fn setup(&self) -> Result<GameSetup, String> {
        let cards = Cards {
            drafts: self.records.iter().map(draft).collect::<Result<_, _>>()?,
        };
        let format = if self.commander {
            FormatKind::Commander
        } else {
            FormatKind::Normal
        };
        let mut scenario = Scenario::new(self.seats.len())
            .format(format.rules())
            .house_rules(self.house_rules.clone())
            .seed(self.seed)
            .at(self.turn, self.active, self.step);
        for (at, seat) in self.seats.iter().enumerate() {
            scenario = scenario
                .hand(at, cards.list(&seat.hand)?)
                .graveyard(at, cards.list(&seat.graveyard)?)
                .battlefield(at, cards.permanents(&seat.battlefield)?)
                .commanders(at, cards.list(&seat.commanders)?);
            if !seat.library.is_empty() {
                scenario = scenario.library(at, cards.list(&seat.library)?);
            }
            if let Some(life) = seat.life {
                scenario = scenario.life(at, life);
            }
        }
        scenario.setup().map_err(|error| error.to_string())
    }
}

/// Deals tables into the server's registry.
#[derive(Clone)]
pub struct Dealer {
    registry: Registry,
    thinkers: Thinkers,
}

impl Dealer {
    /// A dealer of `registry`'s games.
    pub fn new(registry: Registry) -> Dealer {
        Dealer {
            registry,
            thinkers: Thinkers::new(Thinkers::for_machine()),
        }
    }

    /// Starts the game `table` describes and answers its id and each seat's token.
    pub async fn deal(&self, table: Deal) -> Result<Value, String> {
        let described = table.clone();
        let setup = tokio::task::spawn_blocking(move || described.setup())
            .await
            .map_err(|error| error.to_string())??;
        let names = table
            .seats
            .iter()
            .enumerate()
            .map(|(at, seat)| seat.name.clone().unwrap_or_else(|| name_of(at)))
            .collect();
        let created = self
            .registry
            .register(setup, names)
            .await
            .map_err(|error| error.to_string())?;
        let handle = self
            .registry
            .handle(created.id)
            .ok_or("the game ended at once")?;
        for (at, seat) in table.seats.iter().enumerate() {
            let id = PlayerId::from_index(at);
            match seat.by {
                Plays::Person => {
                    let _ = handle.send(id, ClientMessage::Ready).await;
                }
                Plays::Passes => {
                    tokio::spawn(pass_along(handle.clone(), id));
                }
                Plays::Bot => {
                    let level = BotLevel::Normal;
                    let pace = BotPace {
                        delay: Duration::from_millis(200),
                        thinkers: self.thinkers.for_game(),
                    };
                    // The game outlives the request, so nothing tells this bot of its removal but the closed handle.
                    let (kept, removed) = removal();
                    let bot = spawn_bot_seat(
                        handle.clone(),
                        BotSeat { seat: id, level },
                        table.seed,
                        pace,
                        removed,
                    );
                    tokio::spawn(async move {
                        let _ = bot.await;
                        drop(kept);
                    });
                }
            }
        }
        let tokens: Vec<Value> = created
            .seats
            .iter()
            .map(|(seat, token)| json!({ "seat": seat, "token": token.expose() }))
            .collect();
        Ok(json!({ "game": created.id.to_string(), "seats": tokens }))
    }
}

/// A removal channel that stays quiet.
fn removal() -> (
    tokio::sync::watch::Sender<mtg_server::registry::Removal>,
    tokio::sync::watch::Receiver<mtg_server::registry::Removal>,
) {
    tokio::sync::watch::channel(mtg_server::registry::Removal::Dropped)
}

fn name_of(seat: usize) -> String {
    ["You", "Bo", "Cy", "Dee"]
        .get(seat)
        .map_or_else(|| format!("Seat {}", seat + 1), |name| (*name).to_owned())
}

/// Answers for a seat nobody plays until the game ends.
async fn pass_along(handle: GameHandle, seat: PlayerId) {
    let Ok(mut inbox) = handle.join(seat).await else {
        return;
    };
    if handle.send(seat, ClientMessage::Ready).await.is_err() {
        return;
    }
    while let Some(message) = inbox.recv().await {
        if let ServerMessage::Decision { id, decision, .. } = message {
            let answer = ClientMessage::Answer {
                decision: id,
                answer: safe_answer(&decision),
            };
            if handle.send(seat, answer).await.is_err() {
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    //! Goal: a description deals the cards it names into the zones it names, and a mistake in it is said, not dealt around.
    use mtg_engine::zones::Zone;
    use rstest::rstest;

    use super::*;

    fn table(text: Value) -> Result<GameSetup, String> {
        serde_json::from_value::<Deal>(text)
            .map_err(|error| error.to_string())?
            .setup()
    }

    #[rstest]
    #[case("Forest*4", ("Forest", 4))]
    #[case("Forest", ("Forest", 1))]
    #[case("Fire // Ice * 2", ("Fire // Ice", 2))]
    #[case("A*B", ("A*B", 1))]
    fn a_name_can_carry_a_count(#[case] text: &str, #[case] expected: (&str, usize)) {
        assert_eq!(counted(text), expected);
    }

    #[test]
    fn cards_go_where_they_are_named() {
        let setup = table(json!({
            "seats": [
                { "hand": ["Lightning Bolt*2"], "graveyard": ["Opt"], "battlefield": ["Forest*3"] },
                { "by": "passes", "life": 3,
                  "battlefield": [{ "card": "Grizzly Bears", "tapped": true, "counters": [["+1/+1", 2]] }] },
            ],
            "step": "Main2",
        }))
        .unwrap();
        let engine = mtg_engine::Engine::new(setup).unwrap();
        let state = engine.state();
        let you = PlayerId::from_index(0);
        assert_eq!(state.zone(Zone::Hand(you)).len(), 2);
        assert_eq!(state.zone(Zone::Graveyard(you)).len(), 1);
        assert_eq!(state.zone(Zone::Battlefield).len(), 4);
        assert_eq!(state.turn().step(), Step::Main2);
    }

    #[rstest]
    #[case::unknown_card(json!({ "seats": [{ "hand": ["No Such Card"] }, {}] }), "No Such Card")]
    #[case::unknown_field(json!({ "seats": [{ "hnad": [] }] }), "hnad")]
    #[case::unknown_step(json!({ "seats": [{}, {}], "step": "Lunch" }), "Lunch")]
    #[case::record_without_draft(json!({ "seats": [{}, {}], "records": [{}] }), "")]
    fn a_mistake_is_said(#[case] text: Value, #[case] says: &str) {
        let error = table(text).unwrap_err();
        assert!(error.contains(says), "{error}");
    }
}
