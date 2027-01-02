//! The first cards of a kind put into a player's graveyard in a turn ("whenever one or more land cards are put into your
//! graveyard from anywhere for the first time each turn"): the batch that holds every such card of the turn so far, whether
//! or not the permanent was there for the earlier ones.

use mtg_cards::refs::Pred;
use mtg_cards::trigger::TriggerPattern;
use mtg_core::card::CardTypes;

use super::Happened;
use crate::object::{GameObject, ObjectRef};
use crate::resolve::Scope;
use crate::zones::Zone;

/// Whether the card with these types is of the kind `preds` ask for; what they say of its owner is asked apart.
fn of_kind(preds: &[Pred], types: CardTypes) -> bool {
    preds.iter().all(|pred| match pred {
        Pred::Type(kind) => types.contains(*kind),
        Pred::Not(other) if **other == Pred::Token => true,
        Pred::Not(other) => !of_kind(std::slice::from_ref(other), types),
        Pred::AnyOf(any) => any
            .iter()
            .any(|one| of_kind(std::slice::from_ref(one), types)),
        _ => true,
    })
}

/// Whether no card of the kind `inner` names went to the graveyard of the trigger's controller this turn before the cards
/// `members` put there.
pub(super) fn first(scope: &Scope<'_>, members: &[Happened], inner: &TriggerPattern) -> bool {
    let Some(preds) = inner.clfrst_kind() else {
        return false;
    };
    let (state, me) = (scope.state, scope.controller);
    let here: Vec<ObjectRef> = members
        .iter()
        .filter_map(|member| match member {
            Happened::Moved {
                object,
                to: Zone::Graveyard(_),
                ..
            } => state.object(*object).map(GameObject::reference),
            _ => None,
        })
        .collect();
    let turn = &state.tallies.r5522.clfrst_graved;
    !turn
        .iter()
        .any(|(owner, card, types)| *owner == me && of_kind(preds, *types) && !here.contains(card))
}
