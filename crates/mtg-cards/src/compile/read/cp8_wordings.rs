//! cp8: the general rules the print follows for the continuous effects and static changes the writers have no words
//! for, each in its own module: an amount that changes under one condition (`cp8_instead`), a group made of groups
//! (`cp8_unions`) and a step on an object an earlier step bound (`cp8_bound`).

use crate::ability::Ability;

/// The wordings of the ability under cp8's rules.
pub(super) fn cp8_wordings(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    super::cp8_instead::cp8_instead_wordings(ability, written, texts);
    super::cp8_unions::cp8_union_wordings(ability, written, texts);
    super::cp8_bound::cp8_bound_wordings(ability, written, texts);
}
