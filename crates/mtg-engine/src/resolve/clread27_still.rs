//! What an intervening "if" is asked again as its trigger resolves (CR 603.4): the parts judged only as the ability
//! triggered are left out, and so is the level of the Class that has the ability. A Class of a lower level does not have
//! the ability at all (CR 716.2a), so its level is no "if": a trigger on the stack resolves whatever became of the Class.
//! The counters an ability of a station card ("8+ |", CR 721.2a) or of a leveler (CR 711.2a) asks for are none either.

use mtg_cards::ability::Ability;
use mtg_cards::keyword::Keyword;
use mtg_cards::refs::Ref;
use mtg_cards::value::{Amount, Cmp, Condition, CounterKind};

use super::ResolveError;
use super::value::Scope;

/// Whether the condition is the number of counters from which on the source has the ability at all: the charge counters of
/// a card with station, the level counters of one with level up.
fn is_threshold(scope: &Scope<'_>, condition: &Condition) -> bool {
    let Condition::Compare {
        left: Amount::Counters {
            on: Ref::This,
            counter,
        },
        op: Cmp::Ge,
        right: Amount::Fixed(_),
    } = condition
    else {
        return false;
    };
    let Some(source) = scope.state.source_object(scope.source.id) else {
        return false;
    };
    let prints = |wanted: fn(&Keyword) -> bool| {
        crate::ability_reader::printed_rules(source.card())
            .any(|rules| matches!(&**rules, Ability::Keyword(keyword) if wanted(keyword)))
    };
    match counter {
        CounterKind::Charge => prints(|keyword| matches!(keyword, Keyword::Station)),
        CounterKind::Other(name) if name == "level" => {
            prints(|keyword| matches!(keyword, Keyword::LevelUp(_)))
        }
        _ => false,
    }
}

/// Whether the "if" of a triggered ability still lets it resolve.
pub(super) fn holds(scope: &Scope<'_>, condition: &Condition) -> Result<bool, ResolveError> {
    match condition {
        Condition::AtTrigger(_) | Condition::Level { of: Ref::This, .. } => Ok(true),
        threshold if is_threshold(scope, threshold) => Ok(true),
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
