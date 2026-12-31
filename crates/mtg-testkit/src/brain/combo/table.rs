//! The table of known combos of two and three cards (`data/combos.tsv`, from Commander Spellbook), read once per process:
//! each card by its name, and the combos that win or go on without end by the cards they take.

use std::collections::HashMap;
use std::sync::OnceLock;

use mtg_core::color::{Color, ColorSet};

/// The combos as `scripts/combos.mjs` writes them; the head of the file says how.
const SOURCE: &str = include_str!("../../../data/combos.tsv");

/// On the battlefield.
pub const BATTLEFIELD: u8 = 1;
/// In the hand, to be cast from there.
pub const HAND: u8 = 2;
/// In the graveyard.
pub const GRAVEYARD: u8 = 4;
/// In exile.
pub const EXILE: u8 = 8;
/// In the library.
pub const LIBRARY: u8 = 16;
/// In the command zone.
pub const COMMAND: u8 = 32;
/// Only as its player's commander.
pub const COMMANDER: u8 = 64;

/// What the results of a combo do to a game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// It wins, or kills at once.
    Wins,
    /// Mana, cards, tokens or life without end: it wins with an outlet.
    Endless,
    /// Mere value; no bot counts it.
    Value,
}

/// A card a combo takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Part {
    /// The card, by its place in [`Table::cards`].
    pub card: u16,
    /// The zones it may be in, as bits.
    pub zones: u8,
}

/// A known combo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Combo {
    /// How many decks hold it.
    pub decks: u32,
    /// The mana it takes once its cards are where they have to be.
    pub mana: u32,
    /// What it does.
    pub kind: Kind,
    /// Whether it needs something more than its cards and mana.
    pub more: bool,
    /// Its cards, two or three.
    pub parts: Vec<Part>,
}

impl Combo {
    /// Whether the combo takes the card `card`.
    pub fn takes(&self, card: u16) -> bool {
        self.parts.iter().any(|part| part.card == card)
    }
}

/// A card of the table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    /// Its name.
    pub name: &'static str,
    /// Its colour identity.
    pub identity: ColorSet,
    /// Its mana value.
    pub cost: u32,
    /// The decks that hold the most played combo with it.
    pub decks: u32,
    /// The combos with it that win or go on without end, by their place in [`Table::combos`], the most played first.
    pub combos: Vec<u16>,
}

/// The known combos and their cards.
#[derive(Debug, Default)]
pub struct Table {
    /// The cards, by name.
    pub cards: Vec<Piece>,
    /// The combos, the most played first.
    pub combos: Vec<Combo>,
    names: HashMap<&'static str, u16>,
}

impl Table {
    /// The table of the known combos.
    pub fn known() -> &'static Table {
        static TABLE: OnceLock<Table> = OnceLock::new();
        TABLE.get_or_init(|| Table::read(SOURCE))
    }

    /// The table `text` tells; a line that is none is left out.
    fn read(text: &'static str) -> Table {
        let mut table = Table::default();
        let mut combos = false;
        for line in text.lines().filter(|line| !line.starts_with('#')) {
            if line.is_empty() {
                combos = true;
            } else if combos {
                table.combos.extend(combo(line));
            } else {
                table.cards.extend(piece(line));
            }
        }
        for (at, card) in (0u16..).zip(&table.cards) {
            table.names.insert(card.name, at);
            // A card of two faces is known by its front too.
            if let Some((front, _)) = card.name.split_once(" // ") {
                table.names.entry(front).or_insert(at);
            }
        }
        for (at, combo) in (0u16..).zip(&table.combos) {
            for part in combo.parts.iter().filter(|_| combo.kind != Kind::Value) {
                if let Some(card) = table.cards.get_mut(usize::from(part.card)) {
                    card.combos.push(at);
                    card.decks = card.decks.max(combo.decks);
                }
            }
        }
        table
    }

    /// The card called `name`, when a combo that wins or goes on without end takes it.
    pub fn piece(&self, name: &str) -> Option<u16> {
        let at = *self.names.get(name)?;
        (!self.card(at)?.combos.is_empty()).then_some(at)
    }

    /// The card at `at`.
    pub fn card(&self, at: u16) -> Option<&Piece> {
        self.cards.get(usize::from(at))
    }

    /// The combo at `at`.
    pub fn combo(&self, at: u16) -> Option<&Combo> {
        self.combos.get(usize::from(at))
    }
}

/// The card a line tells.
fn piece(line: &'static str) -> Option<Piece> {
    let mut cells = line.split('\t');
    Some(Piece {
        name: cells.next()?,
        identity: cells
            .next()?
            .chars()
            .filter_map(Color::from_symbol)
            .collect(),
        cost: cells.next()?.parse().ok()?,
        decks: 0,
        combos: Vec::new(),
    })
}

