//! Last known information of what the abilities on the stack are about (CR 113.7a, 608.2h): their source and the objects
//! of their event are read as they last existed on the battlefield, not as they were when the ability went on the stack.
//! What leaves in one run of events is read as it was before the first of them, so permanents that leave together, a
//! creature with its Equipment, see each other; what was attached to one that is read, and what it was attached to, is
//! kept beside it. A delayed trigger keeps the permanents its names stand for the same way from the moment it is set up
//! (CR 603.7c).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use mtg_cards::ability::Ability;
use mtg_cards::refs::Ref;
use mtg_cards::trigger::TriggerPattern;
use mtg_core::ids::ObjectId;

use crate::abilities::AbilityObject;
use crate::events::Event;
use crate::object::ObjectRef;
use crate::resolve::Bindings;
use crate::snapshot::{Snapshot, snapshot};
use crate::state::GameState;
use crate::zones::Zone;

/// Whether the event before was one of a run in which permanents leave the battlefield.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Run {
    /// Nothing left with it.
    #[default]
    Over,
    /// A permanent left with it, so the next that leaves is read as it was before the run.
    Leaving,
}

/// What is kept beside a permanent that is read: what is attached to it and what it is attached to.
fn beside(shot: &Snapshot) -> impl Iterator<Item = ObjectId> + '_ {
    let host = shot.host.iter().map(|host| host.id);
    shot.attachments.iter().copied().chain(host)
}

/// The snapshots an ability on the stack reads its objects by once they have left.
fn kept(ability: &AbilityObject) -> impl Iterator<Item = &Snapshot> {
    let caused = ability.cause.iter().flat_map(|cause| &cause.snapshots);
    std::iter::once(&ability.snapshot)
        .chain(caused)
        .chain(ability.host_then.as_deref())
}

/// What the source of a triggered ability is attached to, when its trigger names that permanent: "At the beginning of the
/// upkeep of enchanted creature's controller" makes every later "that creature" the one it was then (CR 608.2h). An
/// ability that says "enchanted artifact" as it resolves asks what the Aura is attached to by then.
pub(crate) fn host_named(
    state: &GameState,
    rules: &Ability,
    source: &Snapshot,
) -> Option<Box<Snapshot>> {
    let Ability::Triggered { when, .. } = rules else {
        return None;
    };
    let TriggerPattern::StepBegins {
        whose: Ref::ControllerOf(of),
        ..
    } = when
    else {
        return None;
    };
    let host = source.host.filter(|_| **of == Ref::Attached)?;
    snapshot(state, host.id)
        .filter(|now| now.reference() == host)
        .map(Box::new)
}

/// Before `event`: when it is the first of a run in which permanents leave, the abilities on the stack keep the
/// permanents they read as they are now.
pub(crate) fn before(state: &mut GameState, event: &Event) {
    let leaves = matches!(
        event,
        Event::ZoneChanged {
            from: Zone::Battlefield,
            ..
        } | Event::CreatureDied { .. }
            | Event::ObjectLeftGame { .. }
    );
    let now = if leaves { Run::Leaving } else { Run::Over };
    let goes_on = std::mem::replace(&mut state.leaving, now) == Run::Leaving;
    if !leaves || goes_on {
        return;
    }
    names_kept(state);
    if state.stack().is_empty() {
        return;
    }
    let read: BTreeSet<ObjectRef> = state
        .stack()
        .iter()
        .filter_map(|id| state.object(*id)?.ability())
        .flat_map(kept)
        .filter(|shot| shot.zone == Zone::Battlefield)
        .map(Snapshot::reference)
        .filter(|named| {
            (state.object(named.id)).is_some_and(|object| object.counter() == named.counter)
        })
        .collect();
    if read.is_empty() {
        return;
    }
    let now: BTreeMap<ObjectRef, Snapshot> = read
        .into_iter()
        .filter_map(|named| Some((named, snapshot(state, named.id)?)))
        .collect();
    let attached: BTreeMap<ObjectId, Snapshot> = (now.values())
        .flat_map(beside)
        .filter_map(|id| Some((id, snapshot(state, id)?)))
        .collect();
    let abilities: Vec<ObjectId> = state.stack().to_vec();
    for id in abilities {
        // Only an ability that reads one of them is written to: the objects are shared until then.
        let reads = (state.object(id).and_then(|object| object.ability()))
            .is_some_and(|ability| kept(ability).any(|shot| now.contains_key(&shot.reference())));
        let Some(ability) = reads
            .then(|| state.objects.get_mut(&id))
            .flatten()
            .and_then(|object| object.ability.as_mut())
        else {
            continue;
        };
        let caused = ability
            .cause
            .iter_mut()
            .flat_map(|cause| &mut cause.snapshots);
        let host = ability.host_then.as_deref_mut();
        for shot in (std::iter::once(&mut ability.snapshot).chain(caused)).chain(host) {
            let Some(now) = now.get(&shot.reference()) else {
                continue;
            };
            shot.clone_from(now);
            // A host that left before it is not what it was attached to as it left.
            if let Some(host) = now.host
                && (attached.get(&host.id)).is_none_or(|kept| kept.reference() != host)
            {
                ability.attached.retain(|kept| kept.reference() != host);
            }
            let beside = beside(now).filter_map(|id| attached.get(&id));
            ability.attached.extend(beside.cloned());
        }
    }
}

