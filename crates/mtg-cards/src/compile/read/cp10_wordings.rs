//! cp10: the general rules the print follows for the continuous effects and conditional steps the writers have no
//! words for, each in its own module: a change of control to another player or of several targets (`cp10_control`),
//! targets chosen only under a condition (`cp10_targets`), a continuous effect of several changes said one change
//! after the other (`cp10_apart`), and a step done only if the step before it did something (`cp10_did`).

use crate::ability::Ability;

/// The wordings of the ability under cp10's rules.
pub(super) fn cp10_wordings(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    super::cp10_control::cp10_control_wordings(ability, written, texts);
    super::cp10_targets::cp10_target_wordings(ability, written, texts);
    super::cp10_apart::cp10_apart_wordings(ability, written, texts);
    super::cp10_did::cp10_did_wordings(ability, written, texts);
}
