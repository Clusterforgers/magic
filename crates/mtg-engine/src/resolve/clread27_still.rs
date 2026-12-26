//! What an intervening "if" is asked again as its trigger resolves (CR 603.4): the parts judged only as the ability
//! triggered are left out, and so is the level of the Class that has the ability. A Class of a lower level does not have
//! the ability at all (CR 716.2a), so its level is no "if": a trigger on the stack resolves whatever became of the Class.

use mtg_cards::refs::Ref;
use mtg_cards::value::Condition;

use super::ResolveError;
use super::value::Scope;

/// Whether the "if" of a triggered ability still lets it resolve.
pub(super) fn holds(scope: &Scope<'_>, condition: &Condition) -> Result<bool, ResolveError> {
    match condition {
        Condition::AtTrigger(_) | Condition::Level { of: Ref::This, .. } => Ok(true),
        Condition::All(parts) => {
            for part in parts {
                if !holds(scope, part)? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        other => scope.holds(other),
    }
}
