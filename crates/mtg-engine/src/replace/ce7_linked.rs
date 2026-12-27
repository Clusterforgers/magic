//! The ability a replacement comes from, for the abilities of the same permanent it is linked to (CR 607.5): a permanent that
//! gained or copied "exile it instead" finds what that exiled through the abilities it has from the same place.

use super::{Candidate, Origin};
use crate::ce6_linked::{Origin as Linked, of_ability, of_copy};
use crate::state::GameState;

/// Where the ability that is the replacement, or that made its shield, comes from; none for a rule of the game.
pub(super) fn origin(state: &GameState, candidate: &Candidate) -> Option<Linked> {
    match candidate.origin {
        Origin::Ability(address) | Origin::Copied(address) => {
            let rules = crate::ability_reader::ability(state, address)?;
            of_ability(state, address, &rules)
        }
        // A shield does not say which ability made it: that of a copy is one the copy has.
        Origin::Shield(_) => of_copy(state, candidate.object),
        _ => None,
    }
}
