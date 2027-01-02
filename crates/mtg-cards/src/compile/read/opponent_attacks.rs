//! An opponent's attack counted at you: "Whenever an opponent attacks with creatures, if two or more of those creatures
//! are attacking you and/or planeswalkers you control, ...". The event is the declaration of the opponent's attackers
//! (`GroupAttacks`), and the intervening "if" counts those attackers (`Ref::Triggering`) that attack you or a
//! planeswalker you control, as the ability triggers and again as it resolves (CR 603.4).

use mtg_core::card::CardType;

use super::amounts::count_word;
use super::tokens::Reader;
use crate::refs::{Pred, Ref, Selector};
use crate::trigger::TriggerPattern;
use crate::value::{Amount, Cmp, Condition};

/// "an opponent attacks with creatures", "... with one or more creatures": the creatures a player other than you
/// declares as attackers together, one or more of them.
pub(super) fn attacks_with(r: &mut Reader<'_>, by: &Ref) -> Option<TriggerPattern> {
    (*by != Ref::You).then_some(())?;
    r.need("with")?;
    r.words("one or more");
    r.need("creatures")?;
    Some(TriggerPattern::GroupAttacks {
        what: attackers(by),
        at_least: 1,
        as_one: false,
    })
}

/// The creatures the player controls, as attackers.
fn attackers(by: &Ref) -> Selector {
    Selector(vec![
        Pred::Type(CardType::Creature),
        Pred::ControlledBy(by.clone()),
    ])
}

/// The words after the number of the count.
const THOSE: &str = "or more of those creatures are attacking you and/or planeswalkers you control";

/// "two or more of those creatures are attacking you and/or planeswalkers you control": that many of the attackers of
/// the event attack you or your planeswalkers.
pub(super) fn those_attacking(r: &mut Reader<'_>) -> Option<Condition> {
    let number = (2..=10).find(|number| {
        count_word(*number).is_some_and(|count| r.r376_text(&format!("{count} {THOSE}")))
    })?;
    Some(those_count(number))
}

/// The count `those_attacking` reads.
fn those_count(number: u32) -> Condition {
    Condition::Compare {
        left: Amount::Count(Selector(vec![
            Pred::Is(Ref::Triggering),
            Pred::AttackingPlayerOrPlaneswalker(Ref::You),
        ])),
        op: Cmp::Ge,
        right: Amount::Fixed(i32::try_from(number).unwrap_or(i32::MAX)),
    }
}

/// The head of the trigger with its count: "Whenever an opponent attacks with creatures, if two or more of those
/// creatures are attacking you and/or planeswalkers you control,"; `None` for any other trigger or condition.
pub(super) fn head(when: &TriggerPattern, condition: Option<&Condition>) -> Option<String> {
    let TriggerPattern::GroupAttacks {
        what, at_least: 1, ..
    } = when
    else {
        return None;
    };
    let player = match what.0.as_slice() {
        [
            Pred::Type(CardType::Creature),
            Pred::ControlledBy(Ref::Opponents),
        ] => "an opponent",
        _ => return None,
    };
    let number = (2..=10).find(|number| condition == Some(&those_count(*number)))?;
    Some(format!(
        "Whenever {player} attacks with creatures, if {} {THOSE},",
        count_word(number)?
    ))
}
