//! Loyalty abilities at instant speed: "you may activate loyalty abilities of ~ on any player's turn any time you could
//! cast an instant", of the card itself for good, and of the planeswalkers a phrase names, for good or for a turn.

use mtg_core::card::CardType;

use super::selectors::{Form, phrase_text};
use crate::ability::{Ability, ActivationKind};
use crate::effect::Effect;
use crate::modify::{Duration, GameRule};
use crate::refs::{Pred, Selector};

/// The permission for the permanents `whose` names.
fn permission(whose: &str) -> String {
    format!(
        "you may activate loyalty abilities of {whose} on any player's turn any time you could cast an instant"
    )
}

/// The planeswalkers the selector names; nothing for a group that is not of planeswalkers.
fn planeswalkers(what: &Selector) -> Option<String> {
    what.0
        .contains(&Pred::Type(CardType::Planeswalker))
        .then_some(())?;
    phrase_text(what, Form::All)
}

/// The sentences of an ability that opens loyalty abilities at instant speed, without the period.
pub(super) fn clread27_loyalty_texts(ability: &Ability) -> Vec<String> {
    match ability {
        Ability::InstantActivation {
            kind: ActivationKind::Loyalty,
            condition: None,
        } => vec![permission("~")],
        _ => Vec::new(),
    }
}

/// The sentence of the permission a rule gives for good, without the period.
pub(super) fn clread27_loyalty_rule(rule: &GameRule) -> Option<String> {
    let GameRule::Clread13LoyaltyAnyTimeOf(what) = rule else {
        return None;
    };
    Some(permission(&planeswalkers(what)?))
}

/// The sentence of the permission for a turn, without the period.
pub(super) fn clread27_loyalty_effect(effect: &Effect) -> Option<String> {
    let Effect::Rule {
        rule,
        duration: Duration::UntilEndOfTurn,
    } = effect
    else {
        return None;
    };
    Some(format!(
        "until end of turn, {}",
        clread27_loyalty_rule(rule)?
    ))
}
