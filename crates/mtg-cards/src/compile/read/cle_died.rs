//! "For each creature that died this way" (CR 700.4): what the resolving effect destroyed and put into a graveyard.

use super::selectors::{Form, phrase_text};
use crate::refs::{Pred, Selector};

/// What `w2c_counts` reads of an `Amount::CleDied`, written back: a kind, never whose it was or where it is.
pub(super) fn cle_died_text(of: &Selector, form: Form) -> Option<String> {
    if form != Form::Count
        || of
            .0
            .iter()
            .any(|pred| matches!(pred, Pred::ControlledBy(_) | Pred::OwnedBy(_) | Pred::In(_)))
    {
        return None;
    }
    Some(format!("{} that died this way", phrase_text(of, form)?))
}
