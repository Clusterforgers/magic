//! Format rules: the hooks that make Normal, and later Commander, different games on one engine.

use std::collections::BTreeMap;
use std::fmt::Debug;
use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_core::card::Supertype;
use mtg_core::ids::PlayerId;
use thiserror::Error;

use crate::player::LossReason;
use crate::state::{GameResult, GameState};
use crate::turn::{MAX_HAND_SIZE, POISON_LOSS};

mod commander;
mod companion;
mod delve;
mod ruleset;

pub use commander::Commander;
pub use delve::Delve;
pub use ruleset::RuleSet;

/// Why a deck is not legal in a format.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum DeckError {
    /// Fewer cards than the format's minimum.
    #[error("deck has {got} cards but needs at least {min}")]
    TooFewCards {
        /// Required minimum.
        min: usize,
        /// Cards in the deck.
        got: usize,
    },
    /// More copies of a card than allowed.
    #[error("{name} appears {got} times; the limit is {max}")]
    TooManyCopies {
        /// Card name.
        name: String,
        /// Allowed copies.
        max: usize,
        /// Copies in the deck.
        got: usize,
    },
    /// The deck is not the size the format asks for.
    #[error("deck has {got} cards but needs exactly {expected}")]
    WrongSize {
        /// Required size.
        expected: usize,
        /// Cards in the deck, commanders included.
        got: usize,
    },
    /// The format has no command zone, so a seat cannot start with commanders.
    #[error("this format has no command zone, so a deck cannot name commanders")]
    CommandersNotAllowed,
    /// A Commander deck names no commander.
    #[error("a Commander deck needs a commander")]
    NoCommander,
    /// More commanders than the game allows.
    #[error("a deck has at most {max} commanders, not {got}")]
    TooManyCommanders {
        /// The most commanders a seat may start with.
        max: usize,
        /// Commanders named.
        got: usize,
    },
    /// A card that cannot be a commander.
    #[error("{name} cannot be a commander: it is no legendary creature and does not say it can be")]
    NotACommander {
        /// Card name.
        name: String,
    },
    /// Two commanders that are not partners.
    #[error("{first} and {second} cannot be commanders together")]
    NotPartners {
        /// The first commander.
        first: String,
        /// The second commander.
        second: String,
    },
    /// A card with a color outside the commanders' color identity.
    #[error("{name} has {outside} in its color identity, outside the commanders' ({identity})")]
    OutsideColorIdentity {
        /// Card name.
        name: String,
        /// The colors of the card outside the identity, as WUBRG letters.
        outside: String,
        /// The commanders' color identity, as WUBRG letters (`C` when colorless).
        identity: String,
    },
    /// A card named as a companion that has no companion ability the engine reads.
    #[error("{name} is no companion: it has no companion ability the game reads")]
    NotACompanion {
        /// Card name.
        name: String,
    },
    /// The starting deck does not meet the companion's condition.
    #[error("{name} cannot be the companion: {reason}")]
    CompanionCondition {
        /// The companion's name.
        name: String,
        /// Which part of the deck breaks the condition.
        reason: String,
    },
}

/// The mulligans that cost no card at a table of `players`: the first in a game of more than two (CR 103.5c, 800.1).
/// In a Brawl game it is free at every table; no [`FormatRules`] here is that format.
pub fn free_first_mulligan(players: usize) -> u32 {
    u32::from(players > 2)
}

/// How a format handles the opening-hand mulligan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MulliganRule {
    /// Cards in an opening hand.
    pub hand_size: usize,
    /// Mulligans that do not cost a card at the bottom step.
    pub free_mulligans: u32,
}

impl MulliganRule {
    /// Cards a player who has taken `mulligans` mulligans puts on the bottom (London mulligan).
    pub fn bottom_count(&self, mulligans: u32) -> usize {
        mulligans.saturating_sub(self.free_mulligans) as usize
    }
}

/// A zone a format adds on top of the standard ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtraZone {
    /// The command zone (Commander extension point).
    Command,
}

