//! Abilities that trigger on another triggered ability triggering (CR 603.2): "whenever a permanent entering causes a
//! triggered ability to trigger". A pending trigger keeps the event it triggered on (`Cause::event`); its
//! `AbilityTriggered` event is read as `Happened::R111AbilityTriggered`, and the event is judged again by the watcher's
//! `cause` pattern.

use mtg_cards::trigger::TriggerPattern;
use mtg_core::ids::ObjectId;

use super::{Happened, matching};
use crate::abilities::{Cause, R111CauseEvent};
use crate::choose::Target;
use crate::events::Event;
use crate::resolve::Scope;

/// The event a pending trigger of `source` keeps from what it triggered on: the kinds that "causes a triggered ability
/// to trigger" names, and that an event moved nothing; none for the rest. Of a batch it is the event about `source`
/// itself, else the first about one of the trigger's `subjects`.
pub(super) fn r111_event(
    happened: &Happened,
    source: ObjectId,
    subjects: &[Target],
) -> Option<R111CauseEvent> {
    if let Happened::Batch(members) = happened {
        let about = |event: &R111CauseEvent| match *event {
            R111CauseEvent::Moved { object, .. }
            | R111CauseEvent::Created { object }
            | R111CauseEvent::Attacked {
                attacker: object, ..
            } => Some(object),
            R111CauseEvent::ClpStayed => None,
        };
        let kept: Vec<R111CauseEvent> = (members.iter())
            .filter_map(|member| r111_event(member, source, subjects))
            .collect();
        let named = |id: ObjectId| {
            (subjects.iter()).any(|subject| subject.object().is_some_and(|named| named.id == id))
        };
        return (kept.iter())
            .find(|event| about(event) == Some(source))
            .or_else(|| (kept.iter()).find(|event| about(event).is_some_and(named)))
            .or_else(|| {
                let stayed = |event: &&R111CauseEvent| **event == R111CauseEvent::ClpStayed;
                (kept.iter())
                    .find(stayed)
                    .filter(|_| kept.iter().all(|event| stayed(&event)))
            })
            .copied();
    }
    match *happened {
        Happened::Moved { object, to, .. } => Some(R111CauseEvent::Moved { object, to }),
        Happened::Created { object, .. } => Some(R111CauseEvent::Created { object }),
        Happened::Attacked { attacker, at, .. } => Some(R111CauseEvent::Attacked { attacker, at }),
        Happened::Damaged { .. }
        | Happened::DealtExcess { .. }
        | Happened::Blocked { .. }
        | Happened::BecameBlocked { .. }
        | Happened::Blocking { .. }
        | Happened::Unblocked { .. }
        | Happened::Targeted { .. }
        | Happened::Tapped { .. }
        | Happened::Untapped { .. }
        | Happened::TappedForMana { .. }
        | Happened::Counters { .. }
        | Happened::AttackedAlone { .. }
        | Happened::AttackedPlayer { .. }
        | Happened::AttackedTogether { .. }
        | Happened::AttackedTogetherAt { .. } => Some(R111CauseEvent::ClpStayed),
        _ => None,
    }
}

/// What a pending trigger's `AbilityTriggered` event is, as the patterns see it.
pub(super) fn r111_happened(event: &Event) -> Option<Happened> {
    let Event::AbilityTriggered(triggered) = event else {
        return None;
    };
    // A delayed trigger is set up by an ability, not by an object's own ability (CR 603.7).
    // An ability that triggered on another one triggering keeps that one's event, but the event did not make it trigger.
    if triggered.delayed.is_some() || triggered.cause.ability.is_some() {
        return None;
    }
    Some(Happened::R111AbilityTriggered {
        ability: crate::abilities::AbilityRef {
            object: triggered.source.id,
            ability: triggered.ability,
            source: triggered.origin,
        },
        event: (triggered.cause.event).filter(|event| *event != R111CauseEvent::ClpStayed)?,
    })
}

