//! A cost paid rather than the mana cost whose amount is about a card the effect named: "You may cast that card by paying
//! an amount of {E} equal to its mana value" (CR 118.9). Only the resolution knows the name, so the amount is counted
//! before the cast is offered; an amount about the card itself (`This`) is counted by the announcement.

use mtg_cards::cost::Cost;
use mtg_cards::value::Amount;

use super::reflexive::names_bound;
use crate::resolve::{Cx, ResolveError};

/// `cost` with each amount that reads a name of this resolution counted now; an amount below 0 is 0 (CR 107.1b).
pub(super) fn counted_names(cx: &Cx<'_>, cost: &Cost) -> Result<Cost, ResolveError> {
    let mut counted = cost.clone();
    for item in &mut counted.0 {
        let Some(amount) = item.amount_mut() else {
            continue;
        };
        if !serde_json::to_value(&*amount).is_ok_and(|value| names_bound(&value)) {
            continue;
        }
        let number = cx.scope.amount(amount)?.clamp(0, i64::from(i32::MAX));
        *amount = Amount::Fixed(i32::try_from(number).unwrap_or(i32::MAX));
    }
    Ok(counted)
}
