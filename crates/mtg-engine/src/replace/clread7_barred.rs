//! "If a creature would enter and it wasn't cast, exile it instead" (`ReplaceWhen::ZoneChange` to the battlefield with
//! `ReplaceBy::MoveTo`): the card is moved to that zone and never enters. A token goes there and ceases to exist
//! (CR 111.7), so it is not made.

use mtg_cards::refs::{Selector, ZoneKind};
use mtg_cards::trigger::ReplaceWhen;
use mtg_core::ids::ObjectId;

use super::{Item, Origin, Pass, zone_kind};
use crate::error::EngineError;
use crate::events::Event;
use crate::resolve::Scope;
use crate::zones::Zone;

/// The objects this replacement keeps off the battlefield, and the zone it names as the one they leave.
pub(super) fn barred(when: &ReplaceWhen) -> Option<(&Selector, Option<ZoneKind>)> {
    match when {
        ReplaceWhen::ZoneChange {
            what,
            from,
            to: Some(ZoneKind::Battlefield),
        } => Some((what, *from)),
        _ => None,
    }
}

impl Pass<'_> {
    /// Whether `object`, which would enter, is one the replacement keeps off the battlefield.
    pub(super) fn bars_entering(
        &self,
        scope: &Scope<'_>,
        when: &ReplaceWhen,
        object: ObjectId,
    ) -> Result<bool, EngineError> {
        let Some((what, from)) = barred(when) else {
            return Ok(false);
        };
        let Some(reference) = self.reference(object) else {
            return Ok(false);
        };
        let leaves = |kind| {
            !self.r109_is_entering_token(object)
                && self
                    .state
                    .object(object)
                    .is_some_and(|card| zone_kind(card.zone()) == kind)
        };
        Ok(from.is_none_or(leaves) && scope.selects(what, reference)?)
    }

    /// Moves `object` to `destination` instead of onto the battlefield, together with the event of its entering.
    pub(super) fn bar_entering(
        &mut self,
        at: usize,
        object: ObjectId,
        destination: Zone,
        applied: &[Origin],
    ) {
        if self.r109_is_entering_token(object) {
            self.slots.remove(at);
            return;
        }
        let Some(from) = self
            .state
            .object(object)
            .map(crate::object::GameObject::zone)
        else {
            return;
        };
        if let Item::One(event @ Event::LandPlayed { .. }) = &mut self.slots[at].item {
            *event = Event::ZoneChanged {
                object,
                from,
                to: Zone::Battlefield,
                cause: crate::events::ZoneCause::Moved,
            };
        }
        self.redirect(at, object, from, destination, applied);
        self.drop_stray_entered(object);
    }
}
