//! Announcing what a priority offer leaves out: the offer and the announcement judge the same costs and targets, and a walk
//! over the cards sees that they agree (`docs/testing.md`, Card walks).

use crate::abilities::AbilityRef;
use crate::announce::{Pending, What};
use crate::decision::{DecisionKind, PriorityAction, Unplayable};
use crate::error::{EngineError, IllegalAnswer};
use crate::events::Event;
use crate::priority::abilities_left_out;

use super::Engine;

/// An ability a priority offer leaves out, with the reason the offer has for it; `None` where it is not even named as one
/// that waits.
pub type LeftOut = (AbilityRef, Option<Unplayable>);

impl Engine {
    /// The activated and loyalty abilities of the battlefield that the player who holds priority may use as far as who
    /// controls, owns or gave them goes, and that the offer leaves out. Mana abilities are none of them, and neither is
    /// one that works from another zone.
    pub fn left_out(&self) -> Vec<LeftOut> {
        match &self.decision {
            Some(decision) if matches!(decision.kind, DecisionKind::Priority(_)) => {
                abilities_left_out(&self.state, decision.player)
            }
            _ => Vec::new(),
        }
    }

    /// Begins the cast or the activation `action` of the player who holds priority whether or not it is offered. The
    /// announcement judges its modes, targets and costs as it does an offered one; times, conditions and prohibitions are
    /// the offer's alone. One that cannot be made ends with no event and the same player at priority.
    pub fn announce_anyway(&mut self, action: &PriorityAction) -> Result<Vec<Event>, EngineError> {
        let player = self
            .decision
            .as_ref()
            .filter(|decision| matches!(decision.kind, DecisionKind::Priority(_)))
            .map(|decision| decision.player)
            .ok_or(EngineError::NoDecision)?;
        let what = match action {
            PriorityAction::CastSpell(card) => What::Spell(*card),
            PriorityAction::Activate(ability) => What::Ability(*ability),
            _ => return Err(IllegalAnswer::NotOffered("announcement").into()),
        };
        let checkpoint = self.checkpoint();
        self.pending = Some(Pending::new(player, what));
        let result = self.advance();
        self.finish(checkpoint, result)
    }
}
