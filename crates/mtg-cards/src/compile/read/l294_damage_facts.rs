//! The damage one object dealt this turn to the player of the event (`Amount::DamageDealtByTo`), after an intervening
//! "if": "if it has dealt 10 or more damage to that player this turn"; and the damage dealt to this object by sources of a
//! name (`Amount::DamageToFromSources`): "the amount of damage dealt to this creature this turn by other sources named X".

use super::facts::quantity_texts;
use crate::refs::{Pred, Ref};
use crate::value::{Amount, Cmp};

/// The amount after "equal to" or "where X is", when a row has it.
pub(super) fn said(amount: &Amount) -> Option<String> {
    let Amount::DamageToFromSources { to: Ref::This, by } = amount else {
        return None;
    };
    let sources = match by.0.as_slice() {
        [Pred::Other, Pred::Named(name)] | [Pred::Named(name), Pred::Other] => {
            format!("other sources named {name}")
        }
        [Pred::Named(name)] => format!("sources named {name}"),
        _ => return None,
    };
    Some(format!(
        "the amount of damage dealt to ~ this turn by {sources}"
    ))
}

/// The wordings of the amount compared with the number, or nothing when no row has it.
pub(super) fn texts(left: &Amount, op: Cmp, number: u32) -> Vec<String> {
    let Amount::DamageDealtByTo {
        by: Ref::This,
        to: Ref::Triggering,
    } = left
    else {
        return Vec::new();
    };
    if op != Cmp::Ge || number == 0 {
        return Vec::new();
    }
    quantity_texts(number)
        .into_iter()
        .map(|n| format!("it has dealt {n} or more damage to that player this turn"))
        .collect()
}
