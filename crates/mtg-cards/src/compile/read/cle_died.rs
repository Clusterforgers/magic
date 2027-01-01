//! "For each creature that died this way" (CR 700.4): what the resolving effect destroyed and put into a graveyard.

use mtg_core::card::CardType;

use super::selectors::{Form, phrase_text};
use crate::refs::{Pred, Selector};

/// What `w2c_counts` reads of an `Amount::CleDied`, written back: a kind, never whose it was or where it is.
/// Only what may be a creature or a planeswalker dies (CR 700.4): a Mountain is "put into a graveyard".
pub(super) fn cle_died_text(of: &Selector, form: Form) -> Option<String> {
    let dies = |pred: &Pred| match pred {
        Pred::Type(kind) => matches!(kind, CardType::Creature | CardType::Planeswalker),
        Pred::AnyOf(kinds) => kinds.iter().all(|pred| {
            matches!(
                pred,
                Pred::Type(CardType::Creature | CardType::Planeswalker)
            )
        }),
        _ => false,
    };
    if form != Form::Count
        || !of.0.iter().any(dies)
        || of
            .0
            .iter()
            .any(|pred| matches!(pred, Pred::ControlledBy(_) | Pred::OwnedBy(_) | Pred::In(_)))
    {
        return None;
    }
    Some(format!("{} that died this way", phrase_text(of, form)?))
}
