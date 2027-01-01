//! The counters a card enters with only if it enters as a permanent of some kind ("with an additional +1/+1 counter on it if
//! it's a creature"), for a card that enters as a copy: the kind is that of what it copies (CR 614.12a, 707.5).

use mtg_core::ids::ObjectId;

use super::{Item, Origin, Pass, Slot};
use crate::choose::Target;
use crate::counters::CountersChanged;
use crate::events::Event;

impl Pass<'_> {
    /// Judges the counters by kind of the move under way again for `object`, whose entering at `at` the copy follows:
    /// those the card alone would have had go, those of the permanent it copies come.
    pub(super) fn clp_typed_by_copy(&mut self, at: usize, object: ObjectId, applied: &[Origin]) {
        let Some(permanent) = self.r614_becomes(at, object) else {
            return;
        };
        let Some(entry) = self.slots.get(at..=at + 1) else {
            return;
        };
        let mut after = self.state.clone();
        for slot in entry {
            if let Item::One(event) = &slot.item
                && crate::fold::apply_event(&mut after, event).is_err()
            {
                return;
            }
        }
        let on = Target::Object(permanent);
        for (counter, delta, matches) in
            crate::resolve::clp_typed_counters(self.state, &after, permanent)
        {
            let change = CountersChanged { on, counter, delta };
            let proposed = self.slots.iter().position(|slot| {
                matches!(&slot.item, Item::One(Event::CountersChanged(held)) if *held == change)
            });
            match proposed {
                Some(place) if !matches => {
                    self.slots.remove(place);
                }
                None if matches => self.slots.insert(
                    (at + 2).min(self.slots.len()),
                    Slot {
                        item: Item::One(Event::CountersChanged(change)),
                        applied: applied.to_vec(),
                        frozen: false,
                    },
                ),
                _ => {}
            }
        }
    }
}
