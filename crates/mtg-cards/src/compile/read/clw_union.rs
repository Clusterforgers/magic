//! clw: a group made of groups in a trigger's event, in a step, in an entering replacement or in a cost change, said as
//! the print says it: each group in its own words, the words they share said once around them ("Whenever ~ or an
//! enchanted creature you control deals combat damage to a player", "each creature without flying and each
//! planeswalker", "Creatures and nonbasic lands your opponents control enter tapped", "Red creature spells and green
//! creature spells"). A member "not (not A or not B)" is A and B together. The writers word the ability with each group
//! alone. A phrase whose modifier could also be read with a neighbor group ("creatures and lands you control" for lands
//! you control and every creature) is never written: only the order or the repeated determiner that keeps it apart is.

use serde_json::{Value, json};

use super::cp8_unions::{PLAIN, text_of, together, words};
use crate::ability::Ability;
use crate::trigger::TriggerPattern;

/// The most wordings of each group alone that are joined.
const CLW_TAKE: usize = 3;

/// The most words of a group's own words.
const CLW_PHRASE: usize = 9;

/// The most words the groups' own words take from the words they share, on each side.
const CLW_BACK: usize = 3;

/// The most groups of a union.
const CLW_GROUPS: usize = 4;

/// The nouns a modifier before them narrows.
const NOUNS: [&str; 24] = [
    "creature",
    "creatures",
    "permanent",
    "permanents",
    "artifact",
    "artifacts",
    "enchantment",
    "enchantments",
    "land",
    "lands",
    "planeswalker",
    "planeswalkers",
    "card",
    "cards",
    "spell",
    "spells",
    "commander",
    "commanders",
    "battle",
    "battles",
    "token",
    "tokens",
    "source",
    "sources",
];

/// The words that open a modifier after a noun.
const TAILS: [&str; 13] = [
    "you",
    "your",
    "an",
    "with",
    "without",
    "in",
    "from",
    "that",
    "that's",
    "defending",
    "on",
    "they",
    "attached",
];

/// The words before a noun that narrow it, besides those that open with "non".
const BEFORE: [&str; 17] = [
    "legendary",
    "basic",
    "snow",
    "token",
    "tapped",
    "untapped",
    "attacking",
    "blocking",
    "enchanted",
    "equipped",
    "white",
    "blue",
    "black",
    "red",
    "green",
    "colorless",
    "multicolored",
];

/// The words that open a group on its own.
const OPENERS: [&str; 8] = ["a", "an", "another", "each", "all", "other", "this", "~"];

/// The words around a verb or an amount, which are never a group's.
const NEVER: [&str; 22] = [
    "gets", "get", "has", "have", "is", "are", "gains", "gain", "loses", "lose", "becomes",
    "become", "deals", "deal", "enters", "enter", "dies", "die", "damage", "cost", "then", "if",
];

/// Adds the wordings of an ability with a group made of groups that no other writer words.
pub(super) fn clw_union_wordings(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    // Two events run into one sentence ("Whenever A, Whenever B, or C dies") are no wording.
    let worded = texts.iter().any(|text| !text.contains(", Whenever "));
    if worded || super::written_memo::in_parts() {
        return;
    }
    let Ok(value) = serde_json::to_value(ability) else {
        return;
    };
    let found = match value.get("Triggered") {
        Some(body) if event_union(&body["when"]).is_some() => event_wordings(&value, written),
        _ => group_wordings(&value, written),
    };
    for text in found {
        if !texts.contains(&text) {
            texts.push(text);
        }
    }
}

/// The members of a union of groups, each as the qualities it holds together; `None` when they are too many.
fn members(item: &Value) -> Option<Vec<Vec<Value>>> {
    let parts = item.get("AnyOf")?.as_array()?;
    (2..=CLW_GROUPS)
        .contains(&parts.len())
        .then(|| parts.iter().map(together).collect())
}

