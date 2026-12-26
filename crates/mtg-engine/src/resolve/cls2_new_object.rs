//! Whether a triggered ability finds its own card after a zone change (CR 400.7). It does when the event it triggered on
//! was that move (400.7e), when it is of an Aura whose enchanted permanent left by that event (400.7f), or when an
//! earlier step of the same resolution moved it (400.7j). A card that left for another reason is a new object: a Saga
//! destroyed in response to its last chapter does not come back.

use super::value::Scope;
use crate::abilities::R111CauseEvent;
use crate::choose::Target;
use crate::object::{GameObject, ObjectKind, ObjectRef};
use crate::zones::Zone;

/// The bound name a delayed trigger keeps its source under when the ability that set it up had found the card again.
pub(crate) const CLS2_FOUND: &str = "?found";

impl<'a> Scope<'a> {
    /// The card `named`, the source of this triggered ability, became by the one move the ability may follow it through.
    /// None when it is where it was, moved for another reason, moved again or lies in a hidden zone.
    pub(crate) fn cls2_found_again(&self, named: ObjectRef) -> Option<&'a GameObject> {
        let now = self.state.object(named.id).filter(|now| {
            now.counter() == named.counter + 1
                && now.kind() != ObjectKind::Ability
                && matches!(now.zone(), Zone::Graveyard(_) | Zone::Exile)
        })?;
        let kept = self
            .bindings
            .get(CLS2_FOUND)
            .is_some_and(|kept| kept.contains(&Target::Object(named)));
        let moved_here = self.departed.iter().any(|shot| shot.reference() == named);
        (kept || moved_here || self.moved_by_event(named, now)).then_some(now)
    }

    /// Whether the event the ability triggered on moved its source where it lies now, or took what the Aura enchanted.
    fn moved_by_event(&self, named: ObjectRef, now: &GameObject) -> bool {
        let Some(cause) = self.cause else {
            return false;
        };
        let Some(R111CauseEvent::Moved { object, to }) = cause.event else {
            return false;
        };
        if object == named.id {
            return to == now.zone();
        }
        let card = now.card();
        let aura = (card.subtypes.iter())
            .chain(card.faces.iter().flat_map(|face| &face.subtypes))
            .any(|subtype| subtype.0 == "Aura");
        aura && to != Zone::Battlefield
            && cause.snapshots.iter().any(|shot| {
                shot.id == object
                    && shot.zone == Zone::Battlefield
                    && shot.attachments.contains(&named.id)
            })
    }
}
