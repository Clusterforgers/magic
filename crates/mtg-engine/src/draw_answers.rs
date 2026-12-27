//! Draw answers: whether all a player could answer with is a card-draw ability of their board that waits without loss.
//!
//! A Clue or a Mind Stone draws the same card before and after another seat's spell, so the server need not stop its
//! controller for it. The question stays wherever waiting loses something: [`only_waiting_draws`] plays the top object of
//! the stack out on a copy of the state (the engine's own resolution, as the stack forecast does) and says no when one of
//! the abilities is gone or cannot be used after it (its source destroyed, exiled, tapped or taken, its mana gone, its
//! activation forbidden, its controller out of the game) and when the public state does not decide what the object does. It
//! never reads a hidden card. An attack of another seat is judged alike: the damage of the attackers as they stand is
//! played out, and the seat is asked when it would lose the draw or the game to it.

use mtg_cards::ability::{Ability, Activators, Timing};
use mtg_cards::cost::CostItem;
use mtg_cards::effect::Effect;
use mtg_core::ids::PlayerId;

use crate::abilities::AbilityRef;
use crate::ability_reader;
use crate::characteristics::controller_of_object;
use crate::decision::PriorityOptions;
use crate::forecast;
use crate::priority::abilities_now;
use crate::stack_forecast;
use crate::state::GameState;
use crate::zones::Zone;

/// Whether everything `player` can do now is draw cards with abilities of their own permanents, all of them still
/// there to use once the object on top of the stack has resolved or, with none, once the damage of the declared
/// attackers has been dealt.
pub fn only_waiting_draws(state: &GameState, player: PlayerId, options: &PriorityOptions) -> bool {
    if !only_draws(state, player, options) {
        return false;
    }
    let after = if state.stack().is_empty() {
        forecast::after_combat(state)
    } else {
        stack_forecast::after_top(state)
    };
    let Some(after) = after else {
        return false;
    };
    let (later, _) = abilities_now(&after, player);
    after.is_alive(player) && answers(state, options).all(|ability| later.contains(&ability))
}

/// Whether `player` can draw a card now with an ability of a permanent they control.
pub fn can_draw(state: &GameState, player: PlayerId, options: &PriorityOptions) -> bool {
    answers(state, options).any(|ability| draws(state, player, ability))
}

/// Whether `player` can do something now and every such thing is a card-draw ability of a permanent they control.
fn only_draws(state: &GameState, player: PlayerId, options: &PriorityOptions) -> bool {
    let nothing_else = options.playable_lands.is_empty()
        && options.castable.is_empty()
        && options.suspendable.is_empty()
        && options.foretellable.is_empty()
        && options.plottable.is_empty()
        && options.r120_discardable.is_empty()
        && options.turnable.is_empty()
        && options.unlockable.is_empty()
        && options.endable.is_empty()
        && options.r114_payable.is_empty()
        && options.ignorable.is_empty()
        && options.faces.is_empty()
        && !options.companion;
    nothing_else
        && options.can_act
        && can_draw(state, player, options)
        && answers(state, options).all(|ability| draws(state, player, ability))
}

/// The abilities offered that are answers: all but those that only add mana to a payment.
fn answers(state: &GameState, options: &PriorityOptions) -> impl Iterator<Item = AbilityRef> {
    options
        .abilities
        .iter()
        .copied()
        .filter(|ability| !crate::payment_mana(state, *ability))
}

/// Whether `ability` belongs to a permanent of `player` and does nothing but draw them cards.
fn draws(state: &GameState, player: PlayerId, ability: AbilityRef) -> bool {
    state.object(ability.object).is_some_and(|object| {
        object.zone() == Zone::Battlefield && controller_of_object(state, object) == player
    }) && ability_reader::ability(state, ability).is_some_and(|rules| only_draws_cards(&rules))
}

/// Whether `rules` only draws its controller cards, for mana, `{T}`, life beside `{T}` or its own permanent.
fn only_draws_cards(rules: &Ability) -> bool {
    let Ability::Activated {
        cost,
        timing: Timing::Instant,
        by: Activators::Controller,
        targets,
        effects,
        ..
    } = rules
    else {
        return false;
    };
    let taps = cost.0.contains(&CostItem::Tap);
    let plain = cost.0.iter().all(|item| match item {
        CostItem::Mana(_) | CostItem::Tap | CostItem::SacrificeSelf => true,
        // Life for any number of cards is a real answer; life for one card a turn is not.
        CostItem::PayLife(_) => taps,
        _ => false,
    });
    plain
        && targets.is_empty()
        && !effects.is_empty()
        && effects
            .iter()
            .all(|effect| matches!(effect, Effect::Draw { who, .. } if who.is_you()))
}