/// The field of the event's selector with a union of groups, where the union stands in it, and its members.
fn event_union(when: &Value) -> Option<(String, String, usize, Vec<Vec<Value>>)> {
    let (event, body) = when
        .as_object()
        .filter(|map| map.len() == 1)?
        .iter()
        .next()?;
    let mut found = None;
    for (field, list) in body.as_object()? {
        let Some(list) = list.as_array() else {
            continue;
        };
        for (at, item) in list.iter().enumerate() {
            if let Some(members) = members(item) {
                // Two unions would each need their own place.
                if found.is_some() {
                    return None;
                }
                found = Some((event.clone(), field.clone(), at, members));
            }
        }
    }
    found
}

/// The wordings of a trigger whose event is about a union of groups: the heads of the groups alone joined by "or",
/// before the steps every group but the card itself is worded with.
fn event_wordings(value: &Value, written: fn(&Ability) -> Vec<String>) -> Vec<String> {
    let Some((event, field, at, members)) = event_union(&value["Triggered"]["when"]) else {
        return Vec::new();
    };
    let mut heads: Vec<String> = Vec::new();
    let mut bodies: Option<Vec<String>> = None;
    for member in &members {
        let mut alone = value.clone();
        let when = &mut alone["Triggered"]["when"];
        let Some(list) = when[&event][&field].as_array_mut() else {
            return Vec::new();
        };
        list.splice(at..=at, member.iter().cloned());
        let Some(head) = serde_json::from_value::<TriggerPattern>(when.clone())
            .ok()
            .and_then(|pattern| super::triggers::pattern_text(&pattern))
        else {
            return Vec::new();
        };
        // The card itself is named by "it" or by its name, another object as that object: the others' words are asked.
        if *member != [json!("This")] {
            let Ok(alone) = serde_json::from_value::<Ability>(alone) else {
                return Vec::new();
            };
            let opening = format!("{head}, ");
            let own: Vec<String> = written(&alone)
                .iter()
                .filter_map(|text| text.strip_prefix(&opening).map(str::to_owned))
                .collect();
            bodies = Some(match bodies {
                Some(before) => before
                    .into_iter()
                    .filter(|text| own.contains(text))
                    .collect(),
                None => own,
            });
        }
        heads.push(match head.strip_prefix("When ") {
            Some(rest) => format!("Whenever {rest}"),
            None => head,
        });
    }
    let heads: Vec<&str> = heads.iter().map(String::as_str).collect();
    let mut found = Vec::new();
    for head in clw_joined(&heads, "or") {
        for body in bodies.iter().flatten() {
            found.push(format!("{head}, {body}"));
        }
    }
    found
}

/// A union of groups in the value, with the words that may join the groups there.
struct Site {
    /// The `AnyOf` item.
    union: Value,
    /// The qualities of each group.
    members: Vec<Vec<Value>>,
    /// The words between the last two groups.
    joins: &'static [&'static str],
}

/// The first union of groups in a step's, a cost change's or a rule's selector. A condition, a target and the objects a
/// change applies to are the other writers'.
fn site(value: &Value, one: bool) -> Option<Site> {
    match value {
        Value::Object(map) => map.iter().find_map(|(key, child)| {
            if matches!(
                key.as_str(),
                "Not"
                    | "targets"
                    | "when"
                    | "Compare"
                    | "CountOf"
                    | "condition"
                    | "if"
                    | "affected"
                    | "Count"
            ) && !(key == "when" && map.contains_key("by"))
            {
                return None;
            }
            let one = one || matches!(key.as_str(), "Choose" | "Search" | "filter");
            site(child, one)
        }),
        Value::Array(items) => {
            for item in items {
                if let Some(members) = members(item) {
                    // An event or a mode is no quality of an object.
                    if !items.iter().all(quality) {
                        return None;
                    }
                    let joins: &[&str] = if one {
                        &["or", "and/or"]
                    } else {
                        &["and", "or", "and/or"]
                    };
                    return Some(Site {
                        union: item.clone(),
                        members,
                        joins,
                    });
                }
            }
            items.iter().find_map(|item| site(item, one))
        }
        _ => None,
    }
}

/// Whether the value is a quality of an object.
fn quality(value: &Value) -> bool {
    serde_json::from_value::<crate::refs::Pred>(value.clone()).is_ok()
}

