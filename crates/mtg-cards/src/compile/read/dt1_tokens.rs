//! Token counts and kinds the core writers leave out (dt1): tokens "for each" counter on the card or on the creature a
//! trigger is about, each color of mana spent and each creature that died this turn ("for each Zubera that died this
//! turn", "for each nontoken creature you controlled that died this turn").

use super::dt1_damage::DT1_TAKE;
use super::selectors::{Form, phrase_text};
use crate::ability::Ability;
use crate::effect::{Effect, TokenRef};
use crate::keyword::Keyword;
use crate::refs::{Pred, Ref, Selector};
use crate::trigger::TriggerPattern;
use crate::value::{Amount, TallyEvent};
use mtg_core::card::CardType;
use serde_json::Value;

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
/// died this turn"; a creature dies (CR 700.4), only a filter that names creatures or a creature type says so.
fn died_one(filter: &Selector) -> Option<String> {
    let creature = filter.0.iter().any(|pred| match pred {
        Pred::Type(mtg_core::card::CardType::Creature) => true,
        Pred::Subtype(subtype) => subtype.is_creature_type(),
        _ => false,
    });
    creature.then_some(())?;
    let one = phrase_text(filter, Form::Count)?;
    let one = one.replace(" you control", " you controlled");
    Some(format!("{one} that died this turn"))
}

/// The wordings the token writers add to an ability's: see [`dt1_counter_pronouns`].
pub(super) fn dt1_token_wordings(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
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
    dt1_trigger_counters(ability, written, texts);
    dt1_spent_on_it(ability, texts);
    let counted = ability.effects().iter().any(|effect| {
        matches!(effect, Effect::CreateToken { count, .. } if !matches!(count, Amount::Fixed(_) | Amount::X))
    });
    if counted {
        dt1_each_first(texts);
    }
    let equipment = ability.effects().iter().any(|effect| {
        matches!(effect, Effect::CreateToken { token: TokenRef::Custom(spec), .. }
            if spec.abilities.iter().any(|found| matches!(found, Ability::Keyword(Keyword::Equip(_)))))
    });
    if equipment {
        dt1_equip_last(texts);
    }
}

/// The wordings of an Equipment token with its quoted abilities first and equip last, as cards print them: `with
/// "Equipped creature gets +1/+0" and equip {2}`, `with "Equipped creature gets +2/+0," "Whenever ...," and equip {2}`.
fn dt1_equip_last(texts: &mut Vec<String>) {
    let mut more = Vec::new();
    for text in texts.iter() {
        let Some((head, rest)) = text.split_once(" with equip ") else {
            continue;
        };
        let Some((cost, quoted)) = rest.split_once(" and \"") else {
            continue;
        };
        // The quoted abilities end the sentence: `"Equipped creature gets +1/+0.".` or `"... +1/+0."`.
        let Some(body) = quoted
            .strip_suffix(".\".")
            .or_else(|| quoted.strip_suffix(".\""))
        else {
            continue;
        };
        let parts: Vec<&str> = body.split(".\" and \"").collect();
        if parts.iter().any(|quote| quote.contains('"')) {
            continue;
        }
        let listed = match parts.as_slice() {
            [one] => format!("\"{one}\" and equip {cost}"),
            many => format!(
                "{} and equip {cost}",
                many.iter()
                    .map(|quote| format!("\"{quote},\""))
                    .collect::<Vec<_>>()
                    .join(" ")
            ),
        };
        more.push(format!("{head} with {listed}."));
    }
    for text in more {
        if !texts.contains(&text) {
            texts.push(text);
        }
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

/// The other wording of a text that makes tokens for each counter on the card in its own trigger: "for each counter on
/// it".
fn dt1_counter_pronouns(texts: &mut Vec<String>) {
    let more: Vec<String> = texts
        .iter()
        .filter_map(|text| {
            let at = text.find("for each ")?;
            let (head, tail) = text.split_at(at);
            tail.contains(" counter on ~").then(|| {
                format!(
                    "{head}{}",
                    tail.replacen(" counter on ~", " counter on it", 1)
                )
            })
        })
        .filter(|text| !texts.contains(text))
        .collect();
    texts.extend(more);
}

/// Tokens for each counter on the creature a dies or leaves trigger is about: "create a 1/1 green Saproling creature
/// token for each fungus counter on that creature" (or "on it"), written with the card's own counters as stand-in.
fn dt1_trigger_counters(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    let creature = matches!(ability, Ability::Triggered { when: TriggerPattern::ZoneChange { what, .. }, .. }
        if what.0.contains(&Pred::Type(CardType::Creature)) && !what.0.contains(&Pred::This));
    let counted: Vec<usize> = ability
        .effects()
        .iter()
        .enumerate()
        .filter(|(_, effect)| {
            matches!(
                effect,
                Effect::CreateToken {
                    count: Amount::AnyCounters(Ref::Triggering)
                        | Amount::Counters {
                            on: Ref::Triggering,
                            ..
                        },
                    ..
                }
            )
        })
        .map(|(at, _)| at)
        .collect();
    let [at] = counted.as_slice() else {
        return;
    };
    if !creature || !super::written_memo::may_join() {
        return;
    }
    let mut stand = ability.clone();
    if let Some(Effect::CreateToken { count, .. }) =
        stand.effects_mut().and_then(|list| list.get_mut(*at))
    {
        match count {
            Amount::AnyCounters(on) | Amount::Counters { on, .. } => *on = Ref::This,
            _ => return,
        }
    }
    super::written_memo::as_parts(|| {
        for text in written(&stand).into_iter().take(DT1_TAKE) {
            let Some(at) = text.find("for each ") else {
                continue;
            };
            let (head, tail) = text.split_at(at);
            if !tail.contains(" counter on ~") {
                continue;
            }
            for to in [" counter on that creature", " counter on it"] {
                let made = format!("{head}{}", tail.replacen(" counter on ~", to, 1));
                if !made.contains('~') && !texts.contains(&made) {
                    texts.push(made);
                }
            }
        }
    });
}

/// The words of a keyword that the keyword reader reads back as the same keyword: "firebending 1", "devour 2",
/// "equip {2}", "flanking".
pub(super) fn dt1_keyword_text(keyword: &Keyword) -> Option<String> {
    let name = keyword.shown_name().to_lowercase();
    let mut candidates = vec![name.clone()];
    if let Ok(Value::Object(map)) = serde_json::to_value(keyword) {
        let mut values: Vec<&Value> = Vec::new();
        for value in map.values() {
            match value {
                Value::Object(fields) => values.extend(fields.values()),
                other => values.push(other),
            }
        }
        for value in values {
            match value {
                Value::Number(number) => candidates.push(format!("{name} {number}")),
                Value::String(said) => candidates.push(format!("{name} {said}")),
                _ => {}
            }
        }
    }
    candidates
        .into_iter()
        .find(|text| crate::compile::keywords::read(text).as_ref() == Some(keyword))
}

/// Converge on a permanent names the permanent: "enters with a +1/+1 counter on it for each color of mana spent to cast
/// it".
fn dt1_spent_on_it(ability: &Ability, texts: &mut Vec<String>) {
    if matches!(ability, Ability::Spell { .. }) {
        return;
    }
    let spent = "for each color of mana spent to cast this spell";
    let more: Vec<String> = texts
        .iter()
        .filter(|text| text.matches(spent).count() == 1)
        .map(|text| text.replace(spent, "for each color of mana spent to cast it"))
        .filter(|text| !texts.contains(text))
        .collect();
    texts.extend(more);
}
