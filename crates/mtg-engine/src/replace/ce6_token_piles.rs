//! A merged permanent that is a token with cards among its parts (CR 731.3e): a replacement effect for a *card* put into
//! a zone, which says nothing of tokens ("if a card would be put into an opponent's graveyard"), moves those cards, and
//! the permanent and its tokens go where they were going.

use mtg_cards::ability::Ability;
use mtg_cards::effect::{Effect, Place};
use mtg_cards::refs::Pred;
use mtg_cards::trigger::{ReplaceBy, ReplaceWhen};
use mtg_core::ids::ObjectId;

use super::w5d_instead::Ran;
use super::{Candidate, Item, Origin, Pass, Slot, Source, Unit, slots_of};
use crate::decision::Decision;
use crate::error::EngineError;
use crate::events::Event;
use crate::object::GameObject;
use crate::zones::Zone;

impl Pass<'_> {
    /// Whether the effect of `source` applies to the cards of the token the unit moves, though not to the token.
    pub(super) fn ce6_takes_the_cards(
        &self,
        at: usize,
        source: &Source,
        unit: &Unit,
    ) -> Result<bool, EngineError> {
        let Unit::Move { object, .. } = unit else {
            return Ok(false);
        };
        let pile = self
            .state
            .object(*object)
            .is_some_and(|moving| moving.merged().is_some() && moving.is_token());
        let Ability::Replacement {
            when: ReplaceWhen::ZoneChange { what, from, to },
            by:
                ReplaceBy::MoveTo(_)
                | ReplaceBy::Instead(_)
                | ReplaceBy::IntoLibrary {
                    optional: false, ..
                },
            ..
        } = &*source.ability
        else {
            return Ok(false);
        };
        let nontoken = Pred::Not(Box::new(Pred::Token));
        // "If a nontoken creature would die" speaks of the permanent, which is a token; "if a card would be put into a
        // graveyard" of its cards.
        let of_cards = !(what.0.iter()).any(|pred| matches!(pred, Pred::Type(_) | Pred::AnyOf(_)));
        if !pile || !of_cards || !what.0.contains(&nontoken) {
            return Ok(false);
        }
        let mut what = what.clone();
        what.0.retain(|pred| *pred != nontoken);
        let cards = ReplaceWhen::ZoneChange {
            what,
            from: *from,
            to: *to,
        };
        self.c6_blk_matches(at, source, &cards, unit)
    }

    /// Sends the cards of the merged token `permanent`, on its way from one zone to another, to `instead`.
    pub(super) fn ce6_part_cards(
        &mut self,
        at: usize,
        (permanent, from, to): (ObjectId, Zone, Zone),
        instead: Zone,
        applied: &[Origin],
    ) {
        self.slots[at].applied = applied.to_vec();
        let Some(object) = self.state.object(permanent) else {
            return;
        };
        let cards = crate::merged::ce6_cards_in(object);
        let others: Vec<ObjectId> = crate::merged::cards_apart(object)
            .into_iter()
            .filter(|other| self.parted_in_batch(permanent, *other).is_none())
            .collect();
        // The permanent moves as the object its first part was: with a card there it goes with the cards.
        let first = cards.contains(&permanent);
        let mut at = at;
        for other in others {
            let goes = if cards.contains(&other) { instead } else { to };
            if goes != to || first {
                at += usize::from(self.part(at, (permanent, other, goes), applied));
            }
        }
        if first {
            // The tokens still go where the permanent was going, which is what its triggers see (`ce7_token_dies`).
            for token in crate::merged::ce7_tokens_under(object) {
                at += usize::from(self.part(at, (permanent, token, to), applied));
            }
            self.redirect(at, permanent, from, instead, applied);
        }
    }

    /// Sends the cards of the merged token `permanent` into their owner's library at `place`: on top as they go, put on the
    /// bottom together, or shuffled in once.
    pub(super) fn ce8_cards_into_library(
        &mut self,
        at: usize,
        (permanent, from, to): (ObjectId, Zone, Zone),
        place: Place,
        applied: &[Origin],
    ) {
        let Some(object) = self.state.object(permanent) else {
            return;
        };
        let (owner, cards) = (object.owner(), crate::merged::ce6_cards_in(object));
        let library = Zone::Library(owner);
        self.ce6_part_cards(at, (permanent, from, to), library, applied);
        // The cards are objects of their own once the permanent has left.
        let last = self.slots.iter().rposition(|slot| {
            matches!(&slot.item, Item::One(
                Event::ZoneChanged { object, .. } | Event::CardParted { permanent: object, .. }
            ) if *object == permanent)
        });
        let follow = match place {
            Place::Bottom => Event::LibraryBottomed {
                player: owner,
                cards,
                random: false,
            },
            Place::Shuffled => Event::LibraryShuffled {
                player: owner,
                order: Vec::new(),
            },
            Place::Top | Place::Below(_) => return,
        };
        let slot = Slot {
            item: Item::One(follow),
            applied: Vec::new(),
            frozen: true,
        };
        self.slots
            .insert(last.map_or(self.slots.len(), |at| at + 1), slot);
    }

    /// Runs `effects` for the cards of the merged token the unit moves: they go where the effects send the permanent, what else
    /// the effects do happens to them, and the token goes where it was going.
    pub(super) fn ce7_cards_instead(
        &mut self,
        at: usize,
        candidate: &Candidate,
        effects: &[Effect],
        unit: &Unit,
        applied: &[Origin],
    ) -> Option<Decision> {
        let Unit::Move {
            object, from, to, ..
        } = *unit
        else {
            return None;
        };
        let events = match self.w5d_run(at, candidate, effects, unit) {
            Ran::Events(events) => events,
            Ran::Ask(decision) => return Some(decision),
            Ran::Kept => Vec::new(),
        };
        let sent = |event: &Event| match event {
            Event::ZoneChanged {
                object: moved, to, ..
            } if *moved == object => Some(*to),
            _ => None,
        };
        let Some(instead) = events.iter().find_map(sent) else {
            self.slots[at].applied = applied.to_vec();
            return None;
        };
        self.end_once_shield(candidate);
        self.ce6_part_cards(at, (object, from, to), instead, applied);
        let cards = self
            .state
            .object(object)
            .map_or_else(Vec::new, crate::merged::ce6_cards_in);
        let rest: Vec<Event> = events
            .into_iter()
            .filter(|event| sent(event).is_none())
            // The token has none of the counters the cards get.
            .filter(|event| {
                !matches!(event, Event::CountersChanged(change)
                    if change.on.object().is_some_and(|on| on.id == object && !cards.contains(&object)))
            })
            .collect();
        let after = self
            .slots
            .iter()
            .position(|slot| matches!(&slot.item, Item::One(event) if sent(event).is_some()))
            .map_or(self.slots.len(), |moved| moved + 1);
        let slots: Vec<_> = slots_of(rest)
            .into_iter()
            .map(|mut slot| {
                slot.applied = applied.to_vec();
                slot
            })
            .collect();
        self.slots.splice(after..after, slots);
        None
    }

    /// The zone of `kind` for the owner of `object`.
    pub(super) fn ce6_zone_for(object: &GameObject, kind: mtg_cards::refs::ZoneKind) -> Zone {
        use mtg_cards::refs::ZoneKind;
        match kind {
            ZoneKind::Exile => Zone::Exile,
            ZoneKind::Hand => Zone::Hand(object.owner()),
            ZoneKind::Command => Zone::Command(object.owner()),
            _ => Zone::Graveyard(object.owner()),
        }
    }
}
