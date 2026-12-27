//! Boards a bot's playout meets, for counting what the engine's answers cost on them: a big table of four, tokens with
//! counters, mana rocks and an early turn, and the moments that hold a table up: hundreds of tokens made at once, a raid of
//! tokens that enter attacking, a sweep of a hundred creatures, a hoard of Treasures (`docs/performance.md`, Playouts). The
//! example `board_cost` plays them out.

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::assemble::token_definition;
use mtg_cards::builtin;
use mtg_cards::value::CounterKind;
use mtg_core::card::Subtype;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::caps::caps;
use mtg_engine::combat::AttackTarget;
use mtg_engine::decision::{Answer, Decision, DecisionKind, PriorityAction};
use mtg_engine::format::Commander;
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_engine::{Engine, GameSetup, GameState, PresetPermanent};

use crate::cards::free_creature;
use crate::corpus::{CorpusError, card};
use crate::scenario::{Scenario, ScenarioError, ready, tapped, with_counters};

/// The turn of a board late in a game.
const TURN: u32 = 41;

/// Seats at every board.
pub const SEATS: usize = 4;

/// Gives the card of a name.
pub type Cards<'a> = &'a dyn Fn(&str) -> Result<Arc<CardDefinition>, ScenarioError>;

/// One board to play out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayoutBoard {
    /// Late in a game of four: 48 creatures of every kind, anthems, triggers, Equipment and lands.
    Big,
    /// Creature tokens with +1/+1 counters under effects that put more of them.
    Tokens,
    /// Mana rocks and creatures that make mana, with spells to pay for.
    Rocks,
    /// The third turn: a few lands and a creature a seat, a full hand.
    Early,
    /// Krenko makes three hundred Goblins at once under two doublers, an anthem and a trigger that looks at each.
    Swarm,
    /// Two hundred copies of the tokens of a turn enter attacking three seats and are sacrificed at its end.
    Raid,
    /// A hundred creatures die at once while two permanents watch each of them die.
    Sweep,
    /// Mana rocks beside a crowd of Treasures.
    Hoard,
}

impl PlayoutBoard {
    /// Every board.
    pub const ALL: [PlayoutBoard; 8] = [
        PlayoutBoard::Big,
        PlayoutBoard::Tokens,
        PlayoutBoard::Rocks,
        PlayoutBoard::Early,
        PlayoutBoard::Swarm,
        PlayoutBoard::Raid,
        PlayoutBoard::Sweep,
        PlayoutBoard::Hoard,
    ];

