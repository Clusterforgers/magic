//! The permanent whose static ability gave an object an ability, as it was (CR 603.10a, 608.2h): a trigger that looks
//! back keeps that permanent's last known information when the same events moved it and it is another card now (a back
//! face, a copy or a merged permanent left the battlefield as the card as a whole, CR 400.7), so the ability is read from
//! the static ability that gave it; an activation whose cost moved it goes on the stack with what its cost kept.

use mtg_core::ids::ObjectId;

use crate::abilities::{AbilityRef, AbilitySource, Grant};
use crate::ability_reader::printed_rules;
use crate::snapshot::{Snapshot, snapshot};
use crate::state::GameState;
use crate::zones::Zone;

/// The permanent whose static ability gave the ability `address` names, with that static ability's index among the
/// rules of its card, when it is another object than the one with the ability.
fn r60310_granter(address: AbilityRef) -> Option<(ObjectId, usize)> {
    match address.source {
        AbilitySource::Granted(Grant::Static { source, rule, .. })
        | AbilitySource::GrantedKeyword(Grant::Static { source, rule, .. })
            if source != address.object =>
        {
            Some((source, rule))
        }
        _ => None,
    }
}

/// The permanent that gave the ability `address` names as it is in `judged`, the state a trigger of that ability is
/// judged in, to keep with the trigger when `after` the events it is another object whose card reads that static ability
/// otherwise; `None` when `kept` has it already or its static ability reads the same.
pub(crate) fn r60310_kept(
    judged: &GameState,
    after: Option<&GameState>,
    address: AbilityRef,
    kept: &[Snapshot],
) -> Option<Snapshot> {
    let (source, rule) = r60310_granter(address)?;
    if kept.iter().any(|shot| shot.id == source) {
        return None;
    }
    let (was, now) = (judged.source_object(source)?, after?.source_object(source)?);
    let other = was.counter() != now.counter()
        && printed_rules(was.card()).nth(rule) != printed_rules(now.card()).nth(rule);
    other.then(|| snapshot(judged, source)).flatten()
}

/// Whether the permanent whose static ability gave the ability `address` names is off the battlefield: once a cost of
/// the ability moved it, the activation is told as one whose cost moved its own source, and the ability goes on the
/// stack with the rules read from what the cost kept (`PutOnStack::as_it_was`).
pub(crate) fn r60310_gone(state: &GameState, address: AbilityRef) -> bool {
    r60310_granter(address)
        .and_then(|(source, _)| state.source_object(source))
        .is_some_and(|granter| granter.zone() != Zone::Battlefield)
}
