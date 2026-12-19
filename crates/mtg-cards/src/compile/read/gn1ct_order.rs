//! gn1ct: the predicates of a selector in the order its words say them, for a selector written in another order:
//! "artifact creature" for a creature that is an artifact, "Elf cards in your graveyard" for cards you own there. A
//! selector is a conjunction, so the order changes nothing it names.

use mtg_core::card::CardType;

use super::selectors::{Form, phrase_text};
use crate::refs::{Pred, Selector, TargetSpec, ZoneKind};
use crate::value::Amount;

/// The predicates with the creature type after the other card types ("artifact creature"); none when it comes last.
pub(super) fn gn1ct_types_first(preds: &[Pred]) -> Option<Vec<Pred>> {
    let creature = Pred::Type(CardType::Creature);
    let at = preds.iter().position(|pred| *pred == creature)?;
    let last = preds
        .iter()
        .rposition(|pred| matches!(pred, Pred::Type(kind) if *kind != CardType::Creature))?;
    (at < last).then_some(())?;
    let mut preds = preds.to_vec();
    let pred = preds.remove(at);
    preds.insert(last, pred);
    Some(preds)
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

/// The phrase of targeted cards, their zone said before their owner: "target cards from your graveyard".
pub(super) fn gn1ct_targeted_phrase(preds: &[Pred], form: Form) -> Option<String> {
    let zone_first = gn1ct_zone_first(preds);
    phrase_text(
        &Selector(zone_first.unwrap_or_else(|| preds.to_vec())),
        form,
    )
}

/// "one or more target creatures": at least one target and no most, or as many as there are of the kind.
pub(super) fn gn1ct_one_or_more(spec: &TargetSpec, selector: &Selector) -> Option<String> {
    (spec.bounds.fixed_min() == Some(1)).then_some(())?;
    let unbounded = match &spec.bounds.max {
        None => true,
        Some(Amount::Count(all)) => all == selector,
        Some(_) => false,
    };
    unbounded.then_some(())?;
    Some(format!(
        "one or more target {}",
        phrase_text(selector, Form::Targets)?
    ))
}
