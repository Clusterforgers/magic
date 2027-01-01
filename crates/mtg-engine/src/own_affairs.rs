//! Own affairs: whether the spell or ability on top of the stack does nothing but handle its controller's own cards and
//! life, so that no other player loses anything to it.
//!
//! A scry, a draw or a search has no forecast (`stack_forecast`), since a hidden card or a choice decides it. What it
//! can do to others is told by its rules all the same: nothing. A card found may reach the battlefield only where the
//! search is for lands. Every branch of a choice or a condition counts. An effect that is not listed, or one that
//! names other players, is no affair of its controller alone. To the controller it is one that may matter: a fetch
//! before a draw shuffles the library, so their own object is never told here.

use mtg_cards::cost::CostItem;
use mtg_cards::effect::{Destination, Effect};
use mtg_core::card::CardType;
use mtg_core::ids::PlayerId;

use crate::ability_reader;
use crate::draw_answers::finds_lands;
use crate::object::{GameObject, ObjectKind};
use crate::own_answers::{is_found, is_of_the_library, names};
use crate::state::GameState;

/// What names other players in the rules of an effect.
const OTHERS: [&str; 5] = [
    "Opponents",
    "Opponent",
    "OpponentsOf",
    "EachPlayer",
    "R6501PlayersFromYou",
];

/// What reads a creature's size or keywords in the rules of an effect.
const FIGHTERS: [&str; 6] = [
    "Power",
    "Toughness",
    "BasePower",
    "BaseToughness",
    "Ability",
    "HasAbility",
];

/// Whether the object on top of the stack is not `player`'s and handles its controller's own cards and life alone.
pub(crate) fn top_is_own_affair(state: &GameState, player: PlayerId) -> bool {
    top_effects(state, player).is_some_and(|effects| is_own_affair(&effects))
}

/// The same for an object that reads no creature's size or keywords either.
pub(crate) fn top_reads_no_fighter(state: &GameState, player: PlayerId) -> bool {
    top_effects(state, player)
        .is_some_and(|effects| is_own_affair(&effects) && !names(&*effects, &FIGHTERS))
}

/// What the top object, unless it is `player`'s, does as it resolves: an ability, or an instant or sorcery whose card has no hand-written part.
fn top_effects(state: &GameState, player: PlayerId) -> Option<Vec<Effect>> {
    let top = state.object(*state.stack().last()?)?;
    if top.controller() == player {
        return None;
    }
    if let Some(ability) = top.ability() {
        return Some(ability.rules().effects().to_vec());
    }
    let brief = |top: &GameObject| {
        top.card().types.contains(&CardType::Instant)
            || top.card().types.contains(&CardType::Sorcery)
    };
    if top.kind() == ObjectKind::Ability || !brief(top) || !top.card().manual.is_empty() {
        return None;
    }
    // Everything the card says counts: what it does as it is cast or from another zone is no reason to be sure.
    let mut effects = Vec::new();
    for rule in ability_reader::printed_rules(top.card()) {
        effects.extend_from_slice(rule.effects());
    }
    Some(effects)
}

/// Whether `effects` do nothing but handle their controller's own cards and life.
fn is_own_affair(effects: &[Effect]) -> bool {
    let lands = lands_alone(effects);
    !effects.is_empty() && !names(effects, &OTHERS) && all(effects, lands)
}

/// Whether every one of `effects` is its controller's own affair; `lands` when all that is searched for is lands.
fn all(effects: &[Effect], lands: bool) -> bool {
    effects.iter().all(|effect| one(effect, lands))
}

fn one(effect: &Effect, lands: bool) -> bool {
    match effect {
        Effect::Draw { who, .. }
        | Effect::Scry { who, .. }
        | Effect::Surveil { who, .. }
        | Effect::LookAtTop { who, .. }
        | Effect::Mill { who, .. }
        | Effect::Shuffle { who }
        | Effect::GainLife { who, .. }
        | Effect::LoseLife { who, .. }
        | Effect::Discard { who, by: None, .. }
        | Effect::Search { who, of: None, .. } => who.is_you(),
        Effect::Choose { who, from, .. } => {
            who.is_you() && (is_found(from) || is_of_the_library(from))
        }
        Effect::Reveal { what } => is_found(what),
        Effect::Move { what, to, .. } => {
            is_found(what)
                && match to {
                    Destination::Hand | Destination::Library { .. } | Destination::Graveyard => {
                        true
                    }
                    Destination::Battlefield { under: None, .. } => lands,
                    _ => false,
                }
        }
        Effect::May { who, effects, .. } => who.is_you() && all(effects, lands),
        Effect::Together { effects } => all(effects, lands),
        Effect::If {
            then, otherwise, ..
        } => all(then, lands) && all(otherwise, lands),
        Effect::Pay {
            who,
            cost,
            paid,
            unpaid,
            ..
        } => {
            who.is_you()
                && cost.0.iter().all(|item| matches!(item, CostItem::Mana(_)))
                && all(paid, lands)
                && all(unpaid, lands)
        }
        _ => false,
    }
}

/// Whether `effects` search, for lands alone, and take cards from nowhere else.
fn lands_alone(effects: &[Effect]) -> bool {
    let mut found = false;
    walk(effects, &mut |effect| match effect {
        Effect::Search { filter, .. } => {
            found = true;
            finds_lands(filter)
        }
        Effect::Choose { from, .. } => is_found(from),
        Effect::LookAtTop { .. } | Effect::Mill { .. } => false,
        Effect::Draw { bind, .. } | Effect::Discard { bind, .. } => bind.is_none(),
        _ => true,
    }) && found
}

/// Whether `holds` is true of each of `effects` and of those inside them.
fn walk(effects: &[Effect], holds: &mut impl FnMut(&Effect) -> bool) -> bool {
    effects.iter().all(|effect| {
        holds(effect)
            && match effect {
                Effect::May { effects, .. } | Effect::Together { effects } => walk(effects, holds),
                Effect::If {
                    then, otherwise, ..
                } => walk(then, holds) && walk(otherwise, holds),
                Effect::Pay { paid, unpaid, .. } => walk(paid, holds) && walk(unpaid, holds),
                _ => true,
            }
    })
}
