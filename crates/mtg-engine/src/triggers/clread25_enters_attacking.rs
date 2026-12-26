//! "Whenever a creature enters attacking": a creature an effect puts onto the battlefield attacking joins the attack in the
//! step after its move (`Effect::JoinAttack`), so a trigger that asks for an attacking creature that enters is judged as it
//! joins (CR 508.4).

use mtg_cards::refs::{Pred, Selector};
use mtg_core::ids::ObjectId;

use crate::events::Event;
use crate::zones::Zone;

/// Whether the group is of attacking creatures.
pub(super) fn asks(what: &Selector) -> bool {
    what.0.contains(&Pred::Attacking)
}

/// Whether the object entered the battlefield in this batch.
pub(super) fn entered(events: &[Event], object: ObjectId) -> bool {
    events.iter().any(|event| match event {
        Event::ZoneChanged {
            object: moved,
            to: Zone::Battlefield,
            ..
        } => *moved == object,
        Event::TokenCreated(token) => token.object == object,
        _ => false,
    })
}