/// The event a kept one stands for, to be judged again by a pattern.
const fn r111_replayed(event: R111CauseEvent) -> Option<Happened> {
    Some(match event {
        R111CauseEvent::Moved { object, to } => Happened::Moved {
            object,
            from: to,
            to,
            cause: None,
        },
        R111CauseEvent::Created { object } => Happened::Created { object, nth: 0 },
        R111CauseEvent::Attacked { attacker, at } => Happened::Attacked {
            attacker,
            at,
            nth: 0,
        },
        R111CauseEvent::ClpStayed => return None,
    })
}

/// Whether `pattern` waits for the triggering `happened` is: the event that made the ability trigger matches `cause`,
/// and with `of_it` the ability is one of the object the event is about.
pub(super) fn r111_matching(
    pattern: &TriggerPattern,
    happened: &Happened,
    scope: &Scope<'_>,
) -> Option<Cause> {
    let (
        TriggerPattern::R111AbilityTriggered { cause, of_it },
        Happened::R111AbilityTriggered { ability, event },
    ) = (pattern, happened)
    else {
        return None;
    };
    let found = matching(cause, &r111_replayed(*event)?, scope)?;
    let about = |id| {
        found
            .subjects
            .iter()
            .any(|subject| matches!(subject, Target::Object(object) if object.id == id))
    };
    if *of_it && !about(ability.object) {
        return None;
    }
    Some(Cause {
        event: Some(*event),
        ability: Some(*ability),
        // The event is about the ability: whoever did its cause and whom that met have no name in it.
        source: None,
        dealers: Vec::new(),
        against: None,
        ..found
    })
}

#[cfg(test)]
mod clp_tests {
    //! Goal: a pending trigger keeps what its event did to the object it is about: one that had damage dealt to it, was blocked, tapped or targeted stayed where it was; of a batch the ability keeps the event about its own source, else the first about one of its subjects.
    use mtg_core::ids::PlayerId;
    use rstest::rstest;

    use super::*;
    use crate::combat::DamageTarget;
    use crate::object::ObjectRef;
    use crate::zones::Zone;

    const fn entered(id: u64) -> Happened {
        Happened::Created {
            object: ObjectId(id),
            nth: 1,
        }
    }

    const fn died(id: u64) -> Happened {
        Happened::Moved {
            object: ObjectId(id),
            from: Zone::Battlefield,
            to: Zone::Graveyard(PlayerId(0)),
            cause: None,
        }
    }

    const fn hurt(id: u64) -> Happened {
        Happened::Damaged {
            source: ObjectId(1),
            to: DamageTarget::Object(ObjectId(id)),
            combat: true,
            amount: 1,
            nth: 1,
        }
    }

    #[rstest]
    #[case::died(died(2), true)]
    #[case::entered(entered(2), false)]
    #[case::damaged(hurt(2), false)]
    #[case::unblocked(Happened::Unblocked { attacker: ObjectId(2) }, false)]
    #[case::batch_of_deaths(Happened::Batch(vec![died(2), died(3)]), true)]
    #[case::batch_of_damage(Happened::Batch(vec![hurt(2), hurt(3)]), false)]
    fn only_a_move_off_the_battlefield_is_followed(#[case] happened: Happened, #[case] left: bool) {
        let subjects = [Target::Object(ObjectRef {
            id: ObjectId(2),
            counter: 1,
        })];
        let kept = r111_event(&happened, ObjectId(9), &subjects).unwrap();
        assert_eq!(kept.clp_may_have_left(), left);
    }

    #[rstest]
    #[case::its_own_source(3, 3)]
    #[case::the_first_subject(9, 2)]
    fn a_batch_keeps_the_event_the_ability_is_about(#[case] source: u64, #[case] about: u64) {
        let batch = Happened::Batch(vec![entered(1), entered(2), entered(3)]);
        let subjects = [2, 3].map(|id| {
            Target::Object(ObjectRef {
                id: ObjectId(id),
                counter: 1,
            })
        });
        assert_eq!(
            r111_event(&batch, ObjectId(source), &subjects),
            Some(R111CauseEvent::Created {
                object: ObjectId(about)
            })
        );
    }
}
