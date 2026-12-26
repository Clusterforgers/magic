//! A permanent that would enter and turns out not to: an Aura that is a copy with nothing it can enchant (CR 303.4g), and
//! a copy of something that can't enter the battlefield (CR 608.3e, 614.12). A spell goes from the stack to its owner's
//! graveyard, a token is not created, and any other card stays where it is.

use mtg_core::ids::ObjectId;

use super::{Item, Pass, Slot, entering};
use crate::choose::Target;
use crate::events::{Event, ZoneCause};
use crate::object::GameObject;
use crate::prohibit::{Doing, forbidden};
use crate::zones::Zone;

impl Pass<'_> {
    /// Keeps out each copy that a rule forbids to enter as what it would be. Whether a spell now goes to a graveyard, an
    /// event the replacement effects have still to see.
    pub(super) fn ce6_forbidden_copies(&mut self) -> bool {
        if !crate::prohibit::ce6_bars_entering(self.state) {
            return false;
        }
        let copies: Vec<ObjectId> = self
            .slots
            .iter()
            .filter_map(|slot| match &slot.item {
                Item::One(Event::BecameCopy(copy)) => Some(copy.object),
                _ => None,
            })
            .collect();
        let mut moved = false;
        for object in copies {
            let banned = self
                .mp6_as_entered(object)
                .is_some_and(|after| forbidden(&after, Doing::EnterBattlefield { object }));
            moved |= banned && self.ce6_keep_out(object);
        }
        moved
    }

    /// Takes the entry of `object` out of the batch with all that says how it would have entered. A spell is put into its
    /// owner's graveyard instead: true then.
    pub(super) fn ce6_keep_out(&mut self, object: ObjectId) -> bool {
        let Some(at) = self.slots.iter().position(|slot| {
            matches!(&slot.item, Item::One(event)
                if entering(self.state, event).is_some_and(|(entered, _)| entered == object))
        }) else {
            return false;
        };
        let spell = self
            .state
            .object(object)
            .filter(|card| card.zone() == Zone::Stack)
            .map(GameObject::owner);
        match spell {
            Some(owner) => {
                self.slots[at] = Slot::new(Item::One(Event::ZoneChanged {
                    object,
                    from: Zone::Stack,
                    to: Zone::Graveyard(owner),
                    cause: ZoneCause::Moved,
                }));
                // The spell has resolved all the same, and the active player receives priority (CR 117.3b).
                let active = self.state.turn_order_from(self.state.turn().active());
                if let Some(player) = active.first() {
                    let priority = Event::PriorityGranted { player: *player };
                    self.slots.insert(at + 1, Slot::new(Item::One(priority)));
                }
            }
            None => {
                self.slots.remove(at);
            }
        }
        self.slots.retain(|slot| match &slot.item {
            Item::One(
                Event::Entered { object: o, .. }
                | Event::Transformed { object: o, .. }
                | Event::Attached { object: o, .. }
                | Event::AttachedToPlayer { object: o, .. },
            ) => *o != object,
            Item::One(Event::BecameCopy(copy)) => copy.object != object,
            Item::One(Event::CountersChanged(counters)) => {
                !matches!(counters.on, Target::Object(on) if on.id == object)
            }
            _ => true,
        });
        spell.is_some()
    }
}
