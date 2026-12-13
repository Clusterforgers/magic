//! Parts of the cost of an activated ability (r2e): "Discard this card" (the ability works from the hand), "Exile the top
//! card of your graveyard", "Exile the top creature card of your graveyard" and life paid for each of a count ("Pay 3
//! life for each velocity counter on this enchantment"). Read before the other worded parts and written back the same
//! way.

use super::amounts::{for_each, for_each_text};
use super::tokens::Reader;
use crate::cost::{Cost, CostItem};
use crate::refs::{Pred, Selector, ZoneKind};
use crate::value::{Amount, Condition};

/// One card from the top of the controller's graveyard.
fn top_of_graveyard(top: Pred) -> CostItem {
    CostItem::ExileFromGraveyard {
        filter: Selector(vec![top]),
        count: Amount::one(),
        any_player: false,
    }
}

/// Reads one of the parts.
pub(super) fn r2e_item(r: &mut Reader<'_>) -> Option<CostItem> {
    r.attempt(discard_self)
        .or_else(|| r.attempt(exile_top))
        .or_else(|| r.attempt(life_for_each))
}

/// "Discard this card".
fn discard_self(r: &mut Reader<'_>) -> Option<CostItem> {
    r.need("discard")?;
    r.source().then_some(CostItem::DiscardSelf)
}

/// "Exile the top card of your graveyard", "Exile the top creature card of your graveyard".
fn exile_top(r: &mut Reader<'_>) -> Option<CostItem> {
    r.need("exile the top")?;
    let top = if r.word("creature") {
        Pred::TopCreatureOfGraveyard
    } else {
        Pred::TopOfGraveyard
    };
    r.need("card of your graveyard")?;
    Some(top_of_graveyard(top))
}

/// "Pay 3 life for each velocity counter on ~".
fn life_for_each(r: &mut Reader<'_>) -> Option<CostItem> {
    r.need("pay")?;
    let by = i32::try_from(r.number()?).ok().filter(|by| *by > 0)?;
    r.need("life")?;
    let of = for_each(r)?;
    Some(CostItem::PayLife(Amount::Times {
        by,
        of: Box::new(of),
    }))
}

/// The words of a part this module reads; `None` for another part.
pub(super) fn r2e_item_text(item: &CostItem) -> Option<String> {
    match item {
        // Said "this card" (as the Oracle text of a hand ability does), not as the card's name, which the ability view
        // would put in place of `~`.
        CostItem::DiscardSelf => Some("Discard this card".to_owned()),
        CostItem::ExileFromGraveyard {
            filter,
            count,
            any_player: false,
        } if count.is_one() => match filter.0.as_slice() {
            [Pred::TopOfGraveyard] => Some("Exile the top card of your graveyard".to_owned()),
            [Pred::TopCreatureOfGraveyard] => {
                Some("Exile the top creature card of your graveyard".to_owned())
            }
            _ => None,
        },
        CostItem::PayLife(Amount::Times { by, of }) if *by > 0 => {
            Some(format!("Pay {by} life for each {}", for_each_text(of)?))
        }
        _ => None,
    }
}

/// The zone an activated ability works from that its cost or condition implies: the hand for one that discards the card
/// itself, exile for one activated only while the card is suspended; `None` when nothing implies one.
pub(super) fn r2e_from(cost: &Cost, condition: Option<&Condition>) -> Option<ZoneKind> {
    if cost.0.contains(&CostItem::DiscardSelf) {
        return Some(ZoneKind::Hand);
    }
    condition
        .is_some_and(super::gn1m_facts::gn1m_while_suspended)
        .then_some(ZoneKind::Exile)
}
