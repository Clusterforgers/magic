//! gn1cte: wordings of one meaning the other writers say another way, each exact: the object of a trigger named by its
//! creature type ("Whenever a Sliver becomes blocked, that Sliver gets +1/+1"), the second counter of a kind put on one
//! object as "another" ("Then if ..., put another +1/+1 counter on ~"), a creature that can't be blocked by a group as
//! that group that can't block it (CR 509.1b), life gained "equal to" an amount, "each player being attacked" for the
//! opponents attacked (`Ref::Attacked`, as the dice reader takes it) and the mana spent on the cast as "five or more mana
//! was spent to cast that spell".

use crate::compile::read::ability_json::value_of;
use crate::seek::Seek as _;
use serde_json::{Value, json};

use crate::ability::Ability;
use crate::effect::Effect;
use crate::refs::{Pred, Ref};
use crate::trigger::TriggerPattern;

/// The creature type a trigger's event names its one object by ("a Sliver", "a Hero you control"), when the ability
/// has no targets that "that creature" could also name.
fn gn1cte_event_type(ability: &Ability) -> Option<String> {
    let Ability::Triggered { when, targets, .. } = ability else {
        return None;
    };
    if !targets.is_empty() {
        return None;
    }
    let (TriggerPattern::BecomesBlocked { what: selector, .. }
    | TriggerPattern::Attacks { what: selector }
    | TriggerPattern::Blocks { what: selector, .. }) = when
    else {
        return None;
    };
    let mut kinds = selector.0.iter().filter_map(|pred| match pred {
        Pred::Subtype(kind) => Some(kind.0.clone()),
        _ => None,
    });
    let kind = kinds.next()?;
    let plain = selector
        .0
        .iter()
        .all(|pred| matches!(pred, Pred::Subtype(_) | Pred::ControlledBy(Ref::You)));
    (kinds.next().is_none() && plain).then_some(kind)
}

/// The text with the object of the event said as "that Sliver": "that creature" anywhere, and "it" opening the
/// sentence after the trigger.
fn gn1cte_named_again(text: &str, kind: &str) -> Option<String> {
    let named = format!("that {kind}");
    let mut out = text.swap_all("that creature", &named);
    if let Some((head, rest)) = out.cut_once(", ")
        && let Some(rest) = rest.strip_prefix("it ")
    {
        out = format!("{head}, {named} {rest}");
    }
    (out != text).then_some(out)
}

/// The text with the second "put a +1/+1 counter on ~" said as "put another +1/+1 counter on ~".
fn gn1cte_another(text: &str) -> Option<String> {
    let put = "put a ";
    let first = text.find(put)?;
    let rest = &text[first + put.len()..];
    let (counter, _) = rest.cut_once(" counter on ")?;
    let said = format!("put a {counter} counter on ");
    let second = first + put.len() + rest.place_of(&said)?;
    let object_first = text[first + said.len()..].split([' ', '.', ',']).next()?;
    let object_second = text[second + said.len()..].split([' ', '.', ',']).next()?;
    (object_first == object_second).then(|| {
        format!(
            "{}put another {counter} counter on {}",
            &text[..second],
            &text[second + said.len()..]
        )
    })
}

/// Whether the ability puts counters of one kind on one object twice, the second under a condition after the first.
fn gn1cte_counters_twice(ability: &Ability) -> bool {
    let Ok(value) = serde_json::to_value(ability.effects()) else {
        return false;
    };
    let Some([first, Value::Object(second)]) = value.as_array().map(Vec::as_slice) else {
        return false;
    };
    let Some(put) = first.get("PutCounters") else {
        return false;
    };
    let then = second
        .get("If")
        .and_then(|body| body.get("then"))
        .and_then(Value::as_array);
    matches!(then.map(Vec::as_slice), Some([inner]) if inner.get("PutCounters") == Some(put))
        && put.get("count").is_none()
}

/// The text with "~ can't be blocked by creatures without defender this turn" said of the group: "Creatures without
/// defender can't block ~ this turn".
fn gn1cte_cant_block(text: &str) -> Option<String> {
    let (head, rest) = match text.cut_once(": ") {
        Some((cost, rest)) => (format!("{cost}: "), rest),
        None => (String::new(), text),
    };
    let rest = rest.strip_prefix("~ can't be blocked by ")?;
    let (group, when) = match rest.trim_end_matches('.').strip_suffix(" this turn") {
        Some(group) => (group, " this turn"),
        None => (rest.trim_end_matches('.'), ""),
    };
    if group.contains(' ') && !group.contains(" except ") && !group.contains(", ") {
        let mut chars = group.chars();
        let first = chars.next()?;
        Some(format!(
            "{head}{}{} can't block ~{when}.",
            first.to_uppercase(),
            chars.as_str()
        ))
    } else {
        None
    }
}

