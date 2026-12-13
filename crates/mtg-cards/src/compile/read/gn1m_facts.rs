//! Activation conditions (gn1m): "this card is suspended", which also places the ability in exile, and "you control three
//! or more lands with the same name". Read from the wording and written back the same way; the counted conditions of
//! `gn1ja_counts` word the rest.

use super::facts::{quantity, quantity_texts};
use super::tokens::Reader;
use crate::refs::{Pred, Ref, Selector, ZoneKind};
use crate::value::{Amount, Cmp, Condition, StatKind};
use mtg_core::card::CardType;

/// The card itself, suspended in exile (CR 702.62b).
fn while_suspended() -> Condition {
    Condition::Compare {
        left: Amount::Count(Selector(vec![
            Pred::This,
            Pred::Suspended,
            Pred::In(ZoneKind::Exile),
        ])),
        op: Cmp::Ge,
        right: Amount::Fixed(1),
    }
}

/// The most lands the controller controls that share one name.
fn lands_named_alike() -> Amount {
    Amount::MostCommon {
        of: Selector(vec![
            Pred::Type(CardType::Land),
            Pred::ControlledBy(Ref::You),
        ]),
        stat: StatKind::Name,
    }
}

/// Whether the condition is, or holds as one part, that the card itself is suspended.
pub(super) fn gn1m_while_suspended(condition: &Condition) -> bool {
    match condition {
        Condition::All(all) => all.iter().any(gn1m_while_suspended),
        one => *one == while_suspended(),
    }
}

/// Reads one of the conditions.
pub(super) fn gn1m_read(r: &mut Reader<'_>) -> Option<Condition> {
    r.attempt(suspended).or_else(|| r.attempt(same_name))
}

/// "~ is suspended".
fn suspended(r: &mut Reader<'_>) -> Option<Condition> {
    r.source().then_some(())?;
    r.need("is suspended")?;
    Some(while_suspended())
}

/// "you control three or more lands with the same name".
fn same_name(r: &mut Reader<'_>) -> Option<Condition> {
    r.need("you control")?;
    let number = quantity(r).filter(|number| *number > 1)?;
    r.need("or more lands with the same name")?;
    Some(Condition::Compare {
        left: lands_named_alike(),
        op: Cmp::Ge,
        right: Amount::Fixed(i32::try_from(number).ok()?),
    })
}

/// The words of a condition `gn1m_read` reads; none for another condition.
pub(super) fn gn1m_texts(condition: &Condition) -> Vec<String> {
    if *condition == while_suspended() {
        return vec!["~ is suspended".to_owned()];
    }
    match condition {
        Condition::Compare {
            left,
            op: Cmp::Ge,
            right: Amount::Fixed(number @ 2..),
        } if *left == lands_named_alike() => u32::try_from(*number).map_or_default(|number| {
            quantity_texts(number)
                .into_iter()
                .map(|n| format!("you control {n} or more lands with the same name"))
                .collect()
        }),
        _ => Vec::new(),
    }
}
