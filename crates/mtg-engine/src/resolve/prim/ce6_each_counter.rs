//! How often "when you do" triggers after a step that puts counters: "put a +1/+1 counter on it. When you do" triggers
//! once for each counter really put, "put two quest counters on it. When you do" once for every two (rulings of Etched
//! Slith and Craig Boone, Novac Guard), and not at all when none was put.

use mtg_cards::effect::Effect;
use mtg_cards::value::Amount;

use crate::choose::Target;
use crate::resolve::{Cx, ResolveError, rules_of, tree};

/// The most times one step triggers it: replacements that multiply counters without end still leave a stack to resolve.
const MOST: u32 = 100;

/// How many times the reflexive trigger at this position triggers for the step before it: once after any step but one
/// that puts a fixed number of counters on objects.
pub(super) fn times(cx: &Cx<'_>) -> Result<u32, ResolveError> {
    let Some(Effect::PutCounters {
        on,
        counter,
        count: Amount::Fixed(printed),
        ..
    }) = before(cx)
    else {
        return Ok(1);
    };
    let Ok(printed @ 1..) = u32::try_from(printed) else {
        return Ok(1);
    };
    let named = cx.scope.refs(&on)?;
    if named
        .iter()
        .any(|target| matches!(target, Target::Player(_)))
    {
        return Ok(1);
    }
    let put: u32 = cx
        .resolving
        .r110_put
        .iter()
        .filter(|(object, kind, _)| *kind == counter && named.contains(&Target::Object(*object)))
        .map(|(_, _, count)| *count)
        .fold(0, u32::saturating_add);
    Ok((put / printed).min(MOST))
}

/// The step just before this one in its own list: what a `May` with one step does, when it is one.
fn before(cx: &Cx<'_>) -> Option<Effect> {
    let (last, holder) = cx.resolving.position().split_last()?;
    let before = [holder, &[last.checked_sub(1)?]].concat();
    let object = cx.state().object(cx.resolving.object)?;
    let rules = rules_of(cx.state(), object)?;
    match tree::effect_at(rules.effects(), &object.choices().modes, &before)? {
        Effect::May { effects, .. } => match effects.as_slice() {
            [only] => Some(only.clone()),
            _ => None,
        },
        effect => Some(effect.clone()),
    }
}
