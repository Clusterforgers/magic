//! cp3: a change of power and toughness counted by any amount, the way the print says it. A bonus of one for each thing
//! counted is "+1/+1 for each ..." and also "+X/+X, where X is the number of ..." (the X at the end of its sentence); the
//! object the change applies to is "it" in the count ("them" for a group) and "other" leaves it out ("for each other
//! creature on the battlefield that shares a creature type with it", "for each slime counter on them").
//!
//! The change is written with a stand-in count the writers word ("for each artifact you control"), then the count's
//! own words take its place, so every subject, duration and condition the writers have is said around it.

use crate::compile::read::distinct::Distinct as _;
use crate::seek::Seek as _;
use mtg_core::card::{CardType, Subtype};

use super::selectors::{Form, phrase_text};
use crate::ability::Ability;
use crate::effect::Effect;
use crate::modify::Modification;
use crate::refs::{Pred, Ref, Selector, ZoneKind};
use crate::value::{Amount, StatKind, TallyEvent, TurnTally};

/// The words the stand-in count is written with after "for each".
const STAND_IN_EACH: &str = "for each artifact you control";

/// The count the writers word, standing in for one they have no words for.
fn stand_in() -> Amount {
    Amount::Count(Selector(vec![
        Pred::Type(CardType::Artifact),
        Pred::ControlledBy(Ref::You),
    ]))
}

/// The wordings of the ability with its counted changes of power and toughness in the words of their counts.
pub(super) fn cp3_counted_wordings(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    let Some((counted, affected, standing)) = swapped(ability) else {
        return;
    };
    let eaches = each_texts(&counted, &affected);
    let numbers = number_texts(&counted, &affected);
    if eaches.is_empty() && numbers.is_empty() {
        return;
    }
    let mut found = Vec::new();
    for text in written(&standing) {
        let Some(at) = text.find(STAND_IN_EACH) else {
            continue;
        };
        for each in &eaches {
            found.push(text.replacen(STAND_IN_EACH, &format!("for each {each}"), 1));
        }
        // "+1/+1 for each ..." as "+X/+X, where X is ...": the X closes the sentence.
        let before = text[..at].trim_end();
        let Some(stats_at) = before.rfind(' ').map(|space| space + 1) else {
            continue;
        };
        let Some(x_stats) = x_stats(&before[stats_at..]) else {
            continue;
        };
        let after = &text[at + STAND_IN_EACH.len()..];
        let (rest, tail) = match after.place_of(". ") {
            Some(stop) => (&after[..stop], &after[stop..]),
            None => (after.trim_end_matches('.'), ""),
        };
        let head = &before[..stats_at];
        for number in &numbers {
            found.push(format!("{head}{x_stats}{rest}, where X is {number}{tail}"));
        }
    }
    texts.add_new(found);
}

/// "+1/+1" as "+X/+X", "-1/-0" as "-X/-0", "+0/+1" as "+0/+X".
fn x_stats(stats: &str) -> Option<String> {
    let (power, toughness) = stats.split_once('/')?;
    let side = |part: &str| match part {
        "+1" => Some("+X"),
        "-1" => Some("-X"),
        "+0" => Some("+0"),
        "-0" => Some("-0"),
        _ => None,
    };
    let (power, toughness) = (side(power)?, side(toughness)?);
    (power.ends_with('X') || toughness.ends_with('X')).then(|| format!("{power}/{toughness}"))
}

/// The ability with the counted amount of its one counted change of power and toughness replaced by the stand-in, the
/// amount and the object the change applies to; none when there is no such change or it is the stand-in already.
fn swapped(ability: &Ability) -> Option<(Amount, Ref, Ability)> {
    let mut found: Option<(Amount, Ref)> = None;
    let mut standing = ability.clone();
    match &mut standing {
        Ability::Static { affected, mods, .. } => {
            let affected = affected.clone();
            for modification in mods.iter_mut() {
                swap_change(modification, &affected, &mut found)?;
            }
        }
        Ability::Triggered { effects, .. }
        | Ability::Spell { effects, .. }
        | Ability::Activated { effects, .. } => {
            for effect in effects.iter_mut() {
                if let Effect::Continuous { affected, mods, .. } = effect {
                    let affected = affected.clone();
                    for modification in mods.iter_mut() {
                        swap_change(modification, &affected, &mut found)?;
                    }
                }
            }
        }
        _ => return None,
    }
    let (counted, affected) = found?;
    Some((counted, affected, standing))
}

