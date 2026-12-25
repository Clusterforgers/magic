//! An optional redirection (`ReplaceBy::Redirect { optional: true }`, CR 614.9): "if damage would be dealt to any
//! creature, you may have that damage dealt to you instead". The shield's controller is asked at each damage event; a
//! no is remembered for the event, which is then dealt as it was.

use super::{Asked, Candidate, Item, Pass};
use crate::choose::{Choice, YesNoOptions};
use crate::combat::DamageTarget;
use crate::decision::{Decision, DecisionKind};
use crate::error::EngineError;
use crate::events::Event;

impl Pass<'_> {
    /// Whether the controller of the shield takes the damage at `at` elsewhere: asked yes or no.
    pub(super) fn clread19_redirect_wanted(
        &mut self,
        at: usize,
        candidate: &Candidate,
    ) -> Result<Asked<bool>, EngineError> {
        let player = candidate.controller;
        match self.answer() {
            None => {
                let (amount, dealt) = match &self.slots[at].item {
                    Item::One(Event::DamageDealt { amount, target, .. }) => {
                        (*amount, Some(*target))
                    }
                    _ => (0, None),
                };
                let name = match dealt {
                    Some(DamageTarget::Object(id)) => self
                        .state
                        .object(id)
                        .map(|object| object.card().name.as_str()),
                    _ => None,
                }
                .unwrap_or("the player");
                Ok(Asked::Ask(Decision {
                    player,
                    kind: DecisionKind::YesNo(YesNoOptions::new(
                        candidate.object.id,
                        format!("Redirect the {amount} damage that would be dealt to {name}?"),
                    )),
                }))
            }
            Some((who, Choice::YesNo(yes))) if *who == player => {
                let yes = *yes;
                if !yes {
                    self.slots[at].applied.push(candidate.origin);
                }
                Ok(Asked::Got(yes))
            }
            Some(other) => Err(Self::invalid(format!(
                "{other:?} is no answer to the redirection question of {player:?}"
            ))),
        }
    }
}
