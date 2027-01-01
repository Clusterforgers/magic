//! `Effect::CopyAbility`: copies of activated and triggered abilities on the stack are put on the stack above them
//! (CR 707.10).

use mtg_cards::ability::Ability;
use mtg_cards::effect::Effect;
use mtg_core::ids::ObjectId;

use super::retarget::{Original, Retargeted, retarget};
use super::wrong_effect;
use crate::choose::Stop;
use crate::copies::AbilityCopy;
use crate::events::Event;
use crate::object::GameObject;
use crate::resolve::{Cx, Next, ResolveError, Run};

/// Each ability the effect names is copied, as it is on the stack or as it last was there (CR 608.2h), `count` times, one copy after the other. A copy is
/// neither activated nor triggered: no trigger sees an activation, no cost is paid and no limit of the ability is used.
/// It has the source, rules, cause and choices of the original, and when the effect lets them its controller may choose
/// new targets for it (`retarget`). The ability the effect itself is and a spell are passed over.
///
/// A step with k questions runs k + 1 times; every copy's questions are read from the journal in the order of the copies.
pub(super) fn run(cx: &Cx<'_>, effect: &Effect) -> Result<Run, ResolveError> {
    let Effect::CopyAbility {
        what,
        count,
        new_targets,
        each_target,
        each_player,
    } = effect
    else {
        return Err(wrong_effect("CopyAbility"));
    };
    let copies = u32::try_from(cx.times(count)?).unwrap_or(u32::MAX);
    let mut abilities: Vec<&GameObject> = Vec::new();
    for named in cx.scope.r603_stack_refs(what)? {
        if let Some(object) = crate::copies::ability_named(cx.state(), named)
            && object.id() != cx.resolving.object()
            && !abilities.iter().any(|seen| seen.id() == object.id())
        {
            abilities.push(object);
        }
    }
    let mut answers = cx.journal().iter();
    let mut planned = Vec::new();
    for object in &abilities {
        let Some(ability) = object.ability() else {
            continue;
        };
        if matches!(
            ability.rules(),
            Ability::Activated {
                uncopiable: true,
                ..
            }
        ) {
            continue;
        }
        // "For each other creature that ability could target": one copy at each, with no question of new targets.
        if let Some(selector) = each_target {
            let choices = super::copy_spell::each_target_choices(
                cx,
                (cx.controller(), *each_player),
                crate::r114_sole_target::SpellSeen {
                    origin: object.reference(),
                    ability: ability.rules(),
                    choices: object.choices(),
                    judge: crate::characteristics::controller_of(cx.state(), object.id())
                        .unwrap_or_else(|| cx.controller()),
                },
                selector,
            )?;
            let choices =
                match super::copy_spell::in_order(cx, cx.controller(), &mut answers, choices) {
                    Ok(choices) => choices,
                    Err(stop) => return Stop::settle(Err(stop)),
                };
            planned.extend(choices.into_iter().map(|choices| (*object, choices, false)));
            continue;
        }
        for _ in 0..copies {
            let original = Original {
                id: object.id(),
                name: object.card().name.as_str(),
                choices: object.choices(),
                ability: ability.rules(),
                origin: ability.source(),
                cause: ability.cause(),
            };
            match retarget(cx, cx.controller(), &mut answers, original, *new_targets)? {
                (Retargeted::Ask(decision), _) => return Ok(Run::Ask(decision)),
                (Retargeted::Done(choices), chose) => planned.push((*object, choices, chose)),
            }
        }
    }
    if answers.next().is_some() {
        return Err(ResolveError::Invalid(
            "an answer was given to a copy of an ability that was not asked".into(),
        ));
    }
    let first = cx.state().next_object().get();
    let events = (first..)
        .zip(planned)
        .map(|(id, (object, choices, chose_targets))| {
            Event::AbilityCopied(Box::new(AbilityCopy {
                object: ObjectId(id),
                of: object.reference(),
                controller: cx.controller(),
                choices,
                chose_targets,
            }))
        })
        .collect();
    Ok(Run::Done {
        events,
        bound: Vec::new(),
        snapshots: Vec::new(),
        next: Next::Sibling,
    })
}
