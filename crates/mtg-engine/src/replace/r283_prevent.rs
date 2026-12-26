//! `ReplaceBy::PreventCountedAnd` (CR 615): a shield prevents up to what it has left of its counted total and runs its
//! effects with the damage it prevented from the event as the event's amount ("prevent the next 3 damage ... You gain
//! life equal to the damage prevented this way", "for each 1 damage prevented this way, put a +1/+1 counter on that
//! creature", "if damage is prevented this way, ~ deals that much damage to any target").

use mtg_cards::effect::Effect;
use mtg_cards::trigger::ReplaceBy;

use super::{Candidate, Item, Origin, Pass};
use crate::events::Event;
use crate::rules::Rule;

impl Pass<'_> {
    /// The targets and names the shield behind the candidate fixed as it began; none for any other replacement.
    pub(super) fn r370_shield_bound(
        &self,
        candidate: &Candidate,
    ) -> Vec<(String, Vec<crate::choose::Target>)> {
        let Origin::Shield(id) = candidate.origin else {
            return Vec::new();
        };
        self.shields
            .iter()
            .find(|effect| effect.id == id)
            .and_then(|effect| match &effect.rule {
                Rule::PreventDamage(shield) => Some(shield.bound.clone()),
                Rule::Replaces { bound, .. } => Some(bound.clone()),
                _ => None,
            })
            .unwrap_or_default()
    }

    /// Prevents up to `most` of the damage at `at`; the effects follow once the batch is through (`follow_prevention`),
    /// read with the damage prevented.
    pub(super) fn r283_prevent_counted_and(
        &mut self,
        at: usize,
        candidate: &Candidate,
        most: u32,
        effects: &[Effect],
        applied: Vec<Origin>,
    ) {
        if let Item::One(Event::DamageDealt { amount, .. }) = &self.slots[at].item {
            let prevented = most.min(*amount);
            if prevented > 0 {
                self.note_prevented(at, candidate, effects, prevented, &applied);
            }
        }
        self.prevent(at, candidate, &ReplaceBy::PreventUpTo(most), applied);
    }
}
