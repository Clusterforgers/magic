//! A merged permanent that is a token with cards among its parts (CR 731.3e): a replacement effect for a *card* put into
//! a zone, which says nothing of tokens ("if a card would be put into an opponent's graveyard"), moves those cards, and
//! the permanent and its tokens go where they were going.

use mtg_cards::ability::Ability;
use mtg_cards::refs::Pred;
use mtg_cards::trigger::{ReplaceBy, ReplaceWhen};
use mtg_core::ids::ObjectId;

use super::{Origin, Pass, Source, Unit};
use crate::error::EngineError;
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
            by: ReplaceBy::MoveTo(_),
            ..
        } = &*source.ability
        else {
            return Ok(false);
        };
        let nontoken = Pred::Not(Box::new(Pred::Token));
        if !pile || !what.0.contains(&nontoken) {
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
            self.redirect(at, permanent, from, instead, applied);
        }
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
