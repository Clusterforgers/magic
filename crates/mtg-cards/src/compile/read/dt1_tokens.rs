//! Token counts and kinds the core writers leave out (dt1): tokens "for each" counter on the card or on the creature a
//! trigger is about, each color of mana spent and each creature that died this turn ("for each Zubera that died this
//! turn", "for each nontoken creature you controlled that died this turn").

use super::selectors::{Form, phrase_text};
use crate::ability::Ability;
use crate::effect::Effect;
use crate::refs::{Pred, Ref, Selector};
use crate::value::{Amount, TallyEvent};

/// Whether the tokens an effect creates are counted by something a card words "a token for each ...", beyond the
/// counts `wording_choices` names itself.
pub(super) fn dt1_counted_per(effect: &Effect) -> bool {
    matches!(
        effect,
        Effect::CreateToken {
            count: Amount::AnyCounters(_) | Amount::ColorsSpent,
            ..
        }
    )
}

/// What one counted thing is after "for each", for the counts `for_each_text` leaves out.
pub(super) fn dt1_each_text(counted: &Amount) -> Option<String> {
    match counted {
        // "for each counter on that creature" (Sporogenesis: "for each fungus counter on that creature").
        Amount::AnyCounters(Ref::Triggering) => Some("counter on that creature".to_owned()),
        Amount::Counters {
            on: Ref::Triggering,
            counter,
        } => Some(format!(
            "{} counter on that creature",
            super::counters::kind_text(counter)?
        )),
        // Converge: "for each color of mana spent to cast this spell".
        Amount::ColorsSpent => Some("color of mana spent to cast this spell".to_owned()),
        Amount::Tally {
            event: TallyEvent::Died,
            who: Ref::EachPlayer,
            filter,
        } => died_one(filter),
        _ => None,
    }
}

/// One permanent of a filter that died this turn: "Zubera that died this turn", "nontoken creature you controlled that
/// died this turn"; a creature dies (CR 700.4), only a filter that names creatures says so.
fn died_one(filter: &Selector) -> Option<String> {
    let creature = filter.0.iter().any(|pred| {
        matches!(
            pred,
            Pred::Type(mtg_core::card::CardType::Creature) | Pred::Subtype(_)
        )
    });
    creature.then_some(())?;
    let one = phrase_text(filter, Form::Count)?;
    let one = one.replace(" you control", " you controlled");
    Some(format!("{one} that died this turn"))
}

/// The wordings the token writers add to an ability's: see [`dt1_counter_pronouns`].
pub(super) fn dt1_token_wordings(ability: &Ability, texts: &mut Vec<String>) {
    let counts_counters = ability.effects().iter().any(|effect| {
        matches!(
            effect,
            Effect::CreateToken {
                count: Amount::AnyCounters(_) | Amount::Counters { .. },
                ..
            }
        )
    });
    if counts_counters {
        dt1_counter_pronouns(texts);
    }
    let counted = ability.effects().iter().any(|effect| {
        matches!(effect, Effect::CreateToken { count, .. } if !matches!(count, Amount::Fixed(_) | Amount::X))
    });
    if counted {
        dt1_each_first(texts);
    }
}

/// The wordings with the count first: "for each nontoken creature you controlled that died this turn, create a 2/2
/// black Zombie creature token." for "create a 2/2 black Zombie creature token for each ...".
fn dt1_each_first(texts: &mut Vec<String>) {
    let more: Vec<String> = texts
        .iter()
        .filter_map(|text| {
            let (start, capital) = match (text.find("create "), text.find("Create ")) {
                (Some(low), Some(high)) => (low.min(high), high < low),
                (Some(low), None) => (low, false),
                (None, Some(high)) => (high, true),
                (None, None) => return None,
            };
            let (head, rest) = text.split_at(start);
            let end = rest.find('.')?;
            let (sentence, tail) = rest.split_at(end);
            (!sentence.contains('"')).then_some(())?;
            let (made, each) = sentence.split_once(" for each ")?;
            let made = made.strip_prefix(if capital { "Create " } else { "create " })?;
            let lead = if capital { "For each" } else { "for each" };
            Some(format!("{head}{lead} {each}, create {made}{tail}"))
        })
        .filter(|text| !texts.contains(text))
        .collect();
    texts.extend(more);
}

/// The other wordings of a text that makes tokens for each counter: "for each counter on it" for the card in its own
/// trigger, and "for each fungus counter on it" for the creature the trigger is about.
fn dt1_counter_pronouns(texts: &mut Vec<String>) {
    let more: Vec<String> = texts
        .iter()
        .filter_map(|text| {
            let at = text.find("for each ")?;
            let (head, tail) = text.split_at(at);
            [" counter on ~", " counter on that creature"]
                .iter()
                .find(|from| tail.contains(**from))
                .map(|from| format!("{head}{}", tail.replacen(from, " counter on it", 1)))
        })
        .filter(|text| !texts.contains(text))
        .collect();
    texts.extend(more);
}