/// The text with "gain X life, where X is that creature's toughness." said as "gain life equal to that creature's
/// toughness.", when X names nothing else.
fn gn1cte_life_equal(text: &str) -> Option<String> {
    let (head, amount) = text.cut_once(" gain X life, where X is ")?;
    if head.contains(" X ") || amount.contains(" X ") || amount.contains(". ") {
        return None;
    }
    Some(format!("{head} gain life equal to {amount}"))
}

/// The text with ~ said as "it" in the rest of a sentence that opens with a condition on the card's kind ("If this
/// creature is a Warrior, put a flying counter on it and it becomes ..."), outside quoted abilities.
fn gn1cte_it_after_kind(text: &str) -> Option<String> {
    let open = text.place_of("If ")?;
    let after = &text[open + 3..];
    let subject_end = after.place_of(" is a")?;
    let subject = &after[..subject_end];
    let named = subject == "~"
        || subject
            .strip_prefix("this ")
            .is_some_and(|noun| !noun.is_empty() && !noun.contains(' '));
    let comma = after.place_of(", ")?;
    if !named || comma < subject_end {
        return None;
    }
    let body = open + 3 + comma + 2;
    let mut out = text[..body].to_owned();
    let mut quoted = false;
    let mut changed = false;
    let mut rest = &text[body..];
    while let Some(c) = rest.chars().next() {
        if c == '"' {
            quoted = !quoted;
        }
        if !quoted && rest.starts_with(". ") {
            break;
        }
        if !quoted && c == '~' {
            if let Some(tail) = rest.strip_prefix("~'s") {
                out.push_str("its");
                rest = tail;
            } else {
                out.push_str("it");
                rest = &rest[1..];
            }
            changed = true;
            continue;
        }
        out.push(c);
        rest = &rest[c.len_utf8()..];
    }
    out.push_str(rest);
    changed.then_some(out)
}

/// The mana spent on the cast of the event's spell, as the cards also word it: "at least five mana was spent to cast
/// it" as "five or more mana was spent to cast that spell".
pub(super) fn gn1cte_spent_texts(helds: &[String]) -> Vec<String> {
    helds
        .iter()
        .filter_map(|held| {
            let amount = held
                .strip_prefix("at least ")?
                .strip_suffix(" mana was spent to cast it")?;
            Some([
                format!("{amount} or more mana was spent to cast that spell"),
                format!("{amount} or more mana was spent to cast it"),
                format!("at least {amount} mana was spent to cast that spell"),
            ])
        })
        .flatten()
        .collect()
}

/// Adds the wordings of this module the ability's own shape allows.
pub(super) fn gn1cte_wordings(ability: &Ability, texts: &mut Vec<String>) {
    let mut more = Vec::new();
    if let Some(kind) = gn1cte_event_type(ability) {
        more.extend(
            texts
                .iter()
                .filter_map(|text| gn1cte_named_again(text, &kind)),
        );
    }
    if gn1cte_counters_twice(ability) {
        more.extend(texts.iter().filter_map(|text| gn1cte_another(text)));
    }
    if matches!(ability.effects().first(), Some(Effect::If { .. })) {
        more.extend(texts.iter().filter_map(|text| gn1cte_it_after_kind(text)));
    }
    let Some(value) = value_of(ability) else {
        return;
    };
    let json = value.to_string();
    if json.contains("\"CantBeBlockedBy\"") {
        more.extend(texts.iter().filter_map(|text| gn1cte_cant_block(text)));
    }
    if json.contains("\"GainLife\"") {
        more.extend(texts.iter().filter_map(|text| gn1cte_life_equal(text)));
    }
    if json.contains(&json!({ "Players": "Attacked" }).to_string()) {
        more.extend(
            texts
                .iter()
                .filter(|text| !text.contains("opponent you attacked this turn"))
                .filter(|text| text.contains("for each opponent you attacked"))
                .map(|text| {
                    text.swap_all(
                        "for each opponent you attacked",
                        "for each player being attacked",
                    )
                }),
        );
    }
    super::gn1js3_named::gn1js3_add(texts, &more);
}