/// Format-specific rules. A game reads the ones its table can override through [`RuleSet`], never from here.
///
/// [`Normal`], [`Commander`] and [`Delve`] implement it: Commander adds a command zone, commanders, colour identity, a tax on casting a commander and a [`loss_condition`](FormatRules::loss_condition) for commander damage.
pub trait FormatRules: Debug + Send + Sync {
    /// Short stable name, hashed into the game state.
    fn name(&self) -> &'static str;
    /// Life each player starts with.
    fn starting_life(&self) -> i32;
    /// The life total a Two-Headed Giant team shares at the start (CR 810.4).
    fn team_life(&self) -> i32 {
        30
    }
    /// Checks a player's deck.
    fn validate_deck(&self, deck: &[Arc<CardDefinition>]) -> Result<(), DeckError>;
    /// Checks a seat: its `deck` (every card but the commanders) and the `commanders` it starts with in the command
    /// zone, under the `rules` of the game (the deck relaxations of its house rules). A format without a command zone
    /// refuses commanders and has no relaxations.
    fn validate_seat(
        &self,
        deck: &[Arc<CardDefinition>],
        commanders: &[Arc<CardDefinition>],
        _rules: &RuleSet<'_>,
    ) -> Result<(), DeckError> {
        if commanders.is_empty() {
            self.validate_deck(deck)
        } else {
            Err(DeckError::CommandersNotAllowed)
        }
    }
    /// The fewest cards a starting deck holds under the `rules` of the game, which a companion such as Yorion measures
    /// itself against.
    fn deck_minimum(&self, _rules: &RuleSet<'_>) -> usize {
        NORMAL_MIN_DECK
    }
    /// Checks the `companion` a seat names (CR 702.139a) against its starting deck: the `deck` and the `commanders`
    /// it starts with, under the `rules` of the game.
    fn validate_companion(
        &self,
        companion: &Arc<CardDefinition>,
        deck: &[Arc<CardDefinition>],
        commanders: &[Arc<CardDefinition>],
        rules: &RuleSet<'_>,
    ) -> Result<(), DeckError> {
        companion::check_companion(companion, deck, commanders, self.deck_minimum(rules))
    }
    /// The opening-hand mulligan rule in a game of `player_count` players.
    fn mulligan_rule(&self, player_count: usize) -> MulliganRule;
    /// Zones beyond library, hand, battlefield, graveyard, stack and exile.
    fn extra_zones(&self) -> &'static [ExtraZone] {
        &[]
    }
    /// Whether the starting player skips their first draw.
    fn skips_first_draw(&self, player_count: usize) -> bool;
    /// The most cards a player keeps in hand at the cleanup step.
    fn max_hand_size(&self) -> usize {
        MAX_HAND_SIZE
    }
    /// The poison counters that make a player lose (CR 704.5c).
    fn poison_threshold(&self) -> u32 {
        POISON_LOSS
    }
    /// The generic mana a commander costs more for each time it was cast from the command zone (CR 903.8).
    fn commander_tax(&self) -> u32 {
        0
    }
    /// The combat damage from one commander that makes a player lose, if the format has the rule (CR 903.10a).
    fn commander_damage(&self) -> Option<u32> {
        None
    }
    /// A format-specific reason `player` has lost, checked with state-based actions.
    fn loss_condition(&self, _state: &GameState, _player: PlayerId) -> Option<LossReason> {
        None
    }
    /// The game result once decided: one player left wins, none left is a draw.
    fn game_result(&self, state: &GameState) -> Option<GameResult> {
        let mut alive = state.alive_players();
        match (alive.next(), alive.next()) {
            (None, _) => Some(GameResult::Draw),
            (Some(winner), None) => Some(GameResult::Winner(winner)),
            _ => None,
        }
    }
}

/// The Normal (constructed 60-card) format.
#[derive(Debug, Clone, Copy, Default)]
pub struct Normal;

/// Minimum deck size in Normal.
pub const NORMAL_MIN_DECK: usize = 60;
/// Maximum copies of a non-basic-land card in Normal.
pub const NORMAL_MAX_COPIES: usize = 4;

