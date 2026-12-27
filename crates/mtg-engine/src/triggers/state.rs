//! State triggers (CR 603.8): triggered abilities that wait for a game state instead of an event.
//!
//! A state trigger triggers as soon as its state is true, and not again until its ability has left the stack
//! (resolved, been countered or been removed); then, if its source is still where it works from and the state is still
//! true, it triggers again. They are looked for where a player would receive priority, after state-based actions
//! (`flow`), and after each batch of events within a resolution (`Engine::fold_and_log`), since a hand that was empty for
//! a moment counts. They are logged as `AbilityTriggered` like any other, so a replay folds them and detects nothing.

use std::sync::Arc;

use mtg_cards::ability::Ability;
use mtg_cards::refs::ZoneKind;
use mtg_cards::trigger::TriggerPattern;

use super::Triggered;
use crate::abilities::{AbilityRef, Cause};
use crate::ability_reader::{each_ability_of, rul5_kept_here};
use crate::characteristics::controller_of_object;
use crate::object::{GameObject, ObjectKind, ObjectRef};
use crate::resolve::{Scope, zone_kind};
use crate::snapshot::snapshot;
use crate::state::GameState;
use crate::zones::Zone;

/// Whether an instance of the ability `address` of `source` waits for the stack or is on it.
fn waiting(state: &GameState, source: ObjectRef, address: AbilityRef) -> bool {
    state.pending_triggers().iter().any(|entry| {
        let t = entry.trigger();
        t.source == source
            && t.origin == address.source
            && t.ability == address.ability
            && t.delayed.is_none()
    }) || state
        .stack()
        .iter()
        .filter_map(|id| state.object(*id))
        .filter_map(GameObject::ability)
        .any(|ability| {
            ability.source() == source
                && ability.index() == address.ability
                && ability.origin() == address.source
                && ability.delayed().is_none()
        })
}

/// Whether `rules` is a state trigger (CR 603.8).
fn is_state_trigger(rules: &Ability) -> bool {
    matches!(
        rules,
        Ability::Triggered {
            when: TriggerPattern::State { .. },
            ..
        }
    )
}

/// The state triggers of `object`, which is in the zone `zone`, that trigger now.
fn triggers_of(
    state: &GameState,
    object: &GameObject,
    zone: ZoneKind,
    abilities: impl IntoIterator<Item = (AbilityRef, Arc<Ability>)>,
    found: &mut Vec<Triggered>,
) {
    let (source, controller) = (object.reference(), controller_of_object(state, object));
    if !state.is_alive(controller) {
        return;
    }
    for (address, rules) in abilities {
        let Ability::Triggered {
            when: TriggerPattern::State { condition },
            intervening_if,
            limit,
            from,
            ..
        } = &*rules
        else {
            continue;
        };
        if *from != zone || waiting(state, source, address) {
            continue;
        }
        if !Scope::announcing(state, controller, source)
            .holds(condition)
            .unwrap_or(false)
        {
            continue;
        }
        // No event is behind a state, so the cause names nothing.
        let cause = Cause::default();
        // CR 603.4: an "if" in the trigger is checked as the state is found.
        if let Some(condition) = intervening_if
            && !Scope::triggered(state, controller, source, &cause)
                .holds(condition)
                .unwrap_or(false)
        {
            continue;
        }
        if let Some(limit) = limit
            && state.limit_spent(*limit, source, address.source, address.ability)
        {
            continue;
        }
        let Some(shot) = snapshot(state, object.id()) else {
            continue;
        };
        found.push(Triggered {
            source,
            ability: address.ability,
            origin: address.source,
            controller,
            cause,
            snapshot: shot,
            delayed: None,
        });
    }
}

/// The state triggers that trigger in `state`, the permanents' first and then those of the cards elsewhere, in id order.
pub(crate) fn detect(state: &GameState) -> Vec<Triggered> {
    let mut found = Vec::new();
    if !state.possible.states {
        return found;
    }
    for &id in state.zone(Zone::Battlefield) {
        let Some(object) = state.object(id).filter(|o| o.kind() != ObjectKind::Ability) else {
            continue;
        };
        let mut watching = Vec::new();
        each_ability_of(state, object, |address, rules| {
            if is_state_trigger(rules) {
                watching.push((address, Arc::clone(rules)));
            }
        });
        if !watching.is_empty() {
            triggers_of(state, object, ZoneKind::Battlefield, watching, &mut found);
        }
    }
    if state.possible.elsewhere {
        for id in state.working_objects().iter() {
            let Some(object) = state.object(*id).filter(|o| o.zone() != Zone::Battlefield) else {
                continue;
            };
            let here =
                rul5_kept_here(state, object).map(|(address, rules)| (address, Arc::clone(rules)));
            triggers_of(state, object, zone_kind(object.zone()), here, &mut found);
        }
    }
    found
}