/// Replaces the counted amount of a change of power and toughness with the stand-in, once in the ability: `None` when a
/// second counted change or a change of two counts is met.
fn swap_change(
    modification: &mut Modification,
    affected: &Ref,
    found: &mut Option<(Amount, Ref)>,
) -> Option<()> {
    let Modification::ModifyPT { power, toughness } = modification else {
        return Some(());
    };
    let (power_count, toughness_count) = (counted_of(power), counted_of(toughness));
    let counted = match (power_count, toughness_count) {
        (None, None) => return Some(()),
        (Some(one), None) | (None, Some(one)) => one,
        (Some(one), Some(other)) if one == other => one,
        _ => return None,
    };
    if counted == stand_in() || found.is_some() {
        return None;
    }
    for side in [power, toughness] {
        if let Some(by) = per_count(side) {
            *side = if by == 1 {
                stand_in()
            } else {
                Amount::Times {
                    by,
                    of: Box::new(stand_in()),
                }
            };
        }
    }
    *found = Some((counted, affected.clone()));
    Some(())
}

/// The amount counted by a change: the amount itself, or what a multiple counts.
fn counted_of(amount: &Amount) -> Option<Amount> {
    match amount {
        Amount::Fixed(_) => None,
        Amount::Times { of, .. } => Some((**of).clone()),
        other => Some(other.clone()),
    }
}

/// How much the change gives for each thing counted.
fn per_count(amount: &Amount) -> Option<i32> {
    match amount {
        Amount::Fixed(_) => None,
        Amount::Times { by, .. } => Some(*by),
        _ => Some(1),
    }
}

/// The count with "other" for leaving out the object the change applies to.
fn with_other(selector: &Selector, affected: &Ref) -> Selector {
    Selector(
        selector
            .0
            .iter()
            .map(|pred| match pred {
                Pred::Not(inner)
                    if matches!(&**inner, Pred::Is(Ref::Affected))
                        || **inner == Pred::Is(affected.clone()) =>
                {
                    Pred::Other
                }
                other => other.clone(),
            })
            .collect(),
    )
}

/// "it" for one object the change applies to; a group is "it" after "each creature" and "them" after "creatures".
fn pronouns(affected: &Ref) -> &'static [&'static str] {
    match affected {
        Ref::Each(_) => &["it", "them"],
        _ => &["it"],
    }
}

/// The words after "for each": the writers' words for the count once "other" leaves out the object, or the words of
/// counts they have none for.
fn each_texts(counted: &Amount, affected: &Ref) -> Vec<String> {
    let mut found = Vec::new();
    let mut push = |text: String| {
        if !found.contains(&text) {
            found.push(text);
        }
    };
    if let Amount::Count(selector) = counted {
        let other = Amount::Count(with_other(selector, affected));
        if let Some(text) = super::amounts::for_each_text(&other) {
            push(text);
        }
        for it in pronouns(affected) {
            for text in each_count(&with_other(selector, affected), it) {
                push(text);
            }
        }
    }
    for it in pronouns(affected) {
        if let Some(text) = own_each(counted, affected, it) {
            push(text);
        }
    }
    // "for each other Nephilim you control": the group counted without the one it changes.
    if let Amount::Sum(parts) = counted
        && let [Amount::Count(Selector(preds)), Amount::Fixed(-1)] = parts.as_slice()
        && matches!(affected, Ref::Each(Selector(group)) if group == preds)
    {
        let mut other = preds.clone();
        other.push(Pred::Other);
        if let Some(text) = super::amounts::for_each_text(&Amount::Count(Selector(other))) {
            push(text);
        }
    }
    found
}

