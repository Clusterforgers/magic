//! zm1: the wordings of moves the other writers do not word: the cards exiled with ~ put into their owners' hands or
//! onto the battlefield ("put each card exiled with it into its owner's hand", "return all cards exiled with ~ to the
//! battlefield under their owners' control", "each player returns to the battlefield all cards they own exiled with
//! it"), the card itself returned tapped or transformed ("return it to the battlefield transformed under your
//! control", "put this card from your graveyard onto the battlefield transformed") and the card a flicker returns ("it"
//! or "that card", "them" or "those cards"). A card put onto the battlefield without a controller named enters under
//! the control of the player who puts it there (CR 110.2a); one returned "under its owner's control" or put there from
//! its owner's graveyard by its owner enters under its owner's.

use crate::ability::Ability;
use crate::compile::read::distinct::Distinct as _;
use crate::effect::{Destination, Effect};
use crate::refs::{Pred, Ref, Selector, ZoneKind};
use crate::seek::Seek as _;
use crate::value::Amount;

/// The kind of the cards exiled with ~ a selector names, before "exiled with": "card", "creature card", "permanent
/// card"; `None` for any other selector.
fn zm1_exiled_kind(selector: &Selector) -> Option<&'static str> {
    let mut rest: Vec<&Pred> = selector.0.iter().collect();
    for needed in [Pred::ExiledWith(Ref::This), Pred::In(ZoneKind::Exile)] {
        let at = rest.iter().position(|pred| **pred == needed)?;
        rest.remove(at);
    }
    match rest.as_slice() {
        [] => Some("card"),
        [Pred::Type(mtg_core::card::CardType::Creature)] => Some("creature card"),
        [Pred::AnyOf(kinds)] if zm1_permanent_kinds(kinds) => Some("permanent card"),
        _ => None,
    }
}

/// Whether the alternatives are the permanent types: artifact, battle, creature, enchantment, land, planeswalker.
fn zm1_permanent_kinds(kinds: &[Pred]) -> bool {
    use mtg_core::card::CardType;
    let permanents = [
        CardType::Artifact,
        CardType::Battle,
        CardType::Creature,
        CardType::Enchantment,
        CardType::Land,
        CardType::Planeswalker,
    ];
    kinds.len() == permanents.len()
        && permanents
            .iter()
            .all(|kind| kinds.contains(&Pred::Type(*kind)))
}

/// The one wording the writer gives a move the other writers do not word.
pub(super) fn zm1_move_text(effect: &Effect) -> Option<String> {
    zm1_move_phrases(effect).into_iter().next()
}

/// The wordings of a move the other writers do not word, the first the one the writer gives; empty for any other move.
pub(super) fn zm1_move_phrases(effect: &Effect) -> Vec<String> {
    let Effect::Move { what, to, .. } = effect else {
        return Vec::new();
    };
    match (what, to) {
        (Ref::Each(selector), to) => zm1_exiled_with(selector, to).unwrap_or_default(),
        (Ref::This, Destination::Battlefield { .. }) => zm1_itself(to),
        _ => Vec::new(),
    }
}

/// The wordings of the move of the cards exiled with ~ to their owners' hands or onto the battlefield.
#[allow(clippy::too_many_lines)] // one arm for every shape
fn zm1_exiled_with(selector: &Selector, to: &Destination) -> Option<Vec<String>> {
    let kind = zm1_exiled_kind(selector)?;
    let mut phrases = Vec::new();
    for with in ["~", "it"] {
        let each = format!("each {kind} exiled with {with}");
        let all = format!("all {kind}s exiled with {with}");
        let the = format!("the {kind}s exiled with {with}");
        match to {
            Destination::Hand => {
                phrases.push(format!("put {each} into its owner's hand"));
                phrases.push(format!("put {all} into their owners' hands"));
                phrases.push(format!("put {all} into their owner's hand"));
                phrases.push(format!("put {the} into their owners' hands"));
                phrases.push(format!("put {the} into their owner's hand"));
                phrases.push(format!("return {each} to its owner's hand"));
                phrases.push(format!("return {all} to their owners' hands"));
            }
            Destination::Battlefield {
                tapped: false,
                under,
                transformed: false,
                counters,
            } if counters.is_empty() => match under {
                Some(Ref::You) => {
                    phrases.push(format!(
                        "return {each} to the battlefield under your control"
                    ));
                    phrases.push(format!(
                        "return {all} to the battlefield under your control"
                    ));
                    phrases.push(format!(
                        "return {the} to the battlefield under your control"
                    ));
                    phrases.push(format!(
                        "put {each} onto the battlefield under your control"
                    ));
                    phrases.push(format!("put {all} onto the battlefield under your control"));
                    phrases.push(format!("put {each} onto the battlefield"));
                    phrases.push(format!("put {all} onto the battlefield"));
                }
                None => {
                    phrases.push(format!(
                        "return {each} to the battlefield under its owner's control"
                    ));
                    phrases.push(format!(
                        "return {all} to the battlefield under their owners' control"
                    ));
                    phrases.push(format!(
                        "return {the} to the battlefield under their owners' control"
                    ));
                    phrases.push(format!(
                        "put {each} onto the battlefield under its owner's control"
                    ));
                    phrases.push(format!(
                        "put {all} onto the battlefield under their owners' control"
                    ));
                    phrases.push(format!(
                        "put {each} onto the battlefield under the control of that card's owner"
                    ));
                    phrases.push(format!(
                        "each player returns to the battlefield all {kind}s they own exiled with {with}"
                    ));
                }
                _ => return None,
            },
            _ => return None,
        }
    }
    // The cards an earlier step exiled are "the exiled card" or "the exiled cards".
    if kind == "card" {
        let (one, many) = zm1_the_exiled(to);
        for phrase in one.into_iter().chain(many) {
            if !phrases.iter().any(|known| known == phrase) {
                phrases.push(phrase.to_owned());
            }
        }
    }
    Some(phrases)
}

