//! A choice among tokens an effect has just made ("each of those tokens fights a different one of those creatures"): its
//! player is asked only while the tokens differ, and the question names the creature the chosen one fights.

use mtg_cards::effect::Effect;
use mtg_cards::refs::{Pred, Ref};
use mtg_core::ids::ObjectId;

use crate::characteristics::characteristics;
use crate::choose::Target;
use crate::resolve::{Cx, ResolveError, rules_of, tree};
use crate::state::GameState;

/// Whether `from` picks among objects an earlier step bound under a name.
fn among_bound(from: &Ref) -> bool {
    matches!(from, Ref::Each(selector)
        if selector.0.iter().any(|pred| matches!(pred, Pred::Is(Ref::Bound(_)))))
}

/// Whether the tokens `one` and `other` are the same in all a player can tell them apart by.
fn same(state: &GameState, one: ObjectId, other: ObjectId) -> bool {
    let (Some(first), Some(second)) = (state.object(one), state.object(other)) else {
        return false;
    };
    let (Some(here), Some(there)) = (first.permanent(), second.permanent()) else {
        return false;
    };
    let hosts = |id: ObjectId| {
        (state.zone(crate::zones::Zone::Battlefield).iter())
            .any(|on| state.host_of(*on) == Some(id))
    };
    first.is_token()
        && second.is_token()
        && first.card().name == second.card().name
        && here.tapped() == there.tapped()
        && here.damage() == there.damage()
        && here.counters().eq(there.counters())
        && !hosts(one)
        && !hosts(other)
        && characteristics(state, one) == characteristics(state, other)
}

/// The first `count` of the `candidates` of a choice from `from`, when they are tokens alike, so that no answer differs
/// from another; `None` when the player has something to choose.
pub(super) fn taken(
    cx: &Cx<'_>,
    from: &Ref,
    candidates: &[Target],
    count: usize,
) -> Option<Vec<Target>> {
    let [first, rest @ ..] = candidates else {
        return None;
    };
    let first = first.object()?.id;
    let alike = among_bound(from)
        && (rest.iter())
            .all(|other| (other.object()).is_some_and(|other| same(cx.state(), first, other.id)))
        && cx.state().object(first)?.is_token();
    alike.then(|| candidates.iter().take(count).copied().collect())
}

/// "Choose the creature that fights Craw Wurm." for a choice bound to `bind` that a later step makes fight.
pub(super) fn fighter_words(cx: &Cx<'_>, bind: &str) -> Result<Option<String>, ResolveError> {
    let state = cx.state();
    let Some(object) = state.object(cx.resolving.object) else {
        return Ok(None);
    };
    let Some(rules) = rules_of(state, object) else {
        return Ok(None);
    };
    let chosen = &object.choices().modes;
    let later = tree::later(rules.effects(), chosen, cx.resolving.position()).unwrap_or(&[]);
    let foe = later.iter().find_map(|step| match step {
        Effect::Fight {
            what: Ref::Bound(name),
            with,
            ..
        } if name == bind => Some(with),
        _ => None,
    });
    let Some(foe) = foe else {
        return Ok(None);
    };
    Ok(cx
        .scope
        .live_objects(foe)?
        .first()
        .map(|foe| format!("Choose the creature that fights {}.", foe.card().name)))
}
