//! `Effect::ChangeTargets`: the targets of spells and abilities on the stack change (CR 115.7).

use mtg_cards::effect::{Effect, NewTargets};

use super::retarget::{Original, Retargeted, Way, ask, every_to, one_to};
use super::wrong_effect;
use crate::choose::Target;
use crate::events::Event;
use crate::object::ObjectKind;
use crate::resolve::{Cx, Next, ResolveError, Run};
use crate::retargeted::TargetsChanged;
use crate::zones::Zone;

/// Each spell or ability the effect names that is still on the stack gets other targets, chosen by the player `r115_who`
/// names or else the controller of the
/// effect. The new targets must be legal for the controller of the spell or ability (CR 115.7). "Change the target" takes
/// effect only on an object with a single target and leaves it when no other target is legal; "choose new targets" asks
/// first and then for each specification that has another choice. The ability the effect itself is, and an object that
/// has left the stack, are passed over.
///
/// A step with k questions runs k + 1 times; the questions of every object are read from the journal in order.
pub(super) fn run(cx: &Cx<'_>, effect: &Effect) -> Result<Run, ResolveError> {
    let Effect::ChangeTargets {
        what,
        to,
        onto,
        r115_who,
    } = effect
    else {
        return Err(wrong_effect("ChangeTargets"));
    };
    let way = way_of(*to);
    // "To ~" with nothing left to name changes nothing.
    let onto = match (to, onto) {
        (NewTargets::One | NewTargets::Another, Some(onto)) => {
            match cx.scope.live_objects(onto)?.first() {
                Some(object) => Some(Target::Object(object.reference())),
                None => return Ok(Run::events(Vec::new())),
            }
        }
        _ => None,
    };
    let state = cx.state();
    let Some(chooser) = r115_chooser(cx, r115_who.as_ref())? else {
        return Ok(Run::events(Vec::new()));
    };
    let objects: Vec<_> = cx
        .scope
        .r603_stack_objects(what)?
        .into_iter()
        .filter(|object| object.zone() == Zone::Stack && object.id() != cx.resolving.object())
        .collect();
    let mut answers = cx.journal().iter();
    let mut events = Vec::new();
    let mut picks = 0;
    for object in &objects {
        // An Aura spell targets through its enchant ability, not a `Spell` ability (CR 303.4a); its target changes too.
        let spell_rules = (object.kind() != ObjectKind::Ability)
            .then(|| crate::resolve::spell_target_rules(state, object.id()))
            .flatten();
        let (ability, origin, cause) = match (&spell_rules, object.ability()) {
            (Some(rules), _) => (&**rules, object.reference(), None),
            (None, Some(ability)) if object.kind() == ObjectKind::Ability => {
                (ability.rules(), ability.source(), ability.cause())
            }
            _ => continue,
        };
        let original = Original {
            id: object.id(),
            name: object.card().name.as_str(),
            choices: object.choices(),
            ability,
            origin,
            cause,
        };
        let controller = object.controller();
        let changed = match onto {
            Some(onto) if *to == NewTargets::Another => every_to(cx, controller, original, onto),
            Some(onto) => one_to(cx, (chooser, controller), &mut answers, original, onto)?,
            None => ask(
                cx,
                (chooser, controller),
                &mut answers,
                (original, picks),
                object.choices().clone(),
                way,
            )?,
        };
        let choices = match changed {
            Retargeted::Ask(decision) => return Ok(Run::Ask(decision)),
            Retargeted::Done(choices) => choices,
        };
        if matches!(way, Way::Random | Way::R113RandomNotYours) {
            // The pick spends a substream of the generator whether or not the target changes; the next object picks
            // with the next substream.
            picks += 1;
            events.push(r5503_random_pick(&choices));
        }
        if choices.targets != object.choices().targets {
            let before: Vec<_> = object.choices().targets.iter().flatten().collect();
            let added = choices
                .targets
                .iter()
                .flatten()
                .filter(|target| !before.contains(target))
                .copied()
                .collect();
            events.push(Event::TargetsChanged(Box::new(TargetsChanged {
                object: object.reference(),
                controller,
                choices,
                added,
            })));
        }
    }
    if answers.next().is_some() {
        return Err(ResolveError::Invalid(
            "an answer was given to a change of targets that was not asked".into(),
        ));
    }
    Ok(Run::Done {
        events,
        bound: Vec::new(),
        snapshots: Vec::new(),
        next: Next::Sibling,
    })
}

/// How the targets change.
const fn way_of(to: NewTargets) -> Way {
    match to {
        NewTargets::Another => Way::Another,
        NewTargets::AnotherPlayer => Way::AnotherPlayer,
        NewTargets::Clread22AnotherCreature => Way::AnotherCreature,
        NewTargets::Choose | NewTargets::One => Way::Choose,
        NewTargets::Random => Way::Random,
        NewTargets::R113RandomNotYours => Way::R113RandomNotYours,
    }
}

/// Who chooses the new targets: the player `who` names still in the game, else the effect's controller; nobody when
/// `who` names no such player.
fn r115_chooser(
    cx: &Cx<'_>,
    who: Option<&mtg_cards::refs::Ref>,
) -> Result<Option<mtg_core::ids::PlayerId>, ResolveError> {
    let Some(who) = who else {
        return Ok(Some(cx.controller()));
    };
    let state = cx.state();
    Ok(cx
        .scope
        .players(who)?
        .into_iter()
        .find(|player| state.is_alive(*player)))
}

/// The public log of a target picked at random: the object or the player picked.
fn r5503_random_pick(choices: &crate::choose::Choices) -> Event {
    let picked: Vec<Target> = choices.targets.iter().flatten().copied().collect();
    let players: Vec<_> = picked.iter().filter_map(|target| target.player()).collect();
    if players.is_empty() {
        Event::ChosenAtRandom {
            cards: picked
                .iter()
                .filter_map(|target| target.object().map(|object| object.id))
                .collect(),
        }
    } else {
        Event::PlayersChosenAtRandom { players }
    }
}