/// Counts of cards and objects the count writer has no words for.
fn each_count(selector: &Selector, it: &str) -> Vec<String> {
    let preds = &selector.0;
    let has = |pred: &Pred| preds.contains(pred);
    let mut found = Vec::new();
    // "card in your opponents' hands", "card in the chosen player's hand", "card your opponents own in exile".
    let rest: Vec<&Pred> = preds
        .iter()
        .filter(|pred| !matches!(pred, Pred::In(_) | Pred::OwnedBy(_)))
        .collect();
    let owner = preds.iter().find_map(|pred| match pred {
        Pred::OwnedBy(who) => Some(who.clone()),
        _ => None,
    });
    let zone = preds.iter().find_map(|pred| match pred {
        Pred::In(zone) => Some(*zone),
        _ => None,
    });
    let kind = match rest.as_slice() {
        [] => Some("card".to_owned()),
        [Pred::Type(CardType::Creature)] => Some("creature card".to_owned()),
        [Pred::AnyOf(keywords)]
            if keywords.iter().all(|pred| {
                matches!(pred, Pred::HasKeywordNamed(name) if name == "Cycling" || name == "Typecycling")
            }) =>
        {
            Some("card with cycling".to_owned())
        }
        _ => None,
    };
    if let (Some(kind), Some(owner), Some(zone)) = (kind, owner, zone) {
        let whose = match &owner {
            Ref::You => Some(("your", false)),
            Ref::Opponents => Some(("your opponents'", true)),
            Ref::Chosen => Some(("the chosen player's", false)),
            Ref::Defending => Some(("defending player's", false)),
            Ref::ControllerOf(of) if **of == Ref::Attached => Some(("its controller's", false)),
            _ => None,
        };
        match (zone, whose) {
            (ZoneKind::Hand, Some((whose, many))) => {
                let hands = if many { "hands" } else { "hand" };
                found.push(format!("{kind} in {whose} {hands}"));
            }
            (ZoneKind::Graveyard, Some((whose, many))) => {
                let graveyards = if many { "graveyards" } else { "graveyard" };
                found.push(format!("{kind} in {whose} {graveyards}"));
            }
            (ZoneKind::Exile, _) if owner == Ref::Opponents => {
                found.push(format!("{kind} your opponents own in exile"));
            }
            _ => {}
        }
    }
    // "other creature on the battlefield that shares a creature type with it".
    let shares = Pred::SharesSubtype(Ref::Affected);
    if has(&shares) && has(&Pred::Other) && has(&Pred::Type(CardType::Creature)) {
        let others: Vec<Pred> = preds
            .iter()
            .filter(|pred| !matches!(pred, Pred::SharesSubtype(_) | Pred::Other))
            .cloned()
            .collect();
        let place = if others.contains(&Pred::ControlledBy(Ref::You)) {
            "you control"
        } else {
            "on the battlefield"
        };
        for type_words in ["a creature type", "at least one creature type"] {
            found.push(format!(
                "other creature {place} that shares {type_words} with {it}"
            ));
        }
    }
    // "Aura and Equipment attached to it".
    if let [
        Pred::AnyOf(kinds),
        Pred::AttachedTo(Ref::Each(Selector(on))),
    ] = preds.as_slice()
        && on.contains(&Pred::Is(Ref::Attached))
        && *kinds
            == [
                Pred::Subtype(Subtype("Aura".to_owned())),
                Pred::Subtype(Subtype("Equipment".to_owned())),
            ]
    {
        found.push("Aura and Equipment attached to it".to_owned());
    }
    found
}

