//! The reveal of miracle (CR 702.94a): "You may reveal this card from your hand as you draw it if it's the first card
//! you've drawn this turn." The player is asked before the trigger goes on the stack: a yes reveals the card and lets its
//! triggers go on, a no takes them out of the queue, and nobody else learns what was drawn.

use std::sync::Arc;

use mtg_cards::ability::Ability;
use mtg_cards::effect::Effect;
use mtg_cards::value::CastWay;
use mtg_core::ids::ObjectId;

use super::queue::{PendingTrigger, removing};
use crate::answers::Outcome;
use crate::choose::{YesNoChoice, YesNoOptions};
use crate::decision::{Decision, DecisionKind};
use crate::events::Event;
use crate::state::GameState;
use crate::zones::Zone;

/// Whether `rules` are those of the trigger miracle adds.
fn of_miracle(rules: &Ability) -> bool {
    rules.effects().iter().any(|effect| {
        matches!(
            effect,
            Effect::CastFromZone {
                way: Some(CastWay::Miracle),
                ..
            }
        )
    })
}

/// Whether `entry` waits for the reveal of the card that triggered, which is still in the hand it was drawn into.
fn unrevealed(state: &GameState, entry: &PendingTrigger) -> bool {
    !entry.mp5_revealed
        && of_miracle(entry.rules())
        && state.object(entry.trigger().source.id).is_some_and(|card| {
            card.reference() == entry.trigger().source && matches!(card.zone(), Zone::Hand(_))
        })
}

/// The first trigger whose card its owner has not been asked to reveal.
fn waiting(state: &GameState) -> Option<&PendingTrigger> {
    // The triggers of a crowd share their rules, which are then read once.
    let mut plain: Option<&Ability> = None;
    state
        .pending_triggers()
        .iter()
        .map(|entry| &**entry)
        .filter(|entry| {
            let known = plain.is_some_and(|rules| std::ptr::eq(rules, entry.rules()));
            let miracle = !known && of_miracle(entry.rules());
            if !miracle {
                plain = Some(entry.rules());
            }
            miracle
        })
        .find(|entry| unrevealed(state, entry))
}

/// The question whether to reveal the card, if one waits.
pub(super) fn decision(state: &GameState) -> Option<Decision> {
    let trigger = waiting(state)?.trigger();
    let card = state.object(trigger.source.id)?;
    Some(Decision {
        player: trigger.controller,
        kind: DecisionKind::YesNo(YesNoOptions::new(
            card.id(),
            format!("Reveal {} for its miracle?", card.card().name),
        )),
    })
}

/// Whether a yes-or-no question outside any resolution is this one.
pub(crate) fn asks(state: &GameState, options: &YesNoOptions) -> bool {
    waiting(state).is_some_and(|entry| entry.trigger().source.id == options.source)
}

/// The answer: one reveal serves every miracle the card has, and without it none of them triggered.
pub(crate) fn answer(state: &GameState, options: &YesNoOptions, choice: YesNoChoice) -> Outcome {
    let Some(card) = state.object(options.source) else {
        return Outcome::Events(Vec::new());
    };
    if choice.0 {
        return Outcome::Events(vec![Event::Revealed(crate::library::Revealed {
            player: card.owner(),
            cards: vec![card.id()],
        })]);
    }
    Outcome::Events(
        state
            .pending_triggers()
            .iter()
            .filter(|entry| entry.trigger().source.id == card.id() && unrevealed(state, entry))
            .map(|entry| removing(entry))
            .collect(),
    )
}

/// Marks the triggers of the cards revealed: they go on the stack without another question.
pub(crate) fn fold_revealed(state: &mut GameState, cards: &[ObjectId]) {
    for entry in &mut state.pending_triggers {
        if cards.contains(&entry.trigger.source.id) {
            Arc::make_mut(entry).mp5_revealed = true;
        }
    }
}

/// The drawn card whose miracle `event` puts in the queue or takes out of it while it is not revealed, read from the
/// queue in `state`: the state after an ability triggered, the state before a trigger is removed. Who cannot identify
/// that card is not to learn that anything triggered.
pub fn unrevealed_miracle(state: &GameState, event: &Event) -> Option<ObjectId> {
    let (source, ability, origin) = match event {
        Event::AbilityTriggered(t) => (t.source, t.ability, t.origin),
        Event::TriggerRemoved {
            source,
            ability,
            origin,
            ..
        } => (*source, *ability, *origin),
        _ => return None,
    };
    state
        .pending_triggers()
        .iter()
        .any(|entry| {
            let t = entry.trigger();
            (t.source, t.ability, t.origin) == (source, ability, origin) && unrevealed(state, entry)
        })
        .then_some(source.id)
}
