//! The tables the detectors watch: the precon lists, Commander decks built round a theme from corpus cards, random
//! Commander decks and the duel decks.

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_core::card::CardType;
use mtg_core::house::HouseRules;
use mtg_core::teams::{TeamMode, Teams};
use mtg_engine::GameSetup;
use mtg_engine::format::Commander;
use mtg_engine::rng::GameRng;

use crate::brain::threat::traits;
use crate::brain_decks::{Duel, duel_setup};
use crate::commander_cards::{commander_fuzz_setup, themed_deck};
use crate::corpus::CorpusError;
use crate::fixture_decks::{FixtureDeck, commander_game, fixture_deck};

/// The deck lists played as printed.
const LISTS: [&str; 4] = [
    "owner",
    "precon_calling_all_angels",
    "precon_tramplesaurus_rex",
    "precon_wretched_ranks",
];

/// What the cards of a themed deck have in common.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Theme {
    /// Auras and Equipment on its creatures.
    Attached,
    /// Cards that make tokens.
    Tokens,
    /// Cards that sacrifice.
    Sacrifice,
    /// Cards that take from graveyards, and big creatures.
    Reanimator,
    /// Instants and sorceries.
    Spells,
    /// Counterspells, removal and wipes.
    Control,
}

impl Theme {
    /// Every theme.
    pub const ALL: [Theme; 6] = [
        Theme::Attached,
        Theme::Tokens,
        Theme::Sacrifice,
        Theme::Reanimator,
        Theme::Spells,
        Theme::Control,
    ];

    /// Whether `card` belongs to the theme.
    pub fn holds(self, card: &CardDefinition) -> bool {
        let says = |word: &str| {
            card.rules
                .iter()
                .any(|rule| format!("{rule:?}").contains(word))
        };
        match self {
            Theme::Attached => card
                .subtypes
                .iter()
                .any(|kind| matches!(kind.0.as_str(), "Aura" | "Equipment")),
            Theme::Tokens => says("CreateToken"),
            Theme::Sacrifice => says("Sacrifice"),
            Theme::Reanimator => {
                says("Graveyard")
                    || (card.is_type(CardType::Creature) && card.power.is_some_and(|p| p >= 6))
            }
            Theme::Spells => card.is_type(CardType::Instant) || card.is_type(CardType::Sorcery),
            Theme::Control => {
                let read = traits(card);
                read.counter || read.wipe || (read.removal && !read.permanent)
            }
        }
    }
}

/// Which games are watched.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Four Commander decks, each for itself: the lists, themed decks and random decks in turn.
    Pod,
    /// Two seats: the 60-card duel decks and themed Commander decks in turn.
    Duel,
    /// Two-Headed Giant with themed Commander decks.
    Giant,
}

/// `seats` themed Commander decks drawn from `seed`.
fn themed(seats: usize, seed: u64) -> Result<GameSetup, CorpusError> {
    let mut decks: Vec<Vec<Arc<CardDefinition>>> = Vec::with_capacity(seats);
    let mut leaders = Vec::with_capacity(seats);
    let first = usize::try_from(seed % 6).unwrap_or(0);
    for seat in 0..seats {
        let theme = Theme::ALL[(first + seat) % Theme::ALL.len()];
        let mut rng = GameRng::substream(seed, 9_900 + seat as u64);
        let (deck, leader) = themed_deck(&mut rng, |card| theme.holds(card))?;
        decks.push(deck);
        leaders.push(vec![leader]);
    }
    Ok(GameSetup::new(Arc::new(Commander), seed, decks).with_commanders(leaders))
}

/// The table of `seed` in `mode`.
pub fn table(mode: Mode, seed: u64) -> Result<GameSetup, CorpusError> {
    match (mode, seed % 3) {
        (Mode::Pod, 0) => {
            let lists: Vec<FixtureDeck> = LISTS
                .iter()
                .map(|name| fixture_deck(name))
                .collect::<Result<_, _>>()?;
            Ok(commander_game(&lists.iter().collect::<Vec<_>>(), seed))
        }
        (Mode::Pod, 1) => commander_fuzz_setup(4, seed),
        (Mode::Pod, _) => themed(4, seed),
        (Mode::Duel, 0 | 1) => {
            let all = Duel::ALL.len();
            let at = usize::try_from(seed / 3).unwrap_or(0);
            let decks = [Duel::ALL[at % all], Duel::ALL[(at / all) % all]];
            duel_setup(&decks, seed, HouseRules::default())
        }
        (Mode::Duel, _) => themed(2, seed),
        (Mode::Giant, _) => Ok(themed(4, seed)?.with_house_rules(HouseRules {
            teams: Some(Teams::even(TeamMode::TwoHeadedGiant, 2, 2)),
            ..HouseRules::default()
        })),
    }
}

#[cfg(test)]
mod tests {
    //! Goal: every theme finds its cards in the corpus, so that a renamed type shows here and not as a themed deck of
    //! nothing but filler.
    #![allow(clippy::unwrap_used)]

    use rstest::rstest;

    use super::Theme;
    use crate::corpus::corpus;

    #[rstest]
    #[case::attached(Theme::Attached)]
    #[case::tokens(Theme::Tokens)]
    #[case::sacrifice(Theme::Sacrifice)]
    #[case::reanimator(Theme::Reanimator)]
    #[case::spells(Theme::Spells)]
    #[case::control(Theme::Control)]
    fn a_theme_holds_enough_cards_for_a_deck(#[case] theme: Theme) {
        let cards = corpus().unwrap();
        let held = cards
            .names()
            .filter(|name| theme.holds(&cards.card(name).unwrap()));
        let held = held.count();
        assert!(held >= 1_000, "{theme:?}: {held} cards");
    }
}