/// The permanents the names of a delayed trigger stand for that are still on the battlefield, as they are now, with what
/// is attached to them.
fn named_now(state: &GameState, bindings: &Bindings) -> Vec<Snapshot> {
    let there = |named: &ObjectRef| {
        state.object(named.id).is_some_and(|object| {
            object.counter() == named.counter && object.zone() == Zone::Battlefield
        })
    };
    let named: BTreeSet<ObjectId> = (bindings.values().flatten())
        .filter_map(|target| target.object())
        .filter(there)
        .map(|named| named.id)
        .collect();
    let named: Vec<Snapshot> = (named.into_iter())
        .filter_map(|id| snapshot(state, id))
        .collect();
    let attached: BTreeSet<ObjectId> = (named.iter())
        .flat_map(|shot| shot.attachments.iter().copied())
        .filter(|id| !named.iter().any(|shot| shot.id == *id))
        .collect();
    let beside = attached.into_iter().filter_map(|id| snapshot(state, id));
    let beside: Vec<Snapshot> = beside.collect();
    named.into_iter().chain(beside).collect()
}

/// Puts what is seen now in the place of what was seen of the same objects before.
fn renew(kept: &mut Vec<Snapshot>, now: Vec<Snapshot>) {
    for shot in now {
        match kept
            .iter_mut()
            .find(|old| old.reference() == shot.reference())
        {
            Some(old) => *old = shot,
            None => kept.push(shot),
        }
    }
}

/// Every delayed trigger, waiting for its event, for the stack or on it, keeps the permanents it names as they are now.
fn names_kept(state: &mut GameState) {
    for at in 0..state.delayed.len() {
        let now = named_now(state, &state.delayed[at].bindings);
        // A state shares them with its copies, which a forecast makes by the hundred.
        if !now.is_empty() {
            renew(Arc::make_mut(&mut state.delayed[at].left), now);
        }
    }
    for at in 0..state.pending_triggers.len() {
        if state.pending_triggers[at].trigger.delayed.is_some() {
            let now = named_now(state, &state.pending_triggers[at].bindings);
            renew(
                &mut Arc::make_mut(&mut state.pending_triggers[at]).left,
                now,
            );
        }
    }
    for id in state.stack().to_vec() {
        let named = (state.object(id).and_then(|object| object.ability()))
            .filter(|ability| ability.delayed.is_some())
            .map(|ability| named_now(state, &ability.bindings))
            .filter(|now| !now.is_empty());
        if let Some(now) = named
            && let Some(ability) = (state.objects.get_mut(&id)).and_then(|o| o.ability.as_mut())
        {
            renew(&mut ability.attached, now);
        }
    }
}