/// Counts that are no selector, after "for each".
fn own_each(counted: &Amount, affected: &Ref, it: &str) -> Option<String> {
    Some(match counted {
        Amount::ManaInPool(Ref::You) => "unspent mana you have".to_owned(),
        Amount::AnyCounters(on) if on == affected || *on == Ref::Affected => {
            format!("counter on {it}")
        }
        Amount::Counters { on, counter } if on == affected || *on == Ref::Affected => {
            format!("{} counter on {it}", super::counters::kind_text(counter)?)
        }
        // "+1/+1 counter on other creatures you control".
        Amount::Counters {
            on: Ref::Each(selector),
            counter,
        } => format!(
            "{} counter on {}",
            super::counters::kind_text(counter)?,
            phrase_text(&with_other(selector, affected), Form::All)?
        ),
        Amount::Tally {
            event: TallyEvent::Attacked,
            who: Ref::EachPlayer,
            filter: Selector(filter),
        } if filter.as_slice() == [Pred::Is(Ref::Affected)] => {
            format!("time {it} has attacked this turn")
        }
        // "for each Aura and Equipment attached to it": two counts of things attached to it.
        Amount::Sum(parts) => {
            let kinds: Vec<&str> = parts
                .iter()
                .map(|part| match part {
                    Amount::Count(Selector(preds)) => match preds.as_slice() {
                        [
                            Pred::Subtype(Subtype(kind)),
                            Pred::AttachedTo(Ref::Each(Selector(on))),
                        ] if on.contains(&Pred::Is(Ref::Attached)) => Some(kind.as_str()),
                        _ => None,
                    },
                    _ => None,
                })
                .collect::<Option<_>>()?;
            let [first, second] = kinds.as_slice() else {
                return None;
            };
            format!("{first} and {second} attached to it")
        }
        _ => return None,
    })
}

/// The counted words with their head noun in the plural: "creature card in ..." as "creature cards in ...".
fn plural_head(each: &str) -> String {
    for (one, many) in [
        ("creature card", "creature cards"),
        ("card", "cards"),
        ("other creature", "other creatures"),
    ] {
        if let Some(rest) = each.strip_prefix(one) {
            return format!("{many}{rest}");
        }
    }
    each.to_owned()
}

/// The words after "where X is".
fn number_texts(counted: &Amount, affected: &Ref) -> Vec<String> {
    let mut found = Vec::new();
    let other = match counted {
        Amount::Count(selector) => Amount::Count(with_other(selector, affected)),
        other => other.clone(),
    };
    if let Some(text) = super::counting_text(&other) {
        found.push(text);
    }
    if let Amount::Count(selector) = &other {
        for it in pronouns(affected) {
            for each in each_count(selector, it) {
                found.push(format!("the number of {}", plural_head(&each)));
            }
        }
        if let Some(group) = phrase_text(selector, Form::All) {
            let text = format!("the number of {group}");
            if !found.contains(&text) {
                found.push(text);
            }
        }
    }
    let own = match counted {
        Amount::Tallied {
            who: Ref::You,
            what: TurnTally::LifeLost,
        } => Some("the amount of life you've lost this turn".to_owned()),
        Amount::Stat {
            of: Ref::Attached | Ref::Target(0) | Ref::Affected,
            stat: StatKind::ManaValue,
        } => Some("its mana value".to_owned()),
        Amount::Stat {
            of: Ref::Triggering,
            stat: StatKind::ManaSpent,
        } => Some("the amount of mana spent to cast that spell".to_owned()),
        Amount::Total {
            of: Selector(of),
            stat: StatKind::Power,
        } if of.contains(&Pred::ExiledWith(Ref::This)) && of.len() == 2 => {
            Some("the power of the exiled card".to_owned())
        }
        Amount::AnyCounters(Ref::Each(Selector(of)))
            if of.as_slice() == [Pred::ControlledBy(Ref::You)] =>
        {
            Some("the number of counters on permanents you control".to_owned())
        }
        Amount::Tally {
            event: TallyEvent::Entered,
            who: Ref::EachPlayer,
            filter: Selector(filter),
        } if filter.as_slice()
            == [Pred::Type(CardType::Creature), Pred::ControlledBy(Ref::You)] =>
        {
            Some(
                "the number of creatures that entered the battlefield under your control this turn"
                    .to_owned(),
            )
        }
        _ => None,
    };
    found.extend(own);
    found
}