    /// The board's name on a command line.
    pub const fn name(self) -> &'static str {
        match self {
            PlayoutBoard::Big => "big",
            PlayoutBoard::Tokens => "tokens",
            PlayoutBoard::Rocks => "rocks",
            PlayoutBoard::Early => "early",
            PlayoutBoard::Swarm => "swarm",
            PlayoutBoard::Raid => "raid",
            PlayoutBoard::Sweep => "sweep",
            PlayoutBoard::Hoard => "hoard",
        }
    }

    /// The game with this board, in a main phase of the first seat.
    pub fn setup(self) -> Result<GameSetup, ScenarioError> {
        self.setup_with(&|name| Ok(card(name)?))
    }

    /// [`PlayoutBoard::setup`] with the cards `card` gives for their names.
    pub fn setup_with(self, card: Cards<'_>) -> Result<GameSetup, ScenarioError> {
        let turn = if self == PlayoutBoard::Early { 5 } else { TURN };
        let mut table = Scenario::new(SEATS)
            .format(Arc::new(Commander))
            .seed(11)
            .at(turn, 0, Step::Main1);
        for seat in 0..SEATS {
            table = table
                .life(seat, 40)
                .library(seat, library(card, seat)?)
                .hand(seat, self.hand(card, seat)?)
                .graveyard(seat, self.graveyard(card, seat)?)
                .battlefield(seat, self.permanents(card, seat)?);
        }
        table.setup()
    }

    /// The answer the board is there for, when this is the question for it: the move that makes the tokens, sends the raid
    /// or sweeps the table. The first seat makes it and nobody else plays before it.
    pub fn scripted(self, engine: &Engine, decision: &Decision) -> Option<Answer> {
        let state = engine.state();
        let first = decision.player == PlayerId::from_index(0);
        match &decision.kind {
            DecisionKind::Priority(options) if first => {
                let of = |id: ObjectId, name: &str| {
                    state
                        .object(id)
                        .is_some_and(|object| object.card().name == name)
                };
                let action = match self {
                    PlayoutBoard::Swarm | PlayoutBoard::Raid => options
                        .abilities
                        .iter()
                        .find(|ability| of(ability.object, "Krenko, Mob Boss"))
                        .map(|ability| PriorityAction::Activate(*ability)),
                    PlayoutBoard::Sweep => options
                        .castable
                        .iter()
                        .find(|card| of(**card, "Wrath of God"))
                        .map(|card| PriorityAction::CastSpell(*card)),
                    _ => return None,
                };
                Some(Answer::Priority(action.unwrap_or(PriorityAction::Pass)))
            }
            DecisionKind::DeclareAttackers(options) if first && self == PlayoutBoard::Raid => {
                let singer = options.attackers.iter().find(|option| {
                    state
                        .object(option.object)
                        .is_some_and(|object| object.card().name == "Redoubled Stormsinger")
                })?;
                Some(Answer::DeclareAttackers(vec![(
                    singer.object,
                    AttackTarget::Player(PlayerId::from_index(1)),
                )]))
            }
            _ => None,
        }
    }

    /// Whether what the board is there for is done, `given` answers in.
    pub fn is_over(self, state: &GameState, given: usize) -> bool {
        match self {
            PlayoutBoard::Swarm | PlayoutBoard::Sweep => {
                given > 6 && state.zone(Zone::Stack).is_empty()
            }
            PlayoutBoard::Raid => state.turn().number() > TURN,
            _ => false,
        }
    }

    fn hand(self, card: Cards<'_>, seat: usize) -> Result<Vec<Arc<CardDefinition>>, ScenarioError> {
        match self {
            PlayoutBoard::Big => turned(
                card,
                &[
                    "Serra Angel",
                    "Murder",
                    "Counterspell",
                    "Cultivate",
                    "Eternal Witness",
                    "Beast Within",
                    "Forest",
                ],
                seat,
                5,
            ),
            PlayoutBoard::Tokens => turned(
                card,
                &[
                    "Grizzly Bears",
                    "Llanowar Elves",
                    "Avenger of Zendikar",
                    "Forgotten Ancient",
                    "Plains",
                ],
                seat,
                4,
            ),
            PlayoutBoard::Swarm | PlayoutBoard::Raid => {
                turned(card, &["Murder", "Serra Angel", "Counterspell"], seat, 3)
            }
            PlayoutBoard::Sweep => turned(card, &["Wrath of God", "Murder", "Forest"], seat, 3),
            PlayoutBoard::Rocks | PlayoutBoard::Hoard => turned(
                card,
                &[
                    "Gray Merchant of Asphodel",
                    "Serra Angel",
                    "Solemn Simulacrum",
                    "Counterspell",
                    "Swords to Plowshares",
                    "Gilded Lotus",
                    "Beast Within",
                ],
                seat,
                6,
            ),
            PlayoutBoard::Early => turned(
                card,
                &[
                    "Sakura-Tribe Elder",
                    "Cultivate",
                    "Counterspell",
                    "Forest",
                    "Island",
                    "Serra Angel",
                    "Wood Elves",
                    "Sol Ring",
                ],
                seat,
                6,
            ),
        }
    }

    fn graveyard(
        self,
        card: Cards<'_>,
        seat: usize,
    ) -> Result<Vec<Arc<CardDefinition>>, ScenarioError> {
        let cards = match self {
            PlayoutBoard::Early => 0,
            _ => 12,
        };
        turned(card, LIBRARY, seat * 3, cards)
    }

    // A table: what stands on each board.
    #[allow(clippy::too_many_lines)]
    fn permanents(
        self,
        card: Cards<'_>,
        seat: usize,
    ) -> Result<Vec<PresetPermanent>, ScenarioError> {
        let mut out = standing(
            card,
            &[
                "Plains",
                "Island",
                "Swamp",
                "Mountain",
                "Forest",
                "Command Tower",
            ],
            seat,
            if self == PlayoutBoard::Early { 3 } else { 9 },
        )?;
        match self {
            PlayoutBoard::Big => {
                out.extend(standing(
                    card,
                    &[
                        "Serra Angel",
                        "Grizzly Bears",
                        "Llanowar Elves",
                        "Eternal Witness",
                        "Champion of Lambholt",
                        "Mother of Runes",
                        "Solemn Simulacrum",
                        "Blood Artist",
                        "Lhurgoyf",
                        "Wood Elves",
                        "Rhox Faithmender",
                        "Forgotten Ancient",
                    ],
                    seat * 3,
                    12,
                )?);
                out.extend(standing(
                    card,
                    &[
                        "Glorious Anthem",
                        "Skullclamp",
                        "Beastmaster Ascension",
                        "Swiftfoot Boots",
                        "Grave Pact",
                    ],
                    seat,
                    2,
                )?);
                out.extend(standing(card, ROCKS, seat, 2)?);
                if let Some(last) = out.last_mut() {
                    *last = tapped(card("Sol Ring")?);
                }
            }
            PlayoutBoard::Tokens => {
                for (nth, power) in (0u32..12).zip([1, 1, 2, 3].into_iter().cycle()) {
                    let token = ready(free_creature("Soldier", power, power));
                    out.push(with_counters(
                        token,
                        CounterKind::PlusOnePlusOne,
                        1 + nth % 3,
                    ));
                }
                out.extend(standing(
                    card,
                    &[
                        "Cathars' Crusade",
                        "Hardened Scales",
                        "Intangible Virtue",
                        "Doubling Season",
                    ],
                    seat,
                    2,
                )?);
            }
            PlayoutBoard::Swarm if seat == 0 => {
                out.extend(standing(card, SWARM, 0, SWARM.len())?);
                out.extend(vec![ready(goblin()); 74]);
            }
            PlayoutBoard::Raid if seat == 0 => {
                out.extend(standing(card, RAID, 0, RAID.len())?);
                out.extend(vec![ready(goblin()); 49]);
            }
            PlayoutBoard::Swarm | PlayoutBoard::Raid => {
                out.extend(standing(
                    card,
                    &["Serra Angel", "Grizzly Bears", "Glorious Anthem"],
                    seat,
                    6,
                )?);
            }
            PlayoutBoard::Sweep => {
                out.extend(vec![ready(free_creature("Soldier", 1, 1)); 24]);
                out.extend(standing(
                    card,
                    &[
                        "Blood Artist",
                        "Zulaport Cutthroat",
                        "Serra Angel",
                        "Grizzly Bears",
                    ],
                    seat,
                    1,
                )?);
            }
            PlayoutBoard::Hoard => {
                out.extend(standing(card, ROCKS, seat, ROCKS.len())?);
                out.extend(vec![ready(treasure()?); 40]);
                out.extend(standing(card, &["Serra Angel", "Llanowar Elves"], seat, 2)?);
            }
            PlayoutBoard::Rocks => {
                out.extend(standing(card, ROCKS, seat, ROCKS.len())?);
                out.extend(standing(
                    card,
                    &["Llanowar Elves", "Serra Angel", "Chromatic Lantern"],
                    seat,
                    2,
                )?);
            }
            PlayoutBoard::Early => {
                out.extend(standing(
                    card,
                    &[
                        "Llanowar Elves",
                        "Grizzly Bears",
                        "Sol Ring",
                        "Mother of Runes",
                    ],
                    seat,
                    1,
                )?);
            }
        }
        Ok(out)
    }
}

