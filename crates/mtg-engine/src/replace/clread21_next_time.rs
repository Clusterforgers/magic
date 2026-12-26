//! "The next time damage would be dealt ..." (CR 615.7, 614.9) is all the damage dealt at that time: a shield that names
//! a source covers every recipient of that source's damage in the batch, one that names none the damage of all sources.

use mtg_cards::trigger::ReplaceBy;
use mtg_core::ids::{EffectId, ObjectId};

use super::Pass;
use crate::rules::DamageShield;

impl Pass<'_> {
    /// Whether the one time the shield covers has passed for damage of this source: never before it is first used, and
    /// always after it for a shield over an amount or with other steps instead of the damage.
    pub(super) fn clread21_time_over(
        &self,
        id: EffectId,
        shield: &DamageShield,
        source: ObjectId,
    ) -> bool {
        if !shield.once || !self.spent.contains(&id) {
            return false;
        }
        if shield.left.is_some() || matches!(shield.instead, Some(ReplaceBy::Instead(_))) {
            return true;
        }
        let any_source = shield.source.0.is_empty() && shield.from.is_none();
        !any_source && self.next_source.get(&id) != Some(&source)
    }
}