/// The combo a line tells.
fn combo(line: &str) -> Option<Combo> {
    let mut cells = line.split('\t');
    let decks = cells.next()?.parse().ok()?;
    let mana = cells.next()?.parse().ok()?;
    let does = cells.next()?;
    let kind = match does.chars().next()? {
        'W' => Kind::Wins,
        'E' => Kind::Endless,
        _ => Kind::Value,
    };
    let parts: Option<Vec<Part>> = cells.next()?.split(' ').map(part).collect();
    Some(Combo {
        decks,
        mana,
        kind,
        more: does.ends_with('+'),
        parts: parts?,
    })
}

/// The part `text` tells: the line of its card and the letters of its zones.
fn part(text: &str) -> Option<Part> {
    let letters = text.find(|c: char| !c.is_ascii_digit())?;
    let zones = text[letters..].chars().fold(0, |zones, letter| {
        zones
            | match letter {
                'B' => BATTLEFIELD,
                'H' => HAND,
                'G' => GRAVEYARD,
                'E' => EXILE,
                'L' => LIBRARY,
                'C' => COMMAND,
                '!' => COMMANDER,
                _ => 0,
            }
    });
    Some(Part {
        card: text[..letters].parse().ok()?,
        zones,
    })
}

#[cfg(test)]
mod tests {
    //! Goal: the table is read whole, every card is found by its name and by its front face, and its combos are those that
    //! take it. The corpus cards it names are played automatically.
    #![allow(clippy::unwrap_used)]
    use std::collections::HashSet;

    use rstest::rstest;

    use super::*;
    use crate::corpus::{card, corpus};

    #[test]
    fn every_line_is_read() {
        let lines = SOURCE.lines().filter(|line| !line.starts_with('#'));
        let table = Table::known();
        assert_eq!(table.cards.len() + table.combos.len() + 1, lines.count());
        for combo in &table.combos {
            let cards: HashSet<u16> = combo.parts.iter().map(|part| part.card).collect();
            assert!((2..=3).contains(&cards.len()), "{combo:?}");
            for part in &combo.parts {
                assert!(part.zones & !COMMANDER != 0, "{combo:?}");
                let card = table.card(part.card).unwrap();
                assert!(card.decks >= combo.decks || combo.kind == Kind::Value);
            }
        }
        let in_order = table
            .combos
            .windows(2)
            .all(|two| two[0].decks >= two[1].decks);
        assert!(in_order);
    }

    #[rstest]
    #[case::win("Thassa's Oracle", "Demonic Consultation", Kind::Wins)]
    #[case::drain("Exquisite Blood", "Sanguine Bond", Kind::Wins)]
    #[case::mana("Isochron Scepter", "Dramatic Reversal", Kind::Endless)]
    fn a_pair_is_found_from_both_cards(#[case] a: &str, #[case] b: &str, #[case] kind: Kind) {
        let table = Table::known();
        let [a, b] = [a, b].map(|name| table.piece(name).unwrap());
        for (one, other) in [(a, b), (b, a)] {
            let combos = &table.card(one).unwrap().combos;
            let pair = combos.iter().map(|at| table.combo(*at).unwrap());
            let mut pair = pair.filter(|combo| combo.parts.len() == 2 && combo.takes(other));
            assert_eq!(pair.next().unwrap().kind, kind);
        }
    }

    #[rstest]
    #[case("Grizzly Bears")]
    #[case("Forest")]
    #[case("")]
    fn a_card_of_no_combo_is_no_piece(#[case] name: &str) {
        assert_eq!(Table::known().piece(name), None);
    }

    /// The corpus holds what the table says of a card: its identity, and rules that run by themselves, or a draft that the
    /// game plays in their place.
    #[test]
    fn the_cards_of_the_corpus_play_and_are_told_right() {
        let corpus = corpus().unwrap();
        let names: HashSet<&str> = corpus.names().collect();
        let drafts = concat!(env!("CARGO_MANIFEST_DIR"), "/../mtg-cli/drafts");
        let drafted = |name: &str| {
            let plain = name.to_lowercase().replace([',', '\''], "");
            let file = plain.replace([' ', '-'], "_");
            std::path::Path::new(&format!("{drafts}/{file}.json")).exists()
        };
        let (mut held, mut wrong) = (0, Vec::new());
        for piece in &Table::known().cards {
            if !names.contains(piece.name) {
                continue;
            }
            held += 1;
            let support = corpus.support(piece.name).unwrap().support;
            let plays = support.runs_whole() || drafted(piece.name);
            if !plays || card(piece.name).unwrap().color_identity() != piece.identity {
                wrong.push((piece.name, support));
            }
        }
        assert!(held > 1_500, "{held}");
        assert!(wrong.is_empty(), "{wrong:?}");
    }
}