impl FormatRules for Normal {
    fn name(&self) -> &'static str {
        "normal"
    }

    fn starting_life(&self) -> i32 {
        20
    }

    fn validate_deck(&self, deck: &[Arc<CardDefinition>]) -> Result<(), DeckError> {
        if deck.len() < NORMAL_MIN_DECK {
            return Err(DeckError::TooFewCards {
                min: NORMAL_MIN_DECK,
                got: deck.len(),
            });
        }
        let mut copies: BTreeMap<&str, usize> = BTreeMap::new();
        for card in deck
            .iter()
            .filter(|c| !c.supertypes.contains(&Supertype::Basic))
        {
            *copies.entry(card.name.as_str()).or_default() += 1;
        }
        match copies.into_iter().find(|(_, n)| *n > NORMAL_MAX_COPIES) {
            Some((name, got)) => Err(DeckError::TooManyCopies {
                name: name.to_owned(),
                max: NORMAL_MAX_COPIES,
                got,
            }),
            None => Ok(()),
        }
    }

    fn mulligan_rule(&self, player_count: usize) -> MulliganRule {
        MulliganRule {
            hand_size: 7,
            free_mulligans: free_first_mulligan(player_count),
        }
    }

    fn skips_first_draw(&self, player_count: usize) -> bool {
        player_count == 2
    }
}

#[cfg(test)]
mod tests {
    //! Goal: the Normal format enforces deck size and copy limits (basics exempt) and reports its constants.
    use super::*;
    use mtg_core::card::CardType;
    use mtg_core::color::Color;
    use rstest::rstest;

    fn deck(spells: &[(&str, usize)], forests: usize) -> Vec<Arc<CardDefinition>> {
        let mut cards = Vec::new();
        for (name, n) in spells {
            let card = Arc::new(CardDefinition::new(*name).with_type(CardType::Creature));
            cards.extend(std::iter::repeat_n(card, *n));
        }
        let forest = Arc::new(CardDefinition::basic_land(Some(Color::Green)));
        cards.extend(std::iter::repeat_n(forest, forests));
        cards
    }

    #[rstest]
    #[case(&[("A", 4), ("B", 4)], 52, true)]
    #[case(&[("A", 4)], 56, true)]
    #[case(&[("A", 4)], 55, false)]
    #[case(&[("A", 5)], 55, false)]
    #[case(&[("A", 1)], 100, true)]
    #[case(&[], 60, true)]
    #[case(&[], 59, false)]
    fn deck_validation_table(
        #[case] spells: &[(&str, usize)],
        #[case] forests: usize,
        #[case] legal: bool,
    ) {
        assert_eq!(Normal.validate_deck(&deck(spells, forests)).is_ok(), legal);
    }

    #[test]
    fn errors_say_what_is_wrong() {
        assert_eq!(
            Normal.validate_deck(&deck(&[("A", 5)], 55)),
            Err(DeckError::TooManyCopies {
                name: "A".into(),
                max: 4,
                got: 5
            })
        );
        assert!(matches!(
            Normal.validate_deck(&[]),
            Err(DeckError::TooFewCards { min: 60, got: 0 })
        ));
    }

    #[rstest]
    #[case(2, true)]
    #[case(3, false)]
    #[case(8, false)]
    fn only_two_player_games_skip_the_first_draw(#[case] players: usize, #[case] skips: bool) {
        assert_eq!(Normal.skips_first_draw(players), skips);
    }

    #[rstest]
    #[case(0, 0, 0)]
    #[case(1, 0, 1)]
    #[case(3, 0, 3)]
    #[case(1, 1, 0)]
    #[case(3, 1, 2)]
    fn london_mulligan_bottoms_one_per_paid_mulligan(
        #[case] mulligans: u32,
        #[case] free: u32,
        #[case] bottom: usize,
    ) {
        let rule = MulliganRule {
            hand_size: 7,
            free_mulligans: free,
        };
        assert_eq!(rule.bottom_count(mulligans), bottom);
    }

    #[rstest]
    fn the_first_mulligan_is_free_at_a_table_of_more_than_two_in_every_format(
        #[values(2, 3, 4, 8)] players: usize,
    ) {
        let formats: [&dyn FormatRules; 2] = [&Normal, &Commander];
        for format in formats {
            let rule = format.mulligan_rule(players);
            assert_eq!(rule.hand_size, 7);
            assert_eq!(rule.free_mulligans, u32::from(players != 2), "{format:?}");
            assert_eq!(rule.bottom_count(1), usize::from(players == 2));
        }
    }

    #[test]
    fn normal_constants() {
        assert_eq!(Normal.starting_life(), 20);
        assert_eq!(Normal.extra_zones().len(), 0);
        assert_eq!(Normal.name(), "normal");
    }
}
