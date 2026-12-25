//! `Effect::Regenerate`: permanents get a regeneration shield until end of turn (CR 701.19).

use mtg_cards::effect::{Effect, regenerates};
use mtg_cards::modify::Duration;
use mtg_core::ids::EffectId;

use super::wrong_effect;
use crate::events::Event;
use crate::resolve::{Cx, ResolveError, Run};
use crate::rules::{Rule, RuleEffect};
use crate::zones::Zone;

/// Each permanent `what` names that is still the object named and on the battlefield gets a shield that lasts until the
/// end of the turn; a permanent that has left, a card elsewhere and a name that repeats get none. A shield is used
/// by the next destruction of the permanent, so two shields on one permanent take two destructions. What the shield does
/// besides (`then`) is a delayed trigger that waits for that shield alone.
pub(super) fn run(cx: &Cx<'_>, effect: &Effect) -> Result<Run, ResolveError> {
    let Effect::Regenerate { what, then } = effect else {
        return Err(wrong_effect("Regenerate"));
    };
    let state = cx.state();
    let mut events = Vec::new();
    let shielded = cx
        .scope
        .live_objects(what)?
        .into_iter()
        .filter(|object| object.zone() == Zone::Battlefield);
    for (object, at) in shielded.zip(0u64..) {
        let shield = EffectId(state.next_effect + at);
        events.push(Event::RuleCreated {
            effect: Box::new(RuleEffect {
                id: shield,
                rule: Rule::Regenerate(object.reference()),
                duration: Duration::UntilEndOfTurn,
                source: Some(cx.scope.source),
                controller: cx.controller(),
                turn: state.turn().number(),
            }),
        });
        if !then.is_empty() {
            let when = regenerates(what);
            let mut waiting = super::delayed_trigger::waiting(cx, &when, then)?;
            waiting.id.0 += at;
            waiting.shield = Some(shield);
            events.push(Event::DelayedTriggerCreated(Box::new(waiting)));
        }
    }
    Ok(Run::events(events))
}
