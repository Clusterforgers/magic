//! gn1ct: the creatures of a block as a change of power and toughness counts them: "for each creature blocking it",
//! "for each creature it's blocking", "for each creature blocking it beyond the first".

use mtg_core::card::CardType;

use crate::refs::{Pred, Ref, ZoneKind};
use crate::value::Amount;

/// The words after "for each" of a count of the creatures blocking the card or the creature of the event, or of those
/// it blocks, beside the first one or not.
pub(super) fn gn1ct_each_text(counted: &Amount) -> Option<String> {
    let (selector, beyond) = match counted {
        Amount::Count(selector) => (selector, ""),
        Amount::Sum(parts) => match parts.as_slice() {
            [Amount::Count(selector), Amount::Fixed(-1)] => (selector, " beyond the first"),
            _ => return None,
        },
        _ => return None,
    };
    let [Pred::Type(CardType::Creature), block] = selector.0.as_slice() else {
        return None;
    };
    let words = match block {
        Pred::Blocks(Ref::This | Ref::Triggering) => "creature blocking it",
        Pred::BlockedBy(Ref::This | Ref::Triggering) => "creature it's blocking",
        _ => return None,
    };
    Some(format!("{words}{beyond}"))
}

/// The predicates with the zone of a card moved before its owner, as the words say them ("Elf cards in your
/// graveyard"); none when no owner comes before a zone.
pub(super) fn gn1ct_zone_first(preds: &[Pred]) -> Option<Vec<Pred>> {
    let owner = preds
        .iter()
        .position(|pred| matches!(pred, Pred::OwnedBy(_)))?;
    let zone = preds.iter().position(|pred| {
        matches!(
            pred,
            Pred::In(ZoneKind::Graveyard | ZoneKind::Hand | ZoneKind::Exile)
        )
    })?;
    (owner < zone).then_some(())?;
    let mut preds = preds.to_vec();
    let pred = preds.remove(zone);
    preds.insert(owner, pred);
    Some(preds)
}
