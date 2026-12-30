//! `Effect::BecomeCopy`: permanents become copies of an object, for a while (CR 707.2).

use std::sync::Arc;

use mtg_cards::ability::Ability;
use mtg_cards::effect::Effect;
use mtg_cards::modify::{Duration, Modification};
use mtg_core::ids::ObjectId;

use super::wrong_effect;
use crate::abilities::{AbilityObject, AbilityRef, AbilitySource};
use crate::ability_reader;
use crate::copies::{BecameCopy, copiable_values};
use crate::events::Event;
use crate::object::ObjectRef;
use crate::resolve::{Cx, Next, ResolveError, Run};
use crate::state::GameState;
use crate::zones::Zone;

/// The ability "this ability" names in a copy exception: the resolving ability, or for a reflexive or delayed trigger the
/// printed ability that set it up (its own rules are a trigger that never triggers again). The printed ability is taken
/// only when it holds the trigger's steps; else the resolving rules stand.
fn this_ability(state: &GameState, ability: &AbilityObject) -> Arc<Ability> {
    let own = ability.shared_rules();
    if ability.delayed().is_none() {
        return own;
    }
    let address = AbilityRef {
        object: ability.source().id,
        ability: ability.index(),
        source: AbilitySource::Printed,
    };
    let Some(printed) = ability_reader::ability_as_it_was(state, address, ability.as_it_was())
    else {
        return own;
    };
    let steps = serde_json::to_value(own.effects()).ok();
    let holds = steps
        .zip(serde_json::to_value(&*printed).ok())
        .is_some_and(|(steps, printed)| holds(&printed, &steps));
    if holds { printed } else { own }
}

/// Whether `value` or a value nested in it is `part`.
fn holds(value: &serde_json::Value, part: &serde_json::Value) -> bool {
    value == part
        || match value {
            serde_json::Value::Array(items) => items.iter().any(|item| holds(item, part)),
            serde_json::Value::Object(fields) => fields.values().any(|item| holds(item, part)),
            _ => false,
        }
}

/// Whether the permanent is on the battlefield, phased out or not.
fn ce8_there(state: &GameState, by: ObjectRef) -> bool {
    state.object(by.id).is_some_and(|source| {
        source.counter() == by.counter
            && matches!(source.zone(), Zone::Battlefield | Zone::PhasedOut)
    })
}

/// Whether the Aura or Equipment is attached to `host`.
fn ce8_on(state: &GameState, by: ObjectRef, host: ObjectId) -> bool {
    state
        .object(by.id)
        .is_some_and(|source| source.counter() == by.counter)
        && state.host_of(by.id) == Some(host)
}

/// Each permanent the effect names that is still on the battlefield becomes a copy of the first object `of` names: a
/// `BecameCopy` with the copiable values of that object (read by last known information once it has left) and the
/// exceptions of the effect. An effect until end of turn lasts until the cleanup step; one without end is a copy for as
/// long as the permanent stays (CR 400.7). An object that cannot be copied, or no object, changes nothing.
pub(super) fn run(cx: &Cx<'_>, effect: &Effect) -> Result<Run, ResolveError> {
    let Effect::BecomeCopy {
        what,
        of,
        except,
        duration,
    } = effect
    else {
        return Err(wrong_effect("BecomeCopy"));
    };
    let state = cx.state();
    let (until_end_of_turn, until_next_turn_of) = match duration {
        Duration::UntilEndOfTurn => (true, None),
        Duration::Forever
        | Duration::WhileSourceAttached
        | Duration::WhileTapped
        | Duration::Ce7UntilSourceLeaves
        | Duration::R513UntilNextEndStep => (false, None),
        Duration::UntilYourNextTurn => (false, Some(cx.controller())),
        _ => return Err(ResolveError::Unsupported("Copy.Duration")),
    };
    // "For as long as this Equipment remains attached to it": a permanent it is no longer attached to is not changed.
    let attached_by = (*duration == Duration::WhileSourceAttached).then_some(cx.scope.source);
    // "Until this Aura leaves the battlefield": nothing changes once it has.
    let until_left = (*duration == Duration::Ce7UntilSourceLeaves).then_some(cx.scope.source);
    if until_left.is_some_and(|by| !ce8_there(state, by)) {
        return Ok(Run::events(Vec::new()));
    }
    let mut events = Vec::new();
    // "As ~ enters, flip a coin": the entering card is both the original and what becomes the copy, before it is there.
    let entering = cx.scope.r614_enters;
    let as_card = |object: ObjectRef| match entering {
        Some((card, permanent)) if object == permanent => card,
        _ => object,
    };
    if let Some(original) = (cx.scope.objects(of)?.into_iter().next()).map(as_card)
        && let Some(values) = copiable_values(state, original, cx.scope.snapshot_of(original))
    {
        let mut definition = values;
        for modification in except {
            let applied = match modification {
                Modification::ThisAbility => cx
                    .state()
                    .object(cx.resolving.object())
                    .and_then(|object| object.ability())
                    .is_some_and(|ability| {
                        definition.except(&Modification::GrantAbility(this_ability(state, ability)))
                    }),
                other => definition.except(other),
            };
            if !applied {
                return Err(ResolveError::Unsupported("Effect.BecomeCopy.Except"));
            }
        }
        let definition = Arc::new(definition);
        let named = cx.scope.objects(what)?.into_iter().map(as_card);
        let named: Vec<_> = named
            .filter(|object| entering.is_some_and(|(card, _)| card == *object))
            .filter_map(|card| state.object(card.id))
            .chain(cx.scope.live_objects(what)?)
            .collect();
        for permanent in named {
            // "For as long as that creature remains tapped": nothing changes when it is no longer tapped.
            let tapped = *duration != Duration::WhileTapped
                || state.object(original.id).is_some_and(|copied| {
                    copied.counter() == original.counter
                        && copied.zone() == Zone::Battlefield
                        && copied
                            .permanent()
                            .is_some_and(crate::object::PermanentState::tapped)
                });
            let held = tapped && attached_by.is_none_or(|by| ce8_on(state, by, permanent.id()));
            let enters = entering.is_some_and(|(card, _)| card.id == permanent.id());
            let again = enters
                && (events.iter()).any(
                    |event| matches!(event, Event::BecameCopy(copy) if copy.object == permanent.id()),
                );
            if (enters || permanent.zone() == Zone::Battlefield) && held && !again {
                events.push(Event::BecameCopy(BecameCopy {
                    object: permanent.id(),
                    of: original,
                    definition: Arc::clone(&definition),
                    until_end_of_turn,
                    until_next_turn_of,
                    attached_by,
                    r6104_while_tapped: (*duration == Duration::WhileTapped).then_some(original),
                    ce8_until_left: until_left.map(Box::new),
                    r707_static: None,
                    r115_until_face_down: false,
                    r513_until_end_step: *duration == Duration::R513UntilNextEndStep,
                }));
            }
        }
    }
    Ok(Run::Done {
        events,
        bound: Vec::new(),
        snapshots: Vec::new(),
        next: Next::Sibling,
    })
}
