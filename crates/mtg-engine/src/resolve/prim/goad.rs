//! `Effect::Goad` (CR 701.15): the creatures are goaded by the controller of the effect until that player's next turn;
//! `Effect::EndGoad` ends that for the creatures it names.

use mtg_cards::effect::Effect;
use mtg_cards::modify::{Duration, Modification};

use super::{continuous, wrong_effect};
use crate::effects::{Modification as Applied, Selector};
use crate::events::Event;
use crate::object::GameObject;
use crate::resolve::{Cx, ResolveError, Run};
use mtg_core::ids::EffectId;

/// A continuous effect `Goaded` on the creatures the reference names now (CR 611.2c): the goader is the controller of
/// the effect, and the effect ends when the goader's next turn begins.
pub(super) fn run(cx: &Cx<'_>, effect: &Effect) -> Result<Run, ResolveError> {
    let Effect::Goad { what } = effect else {
        return Err(wrong_effect("Goad"));
    };
    continuous::run(
        cx,
        &Effect::Continuous {
            affected: what.clone(),
            mods: vec![Modification::Goaded],
            duration: Duration::UntilYourNextTurn,
        },
    )
}

/// Every effect that goads a creature the reference names ends for it; one that goads other creatures too goes on for them
/// alone, as it began.
pub(super) fn end(cx: &Cx<'_>, effect: &Effect) -> Result<Run, ResolveError> {
    let Effect::EndGoad { what } = effect else {
        return Err(wrong_effect("EndGoad"));
    };
    let objects = cx.scope.live_objects(what)?;
    let freed: Vec<_> = objects.into_iter().map(GameObject::reference).collect();
    let state = cx.state();
    let mut events = Vec::new();
    let mut next = state.next_effect;
    for goading in state.effects() {
        let (Applied::Goaded { .. }, Selector::Objects(goaded)) =
            (&goading.modification, &goading.selector)
        else {
            continue;
        };
        let rest: Vec<_> = goaded
            .iter()
            .copied()
            .filter(|o| !freed.contains(o))
            .collect();
        if rest.len() == goaded.len() {
            continue;
        }
        events.push(Event::EffectExpired { id: goading.id });
        if !rest.is_empty() {
            let mut kept = goading.clone();
            kept.id = EffectId(next);
            kept.selector = Selector::Objects(rest);
            next += 1;
            events.push(Event::EffectCreated {
                effect: kept.into(),
            });
        }
    }
    Ok(Run::events(events))
}