/// The value with every copy of the union given way to the qualities of one group.
fn with_group(value: &Value, union: &Value, group: &[Value]) -> Value {
    match value {
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(key, child)| (key.clone(), with_group(child, union, group)))
                .collect(),
        ),
        Value::Array(items) => Value::Array(
            items
                .iter()
                .flat_map(|item| {
                    if item == union {
                        group.to_vec()
                    } else {
                        vec![with_group(item, union, group)]
                    }
                })
                .collect(),
        ),
        other => other.clone(),
    }
}

/// The wordings of an ability with a union of groups outside its event: the wordings of the groups alone joined.
fn group_wordings(value: &Value, written: fn(&Ability) -> Vec<String>) -> Vec<String> {
    let Some(site) = site(value, false) else {
        return Vec::new();
    };
    let mut each: Vec<Vec<String>> = Vec::new();
    for member in &site.members {
        let alone = with_group(value, &site.union, member);
        let Ok(alone) = serde_json::from_value::<Ability>(alone) else {
            return Vec::new();
        };
        let own: Vec<String> = written(&alone).into_iter().take(CLW_TAKE).collect();
        if own.is_empty() {
            return Vec::new();
        }
        each.push(own);
    }
    let mut found: Vec<String> = Vec::new();
    let mut said = |texts: &[&str]| {
        for join in site.joins {
            for text in clw_joined(texts, join) {
                if !found.contains(&text) {
                    found.push(text);
                }
            }
        }
    };
    if let [first, second] = each.as_slice() {
        for one in first {
            for other in second {
                said(&[one, other]);
            }
        }
    } else {
        for at in 0..CLW_TAKE {
            let row: Vec<&str> = each
                .iter()
                .filter_map(|own| own.get(at).map(String::as_str))
                .collect();
            if row.len() == each.len() {
                said(&row);
            }
        }
    }
    found
}

/// The texts of groups alone as one text of the groups joined by `join`: the words all share said once around the
/// groups, up to three of them said with each group, in the order of the groups and the other way round. Empty when the
/// texts differ in more than a phrase each, or when every such text could be read as other groups.
pub(super) fn clw_joined(texts: &[&str], join: &str) -> Vec<String> {
    let all: Vec<Vec<String>> = texts.iter().map(|text| words(text)).collect();
    let Some((first, rest)) = all.split_first() else {
        return Vec::new();
    };
    let shortest = all.iter().map(Vec::len).min().unwrap_or(0);
    let front = rest
        .iter()
        .map(|other| first.iter().zip(other).take_while(|(a, b)| a == b).count())
        .min()
        .unwrap_or(0);
    let back = rest
        .iter()
        .map(|other| {
            let pairs = first.iter().rev().zip(other.iter().rev());
            pairs.take_while(|(a, b)| a == b).count()
        })
        .min()
        .unwrap_or(0)
        .min(shortest.saturating_sub(front));
    let mut found = Vec::new();
    if rest.is_empty() || all.iter().any(|words| words.len() == front + back) && front == 0 {
        return found;
    }
    for before in 0..=front.min(CLW_BACK) {
        for after in 0..=back.min(CLW_BACK) {
            let head = &first[..front - before];
            let tail = &first[first.len() - back + after..];
            let own: Vec<Vec<String>> = all
                .iter()
                .map(|words| words[front - before..words.len() - back + after].to_vec())
                .collect();
            if !own.iter().all(|group| phrase(group)) {
                continue;
            }
            // "basic land card or Planet card": the noun said again keeps the word before the first to that one.
            let noun_again = own.iter().all(|group| {
                group.len() > 1
                    && group.last().is_some_and(|word| {
                        matches!(word.as_str(), "card" | "cards" | "spell" | "spells")
                    })
            });
            if noun_again && head.last().is_some_and(|word| narrows(word)) {
                continue;
            }
            let start = head
                .last()
                .is_none_or(|word| word == "." || word.ends_with('\u{2014}'));
            let mut reversed = own.clone();
            reversed.reverse();
            for order in [own, reversed] {
                let groups: Vec<Vec<String>> = order
                    .iter()
                    .enumerate()
                    .map(|(at, group)| said_at(group, at == 0 && start))
                    .collect();
                if !apart(&groups, tail, join) {
                    continue;
                }
                let mut all = head.to_vec();
                all.extend(listed(&groups, join));
                all.extend(tail.iter().cloned());
                let text = text_of(&all);
                if !found.contains(&text) {
                    found.push(text);
                }
            }
        }
    }
    found
}

