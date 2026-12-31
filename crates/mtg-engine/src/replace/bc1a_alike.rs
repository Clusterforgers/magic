//! Replacement effects that do the same count as one (CR 616.1): where every effect that may apply next makes the
//! entering permanent a copy of the object that has it, and those objects have the same copiable values, the order
//! changes nothing and nobody is asked (four Essence of the Wild).

use mtg_cards::refs::Selector;
use mtg_cards::trigger::ReplaceBy;

use super::{Action, Candidate};
use crate::copies::copiable_values;
use crate::state::GameState;

/// Whether each of `pool` makes what enters the same copy, whichever comes first.
pub(super) fn same_copies(state: &GameState, pool: &[&Candidate]) -> bool {
    let [first, rest @ ..] = pool else {
        return false;
    };
    let Action::Replace(by @ ReplaceBy::AsCopy { of, must: true, .. }) = &first.action else {
        return false;
    };
    let alike = |other: &&Candidate| {
        other.controller == first.controller
            && matches!(&other.action, Action::Replace(also) if also == by)
    };
    if rest.is_empty() || *of != Selector::this() || !rest.iter().all(alike) {
        return false;
    }
    let values = |candidate: &Candidate| copiable_values(state, candidate.object, None);
    values(first).is_some_and(|copy| {
        rest.iter()
            .all(|other| values(other).as_ref() == Some(&copy))
    })
}