/// The move of the cards an earlier step exiled, as one card and as several.
fn zm1_the_exiled(to: &Destination) -> ([&'static str; 2], [&'static str; 2]) {
    match to {
        Destination::Hand => (
            [
                "put the exiled card into its owner's hand",
                "return the exiled card to its owner's hand",
            ],
            [
                "put the exiled cards into their owners' hands",
                "return the exiled cards to their owner's hand",
            ],
        ),
        Destination::Battlefield { under: None, .. } => (
            [
                "return the exiled card to the battlefield under its owner's control",
                "put the exiled card onto the battlefield under its owner's control",
            ],
            [
                "return the exiled cards to the battlefield under their owners' control",
                "put the exiled cards onto the battlefield under their owners' control",
            ],
        ),
        _ => (
            ["return the exiled card to the battlefield under your control"; 2],
            ["return the exiled cards to the battlefield under your control"; 2],
        ),
    }
}

/// The wordings of the card itself returned to the battlefield tapped or transformed: "return it to the battlefield
/// tapped", "return ~ to the battlefield transformed under your control", "put ~ from your graveyard onto the
/// battlefield transformed".
fn zm1_itself(to: &Destination) -> Vec<String> {
    let Destination::Battlefield {
        tapped,
        under,
        transformed,
        counters,
    } = to
    else {
        return Vec::new();
    };
    if !counters.is_empty() || *tapped == *transformed {
        return Vec::new();
    }
    let how = if *tapped { "tapped" } else { "transformed" };
    let mut phrases = Vec::new();
    match under {
        Some(Ref::You) => {
            for card in ["it", "~"] {
                phrases.push(format!(
                    "return {card} to the battlefield {how} under your control"
                ));
                phrases.push(format!("return {card} to the battlefield {how}"));
            }
        }
        // The owner puts the card from their own graveyard: an ability that works from there.
        None => {
            phrases.push(format!(
                "return ~ from your graveyard to the battlefield {how}"
            ));
            phrases.push(format!(
                "put ~ from your graveyard onto the battlefield {how}"
            ));
        }
        _ => {}
    }
    phrases
}

/// Adds the other wordings of each move the ability's wordings already word one way, and the other words of the card
/// a flicker returns.
pub(super) fn zm1_move_wordings(ability: &Ability, texts: &mut Vec<String>) {
    let effects = ability.effects();
    let mut pairs: Vec<Vec<String>> = effects
        .iter()
        .map(zm1_move_phrases)
        .filter(|phrases| !phrases.is_empty())
        .collect();
    // One card is "that card" or "it", more are "those cards" or "them" under "their owners'" or "their owner's" control.
    match zm1_flickers(ability) {
        Some(true) => pairs.push(vec![
            ", then return that card to the battlefield".to_owned(),
            ", then return it to the battlefield".to_owned(),
        ]),
        Some(false) => {
            pairs.push(vec![
                ", then return those cards to the battlefield".to_owned(),
                ", then return them to the battlefield".to_owned(),
            ]);
            pairs.push(vec![
                " under their owners' control".to_owned(),
                " under their owner's control".to_owned(),
            ]);
        }
        None => {}
    }
    for phrases in pairs {
        let mut found = Vec::new();
        for text in texts.iter() {
            for phrase in &phrases {
                for (from, capital) in [(phrase.clone(), false), (zm1_capital(phrase), true)] {
                    if !text.contains(&from) {
                        continue;
                    }
                    for other in phrases.iter().filter(|other| *other != phrase) {
                        let other = if capital {
                            zm1_capital(other)
                        } else {
                            other.clone()
                        };
                        found.push(text.swap_once(&from, &other));
                    }
                }
            }
        }
        texts.add_new(found);
    }
}

/// Whether the effects exile the first target and return it to the battlefield: `Some(true)` when the target is at most
/// one card, `Some(false)` when it may be more.
fn zm1_flickers(ability: &Ability) -> Option<bool> {
    let flickers = ability.effects().windows(2).any(|pair| {
        matches!(pair, [
            Effect::Exile {
                what: Ref::Target(0),
                bind: Some(exiled),
                duration: None,
            },
            Effect::Move {
                what: Ref::Bound(moved),
                to: Destination::Battlefield { .. },
                ..
            },
        ] if exiled == moved)
    });
    flickers.then_some(())?;
    let most = ability.targets().first()?.bounds.max.clone();
    Some(most == Some(Amount::one()))
}

/// The phrase with its first letter capital, as a sentence opens with it.
fn zm1_capital(phrase: &str) -> String {
    let mut chars = phrase.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}
