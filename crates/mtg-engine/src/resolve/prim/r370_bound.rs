//! The targets a damage shield's effects read once the ability that made it is gone: each is fixed as the shield
//! begins, under the name `Ref::Target` reads it by (CR 611.2c), so "if damage is prevented this way, ~ deals that much
//! damage to any target" deals it to the target chosen as the spell was cast. So are the names the resolution bound: the
//! source chosen for "The next time a source of your choice would deal damage to you", which "that source's controller" reads, and
//! the numbers it kept.

use mtg_cards::refs::Ref;

use crate::choose::Target;
use crate::resolve::{Cx, DAMAGED_THIS_WAY, LET, ResolveError, W6C_PAID_X, W7D_LEGAL};

/// The names the numbers of the resolution travel under: the X announced and what `Let` steps kept, so a step the shield
/// runs later reads them as the shield was made ("instead look at the top X cards of your library", CR 611.2c).
fn clread21_numbers(cx: &Cx<'_>) -> impl Iterator<Item = (String, Vec<Target>)> {
    let x = cx.scope.announced_x().map(|x| format!("{W6C_PAID_X}{x}"));
    let lets = cx
        .scope
        .state
        .resolving()
        .into_iter()
        .flat_map(|resolving| {
            resolving
                .lets
                .iter()
                .map(|(name, value)| format!("{LET}{value}:{name}"))
        });
    x.into_iter()
        .chain(lets.collect::<Vec<_>>())
        .map(|name| (name, Vec::new()))
}

/// The targets of the resolving ability, each under the name its index is read by, as they are now, and what its card's own
/// names are bound to (the engine's begin with a mark).
pub(super) fn r370_shield_targets(cx: &Cx<'_>) -> Result<Vec<(String, Vec<Target>)>, ResolveError> {
    let count = cx
        .scope
        .choices
        .targets
        .len()
        .saturating_sub(cx.scope.target_base);
    let mut bound = Vec::new();
    for index in 0..count.min(usize::from(u8::MAX)) {
        let Ok(at) = u8::try_from(index) else {
            break;
        };
        bound.push((
            format!("{W7D_LEGAL}{index}"),
            cx.scope.refs(&Ref::Target(at))?,
        ));
    }
    bound.extend(
        cx.scope
            .bindings
            .iter()
            .filter(|(name, _)| name.starts_with(char::is_alphanumeric))
            .map(|(name, targets)| (name.clone(), targets.clone())),
    );
    bound.extend(clread21_numbers(cx));
    let damaged = cx.scope.damaged_this_way();
    if !damaged.is_empty() {
        bound.retain(|(name, _)| name != DAMAGED_THIS_WAY);
        bound.push((DAMAGED_THIS_WAY.to_owned(), damaged));
    }
    Ok(bound)
}
