//! "If a creature would enter and it wasn't cast, exile it instead" (`ReplaceWhen::ZoneChange` to the battlefield with
//! `ReplaceBy::MoveTo`): the card is moved to that zone and never enters. A token goes there and ceases to exist
//! (CR 111.7), so it is not made.

use mtg_cards::refs::{Pred, Selector, ZoneKind};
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

/// The tests of `what` that `keep` keeps.
fn picked(what: &Selector, keep: impl Fn(&Pred) -> bool) -> Selector {
    Selector(what.0.iter().filter(|pred| keep(pred)).cloned().collect())
}

/// Whether a test asks how the object came to enter, or whether it is a token.
fn is_cast(pred: &Pred) -> bool {
    match pred {
        Pred::Not(inner) => is_cast(inner),
        Pred::WasCast { .. } | Pred::Token => true,
        _ => false,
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
        if !from.is_none_or(leaves) {
            return Ok(false);
        }
        let cast = scope.selects(&picked(what, is_cast), reference)?;
        // What it is, is judged as the permanent it becomes (CR 614.12): a manifested land is a creature, a God without
        // devotion is none. How it got there is known only of the card as it lies.
        let judged = self.mp6_as_entered(object);
        let Some((after, entered)) = (judged.as_ref())
            .and_then(|after| after.object(object).map(|card| (after, card.reference())))
        else {
            return Ok(cast && scope.selects(what, reference)?);
        };
        let scope = &Scope {
            state: after,
            ..scope.clone()
        };
        Ok(cast && scope.selects(&picked(what, |pred| !is_cast(pred)), entered)?)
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
