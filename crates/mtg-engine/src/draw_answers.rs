//! Draw answers: whether all a player could answer with is a card-draw ability of their board that waits without loss, or
//! an ability that would change nothing.
//!
//! A Clue or a Mind Stone draws the same card before and after another seat's spell, so the server need not stop its
//! controller for it. The question stays wherever waiting loses something: [`only_waits`] plays the top object of
//! the stack out on a copy of the state (the engine's own resolution, as the stack forecast does) and says no when one of
//! the abilities is gone or cannot be used after it (its source destroyed, exiled, tapped or taken, its mana gone, its
//! activation forbidden, its controller out of the game) and when the public state does not decide what the object does. It
//! never reads a hidden card. An attack of another seat is judged alike: the damage of the attackers as they stand is
//! played out, and the seat is asked when it would lose the draw or the game to it.
//!
//! An ability that matters in combat alone waits like a draw while another seat's object is on the stack in a main phase
//! (`combat_answers.rs`).
//!
//! An ability that puts counters on, destroys or changes each of a set of objects ("each green creature that entered this turn")
//! does nothing while no object is in the set, whatever happens next: used now it would resolve first and find none. It
//! never keeps the question ([`does_nothing`]).

use mtg_cards::ability::{Ability, Activators, Timing};
use mtg_cards::cost::CostItem;
use mtg_cards::effect::Effect;
use mtg_cards::modify::Modification;
use mtg_cards::refs::{Pred, Ref, Selector};
use mtg_cards::value::Amount;
use mtg_core::ids::PlayerId;

use crate::abilities::AbilityRef;
use crate::ability_reader;
use crate::characteristics::{characteristics, controller_of_object};
use crate::combat_answers;
use crate::decision::PriorityOptions;
use crate::forecast;
use crate::priority::abilities_now;
use crate::resolve::Scope;
use crate::stack_forecast;
use crate::state::GameState;
use crate::zones::Zone;

/// Whether everything `player` can do now does nothing, draws cards or matters in combat alone, with abilities of their own
/// permanents, those that do something all still there to use once the object on top of the stack has resolved or, with none, once the damage of the
/// declared attackers has been dealt.
pub fn only_waits(state: &GameState, player: PlayerId, options: &PriorityOptions) -> bool {
    if !only_abilities(options) {
        return false;
    }
    let all: Vec<AbilityRef> = answers(state, options).collect();
    // A seat that can act in a way not told here is asked.
    if all.is_empty() {
        return false;
    }
    let useful: Vec<AbilityRef> = all
        .into_iter()
        .filter(|ability| !does_nothing(state, player, *ability))
        .collect();
    if useful.is_empty() {
        return true;
    }
    let later = |ability: &&AbilityRef| !draws(state, player, **ability);
    let fights: Vec<AbilityRef> = useful.iter().filter(later).copied().collect();
    if combat_answers::only_for_combat(state, player, &fights).len() != fights.len() {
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
    after.is_alive(player) && useful.iter().all(|ability| later.contains(ability))
}

/// Whether `player` can draw a card now with an ability of a permanent they control.
pub fn can_draw(state: &GameState, player: PlayerId, options: &PriorityOptions) -> bool {
    answers(state, options).any(|ability| draws(state, player, ability))
}

/// Whether the player can do something now and nothing of it but use abilities.
fn only_abilities(options: &PriorityOptions) -> bool {
    options.can_act
        && options.playable_lands.is_empty()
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
        && !options.companion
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

/// Whether `ability` is one of a permanent of `player`, for mana and `{T}` alone, whose every effect destroys, puts counters
/// on or gives keywords or power and toughness to each object of a set that holds none now. A creature's own `{T}` is a use of
/// its own, so an ability that taps a creature is left out.
fn does_nothing(state: &GameState, player: PlayerId, ability: AbilityRef) -> bool {
    let Some(source) = state.object(ability.object) else {
        return false;
    };
    if source.zone() != Zone::Battlefield || controller_of_object(state, source) != player {
        return false;
    }
    let Some(rules) = ability_reader::ability(state, ability) else {
        return false;
    };
    let Ability::Activated {
        cost,
        targets,
        effects,
        ..
    } = &*rules
    else {
        return false;
    };
    let creature = characteristics(state, ability.object).is_some_and(|looks| looks.is_creature());
    let costs_nothing_else = cost.0.iter().all(|item| match item {
        CostItem::Mana(_) => true,
        CostItem::Tap => !creature,
        _ => false,
    });
    let scope = Scope::announcing(state, player, source.reference());
    let finds_none = |what: &Ref| match what {
        Ref::Each(selector) => scope
            .matching(&whatever_x(selector))
            .is_ok_and(|found| found.is_empty()),
        _ => false,
    };
    costs_nothing_else
        && targets.is_empty()
        && !effects.is_empty()
        && effects.iter().all(|effect| match effect {
            Effect::PutCounters { on, .. } => finds_none(on),
            Effect::Destroy { what, .. } => finds_none(what),
            // Any other change can bind objects that come later ("creatures can't block this turn", CR 611.2c).
            Effect::Continuous { affected, mods, .. } => {
                finds_none(affected)
                    && mods.iter().all(|change| {
                        matches!(
                            change,
                            Modification::AddKeyword(_) | Modification::ModifyPT { .. }
                        )
                    })
            }
            _ => false,
        })
}

/// `selector` without what it compares with X: the objects it can find for any X ("each nonland permanent with mana
/// value X").
fn whatever_x(selector: &Selector) -> Selector {
    let compares_x = |pred: &Pred| matches!(pred, Pred::Compare { to: Amount::X, .. });
    Selector(
        selector
            .0
            .iter()
            .filter(|pred| !compares_x(pred))
            .cloned()
            .collect(),
    )
}
