//! Boards past anything a table reaches by hand: many permanents, many tokens, many triggers at once, a deep stack,
//! copies of copies, long chains of Auras. The stress example (`mtg-protocol`, `stress_table`) times every action, view,
//! forecast and message on them, and the bounds are held by the tests of the same crate.

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_engine::format::Commander;
use mtg_engine::turn::Step;
use mtg_engine::{GameSetup, PresetPermanent};

use crate::cards::free_creature;
use crate::corpus::card;
use crate::scenario::{Scenario, ScenarioError, attached_to, ready};

/// One crowded board.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Board {
    /// Permanents that read and change each other: anthems, doublers, token makers, mana of every kind.
    Mixed,
    /// Vanilla tokens under static effects that count the board.
    Tokens,
    /// Creatures whose deaths each set off many triggers, and a sweep in hand.
    Triggers,
    /// Instants enough to hold a deep stack, with the mana for them.
    Stack,
    /// Copies of copies of creatures, under a type changer.
    Copies,
    /// Auras stacked on a few creatures that count them.
    Auras,
}

impl Board {
    /// Every board.
    pub const ALL: [Board; 6] = [
        Board::Mixed,
        Board::Tokens,
        Board::Triggers,
        Board::Stack,
        Board::Copies,
        Board::Auras,
    ];

    /// The board's name on a command line.
    pub const fn name(self) -> &'static str {
        match self {
            Board::Mixed => "mixed",
            Board::Tokens => "tokens",
            Board::Triggers => "triggers",
            Board::Stack => "stack",
            Board::Copies => "copies",
            Board::Auras => "auras",
        }
    }

    /// The game of `seats` with about `size` permanents a seat, in the first main phase of turn 9.
    pub fn setup(self, seats: usize, size: usize) -> Result<GameSetup, ScenarioError> {
        let mut table =
            Scenario::new(seats)
                .format(Arc::new(Commander))
                .seed(7)
                .at(9, 0, Step::Main1);
        for seat in 0..seats {
            table = table
                .life(seat, 4000)
                .library(seat, library(300)?)
                .hand(seat, self.hand()?)
                .battlefield(seat, self.permanents(seat, size)?);
        }
        table.setup()
    }

    fn hand(self) -> Result<Vec<Arc<CardDefinition>>, ScenarioError> {
        let of = |names: &[&str]| -> Result<Vec<_>, ScenarioError> {
            names.iter().map(|name| Ok(card(name)?)).collect()
        };
        match self {
            Board::Mixed | Board::Tokens => {
                of(&["Overrun", "Wrath of God", "Lightning Bolt", "Clone"])
            }
            Board::Triggers => of(&["Wrath of God", "Blasphemous Act", "Murder"]),
            Board::Stack => {
                let mut hand = vec![card("Lightning Bolt")?; 20];
                hand.extend(vec![card("Counterspell")?; 5]);
                Ok(hand)
            }
            Board::Copies => of(&["Clone", "Rite of Replication", "Phyrexian Metamorph"]),
            Board::Auras => of(&["Rancor", "Murder", "Cyclonic Rift"]),
        }
    }

    fn permanents(self, seat: usize, size: usize) -> Result<Vec<PresetPermanent>, ScenarioError> {
        let lands = size.min(40);
        let mut out = cycle(&["Plains", "Island", "Swamp", "Mountain", "Forest"], lands)?;
        let left = size - lands;
        match self {
            Board::Mixed => out.extend(cycle(
                &[
                    "Doubling Season",
                    "Cathars' Crusade",
                    "Glorious Anthem",
                    "Coat of Arms",
                    "Blood Artist",
                    "Panharmonicon",
                    "Beastmaster Ascension",
                    "Avenger of Zendikar",
                    "Impact Tremors",
                    "Lhurgoyf",
                    "Rhystic Study",
                    "Smothering Tithe",
                    "Goblin Bombardment",
                    "Strionic Resonator",
                    "Nightmare",
                    "Ajani's Pridemate",
                ],
                left,
            )?),
            Board::Tokens => {
                out.extend(cycle(&["Coat of Arms", "Glorious Anthem"], left.min(4))?);
                out.extend(vec![
                    ready(free_creature("Soldier", 1, 1));
                    left.saturating_sub(4)
                ]);
            }
            Board::Triggers => {
                out.extend(cycle(
                    &["Blood Artist", "Zulaport Cutthroat", "Impact Tremors"],
                    left.min(30),
                )?);
                out.extend(vec![
                    ready(free_creature("Soldier", 1, 1));
                    left.saturating_sub(30)
                ]);
            }
            Board::Stack => out.extend(cycle(&["Rhystic Study", "Impact Tremors"], left.min(6))?),
            Board::Copies => out.extend(cycle(
                &[
                    "Spark Double",
                    "Arcane Adaptation",
                    "Maskwood Nexus",
                    "Helm of the Host",
                ],
                left.min(40),
            )?),
            Board::Auras => {
                out.push(ready(free_creature("Host", 2, 2)));
                let auras = [
                    "Rancor",
                    "Ethereal Armor",
                    "All That Glitters",
                    "Eldrazi Conscription",
                    "Bear Umbra",
                ];
                for name in auras.iter().cycle().take(left) {
                    out.push(attached_to(ready(card(name)?), seat, lands));
                }
            }
        }
        Ok(out)
    }
}

fn cycle(names: &[&str], count: usize) -> Result<Vec<PresetPermanent>, ScenarioError> {
    names
        .iter()
        .cycle()
        .take(count)
        .map(|name| Ok(ready(card(name)?)))
        .collect()
}

fn library(count: usize) -> Result<Vec<Arc<CardDefinition>>, ScenarioError> {
    ["Forest", "Lightning Bolt", "Clone", "Plains", "Murder"]
        .iter()
        .cycle()
        .take(count)
        .map(|name| Ok(card(name)?))
        .collect()
}
