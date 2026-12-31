//! The format of a Delves fight: Commander, but that the first mulligan is free at a table of every size.

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_core::ids::PlayerId;

use super::{Commander, DeckError, ExtraZone, FormatRules, MulliganRule, RuleSet};
use crate::player::LossReason;
use crate::state::GameState;

/// Commander as a hero plays it against a boss, alone or with partners.
#[derive(Debug, Clone, Copy, Default)]
pub struct Delve;

/// The mulligans that cost no card in a fight, however many heroes stand in it (CR 103.5c counts more than two players).
pub const DELVE_FREE_MULLIGANS: u32 = 1;

impl FormatRules for Delve {
    // The state's hash and the table read the name; a fight is a Commander game to both.
    fn name(&self) -> &'static str {
        Commander.name()
    }

    fn starting_life(&self) -> i32 {
        Commander.starting_life()
    }

    fn team_life(&self) -> i32 {
        Commander.team_life()
    }

    fn validate_deck(&self, deck: &[Arc<CardDefinition>]) -> Result<(), DeckError> {
        Commander.validate_deck(deck)
    }

    fn validate_seat(
        &self,
        deck: &[Arc<CardDefinition>],
        commanders: &[Arc<CardDefinition>],
        rules: &RuleSet<'_>,
    ) -> Result<(), DeckError> {
        Commander.validate_seat(deck, commanders, rules)
    }

    fn deck_minimum(&self, rules: &RuleSet<'_>) -> usize {
        Commander.deck_minimum(rules)
    }

    fn validate_companion(
        &self,
        companion: &Arc<CardDefinition>,
        deck: &[Arc<CardDefinition>],
        commanders: &[Arc<CardDefinition>],
        rules: &RuleSet<'_>,
    ) -> Result<(), DeckError> {
        Commander.validate_companion(companion, deck, commanders, rules)
    }

    fn mulligan_rule(&self, player_count: usize) -> MulliganRule {
        MulliganRule {
            free_mulligans: DELVE_FREE_MULLIGANS,
            ..Commander.mulligan_rule(player_count)
        }
    }

    fn extra_zones(&self) -> &'static [ExtraZone] {
        Commander.extra_zones()
    }

    fn skips_first_draw(&self, player_count: usize) -> bool {
        Commander.skips_first_draw(player_count)
    }

    fn commander_tax(&self) -> u32 {
        Commander.commander_tax()
    }

    fn commander_damage(&self) -> Option<u32> {
        Commander.commander_damage()
    }

    fn loss_condition(&self, state: &GameState, player: PlayerId) -> Option<LossReason> {
        Commander.loss_condition(state, player)
    }
}

#[cfg(test)]
mod tests {
    //! Goal: a Delves fight is Commander in every value but the free first mulligan, which it has at every number of
    //! seats.
    use rstest::rstest;

    use super::*;

    #[rstest]
    fn a_fight_is_commander_with_a_free_first_mulligan_at_every_size(
        #[values(2, 3, 4, 6)] players: usize,
    ) {
        let (fight, plain) = (
            Delve.mulligan_rule(players),
            Commander.mulligan_rule(players),
        );
        assert_eq!(fight.free_mulligans, 1);
        assert_eq!(fight.hand_size, plain.hand_size);
        assert_eq!(fight.bottom_count(2), 1);
        assert_eq!(
            Delve.skips_first_draw(players),
            Commander.skips_first_draw(players)
        );
    }

    #[test]
    fn every_other_value_is_commanders() {
        assert_eq!(Delve.name(), Commander.name());
        assert_eq!(Delve.starting_life(), Commander.starting_life());
        assert_eq!(Delve.team_life(), Commander.team_life());
        assert_eq!(Delve.extra_zones(), Commander.extra_zones());
        assert_eq!(Delve.commander_tax(), Commander.commander_tax());
        assert_eq!(Delve.commander_damage(), Commander.commander_damage());
        assert_eq!(Delve.max_hand_size(), Commander.max_hand_size());
        assert_eq!(Delve.poison_threshold(), Commander.poison_threshold());
    }
}
