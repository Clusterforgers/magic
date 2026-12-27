//! Boards a bot's playout meets, for counting what the engine's answers cost on them: a big table of four, tokens with
//! counters, mana rocks and an early turn (`docs/performance.md`, Playouts). The example `board_cost` plays them out.

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::value::CounterKind;
use mtg_engine::format::Commander;
use mtg_engine::turn::Step;
use mtg_engine::{GameSetup, PresetPermanent};

use crate::cards::free_creature;
use crate::corpus::card;
use crate::scenario::{Scenario, ScenarioError, ready, tapped, with_counters};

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
}

impl PlayoutBoard {
    /// Every board.
    pub const ALL: [PlayoutBoard; 4] = [
        PlayoutBoard::Big,
        PlayoutBoard::Tokens,
        PlayoutBoard::Rocks,
        PlayoutBoard::Early,
    ];

    /// The board's name on a command line.
    pub const fn name(self) -> &'static str {
        match self {
            PlayoutBoard::Big => "big",
            PlayoutBoard::Tokens => "tokens",
            PlayoutBoard::Rocks => "rocks",
            PlayoutBoard::Early => "early",
        }
    }

    /// The game with this board, in a main phase of the first seat.
    pub fn setup(self) -> Result<GameSetup, ScenarioError> {
        self.setup_with(&|name| Ok(card(name)?))
    }

    /// [`PlayoutBoard::setup`] with the cards `card` gives for their names.
    pub fn setup_with(self, card: Cards<'_>) -> Result<GameSetup, ScenarioError> {
        let turn = if self == PlayoutBoard::Early { 5 } else { 41 };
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
            PlayoutBoard::Rocks => turned(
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
