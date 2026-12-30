//! A card that lies face down in exile has no characteristics (CR 406.3a), so a count of instant cards you own in exile
//! passes over a foretold one (rulings of Sailors' Bane), while a count of every card you own in exile has it. A choice
//! among the land cards a player owns in exile passes over it too (Oblivion Sower); a pile an effect made itself, named
//! by what exiled it, is known to that effect and stays whole.

use std::borrow::Cow;

use mtg_cards::refs::{Pred, Selector, ZoneKind};

use super::{ResolveError, Scope};
use crate::object::{GameObject, ObjectRef};
use crate::zones::Zone;

/// Whether the card lies face down in exile.
pub(super) fn hidden(card: &GameObject) -> bool {
    card.zone() == Zone::Exile && card.face_down().is_some()
}

/// Whether the selector finds cards in exile by what they are, and not as the ones an effect named or exiled itself.
pub(super) fn rul6_by_characteristics(of: &Selector) -> bool {
    of.0.contains(&Pred::In(ZoneKind::Exile))
        && !of
            .0
            .iter()
            .any(|pred| matches!(pred, Pred::Is(_) | Pred::ExiledWith(_) | Pred::This))
}

impl Scope<'_> {
    /// Drops from `found` the cards face down in exile that `of` selects by characteristics they do not have there.
    pub(super) fn ce6_keep_hidden_apart(
        &self,
        of: &Selector,
        found: &mut Vec<ObjectRef>,
    ) -> Result<(), ResolveError> {
        let mut kept = Vec::with_capacity(found.len());
        for named in found.drain(..) {
            if !self.ce6_hidden(named) || self.ce6_selects_hidden(of, named)? {
                kept.push(named);
            }
        }
        *found = kept;
        Ok(())
    }

    /// The objects `of` measures by a characteristic: none that lies face down in exile, which has no mana value either.
    pub(super) fn ce6_measured_openly(
        &self,
        of: &Selector,
    ) -> Result<Vec<ObjectRef>, ResolveError> {
        let mut found = self.measured(of)?;
        found.retain(|named| !self.ce6_hidden(*named));
        Ok(found)
    }

    /// Whether the object named lies face down in exile now.
    pub(super) fn ce6_hidden(&self, named: ObjectRef) -> bool {
        self.state
            .object(named.id)
            .is_some_and(|card| card.counter() == named.counter && hidden(card))
    }

    /// Whether `of` selects the card as one without characteristics.
    fn ce6_selects_hidden(&self, of: &Selector, named: ObjectRef) -> Result<bool, ResolveError> {
        let Some(mut seen) = self.seen(named) else {
            return Ok(false);
        };
        let mut blank = seen.chars.clone().into_owned();
        blank.types = mtg_core::card::CardTypes::default();
        blank.colors = mtg_core::color::ColorSet::default();
        blank.power = None;
        blank.toughness = None;
        seen.chars = Cow::Owned(blank);
        for pred in &of.0 {
            if !self.pred(pred, named, &seen)? {
                return Ok(false);
            }
        }
        Ok(true)
    }
}
