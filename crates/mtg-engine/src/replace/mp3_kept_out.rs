//! What a batch says of a permanent that a replacement kept off the battlefield (CR 614.6): the counters it would have
//! entered with, its host and its face go with the arrival.

use mtg_core::ids::ObjectId;

use super::{Item, Pass};
use crate::choose::Target;
use crate::events::Event;

impl Pass<'_> {
    /// Drops the events about `object` as the permanent it no longer becomes.
    pub(super) fn mp3_without_arrival(&mut self, object: ObjectId) {
        self.slots.retain(|slot| {
            !matches!(&slot.item, Item::One(
                Event::Transformed { object: named, .. }
                | Event::Flipped { object: named }
                | Event::Attached { object: named, .. }
                | Event::AttachedToPlayer { object: named, .. },
            ) if *named == object)
                && !matches!(&slot.item, Item::One(Event::CountersChanged(changed))
                    if matches!(changed.on, Target::Object(on) if on.id == object))
        });
    }
}
