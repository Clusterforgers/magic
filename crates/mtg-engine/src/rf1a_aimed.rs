//! "For each opponent, target permanent that player controls": the player each target was chosen for is kept with the
//! spell or ability, so a target that another player controls as it resolves is illegal (CR 608.2b).

use mtg_cards::refs::{TargetSpec, Targetable};
use mtg_core::ids::{ObjectId, PlayerId};

use crate::characteristics::controller_of;
use crate::choose::{Target, announced_specs};
use crate::object::{GameObject, ObjectRef};
use crate::state::GameState;
use crate::zones::Zone;

/// Whether the specification asks for a target of each of several players.
fn per_player(spec: &TargetSpec) -> bool {
    matches!(spec.what, Targetable::PerPlayer { .. })
}

/// Notes on the spell or ability `id`, which just got its targets, whose permanents those chosen for each player are. A
/// target it had before, or that the object it copies has, stays the target of the player it was chosen for.
pub(crate) fn note(state: &mut GameState, id: ObjectId) {
    let Some(object) = state.object(id) else {
        return;
    };
    let choices = object.choices();
    if choices.targets.iter().all(Vec::is_empty) {
        return;
    }
    let Some(rules) = crate::resolve::rules_of(state, object) else {
        return;
    };
    let specs = announced_specs(&rules, &choices.modes);
    if !specs.iter().copied().any(per_player) {
        return;
    }
    let of = |object: &GameObject| object.aimed_for.clone();
    let mut before = of(object);
    if let Some(copied) = object.stack_copy.and_then(|copied| state.object(copied.id)) {
        before.extend(of(copied));
    }
    let whose = |target: ObjectRef| -> Option<(ObjectRef, PlayerId)> {
        let kept = before.iter().find(|(known, _)| *known == target).copied();
        let here = || {
            state
                .object(target.id)
                .filter(|o| o.zone() == Zone::Battlefield)
        };
        kept.or_else(|| Some((target, here().and_then(|o| controller_of(state, o.id()))?)))
    };
    let aimed = specs
        .iter()
        .zip(&choices.targets)
        .filter(|(spec, _)| per_player(spec))
        .flat_map(|(_, set)| set.iter().filter_map(|target| whose(target.object()?)))
        .collect();
    if let Some(object) = state.objects.get_mut(&id) {
        object.aimed_for = aimed;
    }
}

/// Whether `target`, chosen by the spell or ability `on_stack` for one player, is another player's now.
pub(crate) fn passed_on(state: &GameState, on_stack: &GameObject, target: Target) -> bool {
    target.object().is_some_and(|target| {
        let chosen = on_stack
            .aimed_for
            .iter()
            .find(|(known, _)| *known == target);
        chosen.is_some_and(|(_, player)| controller_of(state, target.id) != Some(*player))
    })
}
