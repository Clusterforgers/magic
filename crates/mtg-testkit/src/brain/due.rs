//! What is set for a player's coming turns and shows on no permanent: a turn they take on top, a turn they skip, and a
//! game they lose at a step to come (Final Fortune, Glorious End).

use mtg_cards::ability::Ability;
use mtg_cards::effect::Effect;
use mtg_cards::modify::{Duration, Prohibited};
use mtg_cards::refs::Ref;
use mtg_core::ids::PlayerId;
use mtg_engine::choose::Target;
use mtg_engine::rules::{Rule as GameRule, RuleEffect};
use mtg_engine::state::GameState;

use super::knobs::{Rule, follows};

/// What a turn is worth: the card drawn, what its mana puts into play and its attack.
const TURN: f64 = 7.0;
/// What a loss costs that is set for a step to come: more than any position, less than the loss itself, since the game
/// may be won before.
const SET_LOSS: f64 = 200.0;

/// What the coming turns of `player` add to a position's worth for them.
pub fn worth(state: &GameState, player: PlayerId) -> f64 {
    if !follows(Rule::Due) {
        return 0.0;
    }
    let skipped = state
        .rule_effects()
        .iter()
        .filter(|effect| skips(effect, player));
    let turns = |n: usize| TURN * f64::from(u32::try_from(n).unwrap_or(u32::MAX));
    let lost = if loses(state, player) { SET_LOSS } else { 0.0 };
    turns(on_top(state, player)) - turns(skipped.count()) - lost
}

/// How many turns on top wait for `player`: they outlast the turn. A turn to skip is no such gain, and what it bought may
/// be gone as the turn ends.
pub fn on_top(state: &GameState, player: PlayerId) -> usize {
    let theirs = state
        .extra_turns()
        .iter()
        .filter(|turn| turn.player == player);
    if follows(Rule::Due) {
        theirs.count()
    } else {
        0
    }
}

/// How far the game is off its round since turn `number` of `active` with `seats` players left. A look some turns ahead
/// goes that many turns further, so that it ends with the same seat whether a turn was added, skipped or neither.
pub fn beyond(state: &GameState, (number, active, seats): (u32, PlayerId, usize)) -> u32 {
    if state.turn().number() == number {
        return 0;
    }
    let round = state.turn_order_from(active);
    let place = round.iter().position(|id| *id == state.turn().active());
    let (true, Some(place)) = (
        follows(Rule::Due) && state.teams().is_none() && round.len() == seats,
        place,
    ) else {
        return 0;
    };
    let seats = u32::try_from(seats).unwrap_or(1).max(1);
    let place = u32::try_from(place).unwrap_or(0);
    let turns = state.turn().number().saturating_sub(number);
    (turns + seats - place) % seats
}

/// Whether the rule makes `player` skip one turn.
fn skips(effect: &RuleEffect, player: PlayerId) -> bool {
    effect.duration == Duration::UntilTurnSkipped
        && matches!(&effect.rule, GameRule::Cant { who, action }
            if **action == Prohibited::SkipTurn && who.contains(&Target::Player(player)))
}

/// Whether a trigger that waits, or the end of an extra turn, makes `player` lose the game whatever they do.
fn loses(state: &GameState, player: PlayerId) -> bool {
    let waits = state.delayed().iter().any(|trigger| {
        trigger.controller() == player
            && matches!(trigger.rules(), Ability::Triggered { effects, .. } if names_a_loss(effects))
    });
    waits
        || state.extra_turns().iter().any(|turn| {
            let end = turn.r6703_end.as_ref();
            end.is_some_and(|end| end.controller == player && names_a_loss(&end.effects))
        })
}

/// Whether the effects make their controller lose the game with nothing to pay for it, at once or by a trigger they set
/// up.
fn names_a_loss(effects: &[Effect]) -> bool {
    effects.iter().any(|effect| match effect {
        Effect::LoseGame { who } => who.is_you() || matches!(who, Ref::ControllerOf(_)),
        Effect::DelayedTrigger { effects, .. } => names_a_loss(effects),
        _ => false,
    })
}