/// The group's words with a capital at the start of a sentence, and a plain word in lower case elsewhere.
fn said_at(group: &[String], start: bool) -> Vec<String> {
    let mut group = group.to_vec();
    if let Some(first) = group.first_mut() {
        let lower = first.to_lowercase();
        if start {
            *first = super::render::capitalize(first);
        } else if PLAIN.contains(&lower.as_str()) || lower == "a" || lower.starts_with("non") {
            *first = lower;
        }
    }
    group
}

/// Whether the words are a group's phrase: at least one word, a few at most, no break, verb or amount.
fn phrase(group: &[String]) -> bool {
    (1..=CLW_PHRASE).contains(&group.len())
        && group.iter().all(|word| {
            !matches!(word.as_str(), "." | "," | ":")
                && !word.contains(['\n', '\u{2014}', '"', '{', '/'])
                && !NEVER.contains(&word.to_lowercase().as_str())
        })
}

/// Whether the words narrow the noun after them.
fn narrows(word: &str) -> bool {
    let word = word.to_lowercase();
    BEFORE.contains(&word.as_str()) || word.starts_with("non")
}

/// The modifier after the group's noun, from the first word that opens one after the group's own opening.
fn tail_of(group: &[String]) -> &[String] {
    let from = group
        .iter()
        .enumerate()
        .skip(1)
        .find(|(_, word)| TAILS.contains(&word.as_str()))
        .map_or(group.len(), |(at, _)| at);
    &group[from..]
}

/// Whether the joined groups can be read only as the groups: a modifier of the last group's end, or of the first
/// group's front, never reaches a group that does not have it; "and" joins no two qualities of one noun.
fn apart(groups: &[Vec<String>], after: &[String], join: &str) -> bool {
    let noun_after = after
        .first()
        .is_some_and(|word| NOUNS.contains(&word.to_lowercase().as_str()));
    if join == "and" && noun_after {
        return false;
    }
    let Some((last, before)) = groups.split_last() else {
        return false;
    };
    let opens = |group: &[String], with: &[&str]| {
        group
            .first()
            .is_some_and(|word| with.contains(&word.to_lowercase().as_str()))
    };
    let tail = tail_of(last);
    let named = |group: &Vec<String>| {
        *group == ["~"] || (group.len() == 2 && opens(group, &["enchanted", "equipped", "this"]))
    };
    // "an Equipment spell or a spell that targets a creature": the noun said again keeps its modifier to itself.
    let noun = last
        .len()
        .checked_sub(tail.len() + 1)
        .and_then(|at| last.get(at));
    let said_again = opens(last, &["a", "an"]) && before.iter().all(|group| group.last() == noun);
    let repeated = said_again || opens(last, &["each", "all"]);
    if !tail.is_empty()
        && !repeated
        && before
            .iter()
            .any(|group| !named(group) && tail_of(group) != tail)
    {
        return false;
    }
    // "white creature or artifact": a word before the first noun reaches the second group unless that opens anew.
    let Some((first, others)) = groups.split_first() else {
        return false;
    };
    let fronts: Vec<&String> = first.iter().filter(|word| narrows(word)).collect();
    fronts.is_empty()
        || first.len() == 1
        || named(first)
        || others
            .iter()
            .all(|group| opens(group, &OPENERS) || group.iter().any(|word| narrows(word)))
}

/// The groups' own words joined: "A and B", "A, B, and C".
fn listed(groups: &[Vec<String>], join: &str) -> Vec<String> {
    let last = groups.len().saturating_sub(1);
    let mut all = Vec::new();
    for (at, group) in groups.iter().enumerate() {
        if at > 0 {
            if groups.len() > 2 {
                all.push(",".to_owned());
            }
            if at == last {
                all.push(join.to_owned());
            }
        }
        all.extend(group.iter().cloned());
    }
    all
}
