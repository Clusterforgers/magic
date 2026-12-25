//! gn1ct: the creatures of a block as a change of power and toughness counts them: "for each creature blocking it",
//! "for each creature it's blocking", "for each creature blocking it beyond the first".

use mtg_core::card::CardType;

use crate::refs::{Pred, Ref, Selector};
use crate::value::{Amount, Cmp, Condition};

/// The selector of a count "beyond the first": one less than the count, and nothing once no creature is left to count
/// (a blocker that is gone by the time the ability resolves gives no bonus).
fn clread24_beyond_the_first(counted: &Amount) -> Option<&Selector> {
    let Amount::When {
        condition,
        then,
        otherwise,
    } = counted
    else {
        return None;
    };
    let (Condition::Compare { left, op, right }, Amount::Sum(parts)) = (&**condition, &**then)
    else {
        return None;
    };
    let [Amount::Count(selector), Amount::Fixed(-1)] = parts.as_slice() else {
        return None;
    };
    let guarded = matches!(left, Amount::Count(asked) if asked == selector)
        && *op == Cmp::Ge
        && *right == Amount::Fixed(1)
        && **otherwise == Amount::Fixed(0);
    guarded.then_some(selector)
}

/// The words after "for each" of a count of the creatures blocking the card or the creature of the event, or of those
/// it blocks, beside the first one or not.
pub(super) fn gn1ct_each_text(counted: &Amount) -> Option<String> {
    let (selector, beyond) = match counted {
        Amount::Count(selector) => (selector, ""),
        _ => (clread24_beyond_the_first(counted)?, " beyond the first"),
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