/// What makes a swarm.
const SWARM: &[&str] = &[
    "Krenko, Mob Boss",
    "Doubling Season",
    "Parallel Lives",
    "Glorious Anthem",
    "Impact Tremors",
];

/// What makes a raid.
const RAID: &[&str] = &[
    "Krenko, Mob Boss",
    "Redoubled Stormsinger",
    "Parallel Lives",
    "Glorious Anthem",
];

/// A Goblin as Krenko makes them.
fn goblin() -> Arc<CardDefinition> {
    let mut goblin = (*free_creature("Goblin", 1, 1)).clone();
    goblin.subtypes.push(Subtype("Goblin".to_owned()));
    Arc::new(goblin)
}

/// The predefined Treasure token.
fn treasure() -> Result<Arc<CardDefinition>, ScenarioError> {
    let unknown = || ScenarioError::from(CorpusError::UnknownCard("treasure".to_owned()));
    let library = builtin::library().map_err(|_| unknown())?;
    let file = library.token("treasure").ok_or_else(unknown)?;
    Ok(Arc::new(token_definition(&file.token, &caps())))
}

/// Artifacts that make mana.
const ROCKS: &[&str] = &[
    "Arcane Signet",
    "Mind Stone",
    "Fellwar Stone",
    "Azorius Signet",
    "Commander's Sphere",
    "Thran Dynamo",
    "Worn Powerstone",
    "Coalition Relic",
    "Gilded Lotus",
    "Sol Ring",
];

/// What the libraries and graveyards hold.
const LIBRARY: &[&str] = &[
    "Forest",
    "Serra Angel",
    "Plains",
    "Murder",
    "Llanowar Elves",
    "Island",
    "Grizzly Bears",
    "Cultivate",
    "Swamp",
    "Solemn Simulacrum",
];

/// `count` cards of `names`, beginning at the place `from`.
fn turned(
    card: Cards<'_>,
    names: &[&str],
    from: usize,
    count: usize,
) -> Result<Vec<Arc<CardDefinition>>, ScenarioError> {
    names
        .iter()
        .cycle()
        .skip(from % names.len())
        .take(count)
        .map(|name| card(name))
        .collect()
}

fn standing(
    card: Cards<'_>,
    names: &[&str],
    from: usize,
    count: usize,
) -> Result<Vec<PresetPermanent>, ScenarioError> {
    Ok(turned(card, names, from, count)?
        .into_iter()
        .map(ready)
        .collect())
}

fn library(card: Cards<'_>, seat: usize) -> Result<Vec<Arc<CardDefinition>>, ScenarioError> {
    turned(card, LIBRARY, seat, 70)
}
