//! "..., where X is its power": an amount that is a characteristic of an object is written as X in the sentence and named
//! at its end ("Whenever ~ attacks, each other creature you control gets +X/+X until end of turn, where X is ~'s power.").

use crate::compile::read::ability_json::value_of;
use crate::seek::Seek as _;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use super::amounts::stat_name;
use super::defining;
use super::render;
use super::selectors::stat_word;
use super::tokens::Reader;
use crate::ability::Ability;
use crate::effect::Effect;
use crate::refs::{Ref, Targetable};
use crate::value::{Amount, StatKind};

/// Whose characteristic a where clause names, as it words it.
enum Whose {
    /// "its power".
    Its,
    /// "this creature's power", "~'s power".
    Card,
    /// "that creature's power".
    ThatCreature,
    /// "the sacrificed creature's power", "the discarded card's mana value": what the cost took.
    Paid,
    /// "that spell's mana value": the spell whose cast triggered the ability.
    ThatSpell,
}

/// What a where clause names.
enum Named {
    /// "its power", "~'s toughness".
    Stat(Whose, StatKind),
    /// "the number of creatures you control", "twice the number of ...", "the total power of ...".
    Counted(Amount),
}

/// ", where X is its power" or ", where X is the number of artifacts you control": what X is, then the end of the
/// sentence.
fn clause(r: &mut Reader<'_>) -> Option<Named> {
    r.punct(',').then_some(())?;
    r.need("where x is")?;
    let found = match r.attempt(characteristic) {
        Some((whose, stat)) => Named::Stat(whose, stat),
        None => Named::Counted(defining::value(r)?),
    };
    (r.at_punct('.') || r.end()).then_some(found)
}

/// "its power", "this creature's toughness", "that creature's mana value": whose and which characteristic.
fn characteristic(r: &mut Reader<'_>) -> Option<(Whose, StatKind)> {
    let whose = if r.word("its") {
        Whose::Its
    } else if r.source() {
        (r.punct('\'') && r.word("s")).then_some(())?;
        Whose::Card
    } else if r.words("that creature's") {
        Whose::ThatCreature
    } else if r.words("that spell's") {
        Whose::ThatSpell
    } else {
        let stat = paid_stat(r)?;
        return Some((Whose::Paid, stat));
    };
    let stat = stat_word(r)?;
    Some((whose, stat))
}

/// What the cost of an ability or a spell took out of its zone, as a card words it.
const PAID_VERBS: [&str; 5] = ["sacrificed", "discarded", "exiled", "revealed", "tapped"];

/// What the cost took, as a card names it.
const PAID_NOUNS: [&str; 7] = [
    "creature",
    "artifact",
    "enchantment",
    "land",
    "permanent",
    "planeswalker",
    "card",
];

/// "the sacrificed creature's power", "the discarded card's mana value", "the power of the creature tapped this way": a
/// characteristic of what the cost took, read only where the cost took something (`Reader.paid`).
pub(super) fn paid_stat(r: &mut Reader<'_>) -> Option<StatKind> {
    r.paid.then_some(())?;
    r.attempt(|r| {
        r.need("the")?;
        PAID_VERBS.contains(&r.take_word()?).then_some(())?;
        let noun = r.take_word()?.strip_suffix("'s")?;
        PAID_NOUNS.contains(&noun).then_some(())?;
        stat_word(r)
    })
    .or_else(|| {
        r.attempt(|r| {
            r.need("the")?;
            let stat = stat_word(r)?;
            r.need("of the")?;
            PAID_NOUNS.contains(&r.take_word()?).then_some(())?;
            PAID_VERBS.contains(&r.take_word()?).then_some(())?;
            r.need("this way")?;
            Some(stat)
        })
    })
}

/// Every wording of a characteristic of what the cost took.
fn paid_names(stat: StatKind) -> Vec<String> {
    let Some(name) = stat_name(stat) else {
        return Vec::new();
    };
    PAID_VERBS
        .iter()
        .flat_map(|verb| {
            PAID_NOUNS.iter().flat_map(move |noun| {
                [
                    format!("the {verb} {noun}'s {name}"),
                    format!("the {name} of the {noun} {verb} this way"),
                ]
            })
        })
        .collect()
}

/// "equal to its power", "equal to the number of opponents you have": the characteristic or the count an amount is.
pub(super) fn equal_to(r: &mut Reader<'_>) -> Option<Amount> {
    r.need("equal to")?;
    if let Some((whose, stat)) = r.attempt(characteristic) {
        return Some(Amount::Stat {
            of: object(r, &whose)?,
            stat,
        });
    }
    defining::value(r)
}

/// Whether the rest of the sentence is a where clause that names a characteristic, read ahead without moving.
pub(super) fn ahead(r: &mut Reader<'_>) -> bool {
    r.lookahead(|r| {
        while !r.end() && !r.at_punct('.') {
            if r.attempt(clause).is_some() {
                return Some(());
            }
            r.skip();
        }
        None
    })
    .is_some()
}

/// The object a where clause names: the sentence's own "it", the one target, or the object of the ability's event.
fn object(r: &Reader<'_>, whose: &Whose) -> Option<Ref> {
    let lone_target = || {
        let [spec] = r.targets.as_slice() else {
            return None;
        };
        matches!(spec.what, Targetable::Object(_)).then_some(Ref::Target(0))
    };
    match whose {
        Whose::Card => Some(Ref::This),
        Whose::Paid => Some(Ref::Paid),
        Whose::ThatSpell => r.cast_spell.then_some(Ref::Triggering),
        Whose::Its => r.it.clone().or_else(lone_target).or(r.subject.clone()),
        Whose::ThatCreature => r
            .subject
            .clone()
            .filter(|subject| *subject == Ref::Triggering)
            .or_else(|| r.it.clone()),
    }
}

/// Reads a where clause that names a count and gives the count.
pub(super) fn counted(r: &mut Reader<'_>) -> Option<Amount> {
    match clause(r)? {
        Named::Counted(amount) => Some(amount),
        Named::Stat(..) => None,
    }
}

/// Reads the where clause that ends a sentence into the amount it names.
pub(super) fn amount(r: &mut Reader<'_>) -> Option<Amount> {
    match clause(r)? {
        Named::Stat(whose, stat) => Some(Amount::Stat {
            of: object(r, &whose)?,
            stat,
        }),
        Named::Counted(amount) => Some(amount),
    }
}

/// Reads the where clause that ends a sentence and puts its amount where the effects have X.
pub(super) fn bind(r: &mut Reader<'_>, effects: &[Effect]) -> Option<Vec<Effect>> {
    let amount = amount(r)?;
    // "goad up to X target creatures, where X is ...": the X may be the number of targets alone.
    let targets = put_in(&r.targets, &amount);
    let found = put_in(&effects.to_vec(), &amount);
    if found.is_none() && targets.is_none() {
        return None;
    }
    if let Some(targets) = targets {
        r.targets = targets;
    }
    Some(found.unwrap_or_else(|| effects.to_vec()))
}

/// The data with the amount in the place of each X; `None` when there is no X.
pub(super) fn put_in<T: Serialize + DeserializeOwned>(data: &T, amount: &Amount) -> Option<T> {
    let amount = serde_json::to_value(amount).ok()?;
    let mut json = serde_json::to_value(data).ok()?;
    replace(&mut json, &x(), &amount).then_some(())?;
    serde_json::from_value(json).ok()
}

/// The announced X in the data.
fn x() -> Value {
    serde_json::to_value(Amount::X).unwrap_or(Value::Null)
}

/// Puts `into` in the place of every `from` in the data; whether there was one.
fn replace(value: &mut Value, from: &Value, into: &Value) -> bool {
    if value == from {
        value.clone_from(into);
        return true;
    }
    let children: Box<dyn Iterator<Item = &mut Value>> = match value {
        Value::Array(items) => Box::new(items.iter_mut()),
        Value::Object(map) => Box::new(map.values_mut()),
        _ => return false,
    };
    children.fold(false, |found, child| replace(child, from, into) | found)
}

/// The characteristics of objects in the data, each once.
fn stats(value: &Value, found: &mut Vec<Value>) {
    match value {
        Value::Object(map) if map.len() == 1 && map.contains_key("Stat") => {
            if !found.contains(value) {
                found.push(value.clone());
            }
        }
        Value::Object(map) => map.values().for_each(|child| stats(child, found)),
        Value::Array(items) => items.iter().for_each(|child| stats(child, found)),
        _ => {}
    }
}

/// The amounts that count, as the data names them.
const COUNTS: [&str; 18] = [
    "Count",
    "RemovedThisWay",
    "Greatest",
    "Total",
    "CardTypes",
    "Sum",
    "Counters",
    "Players",
    "Mutations",
    "Party",
    "Tallied",
    "Life",
    "Devotion",
    "DieResult",
    "Destroyed",
    "Exiled",
    "Distinct",
    "ManaSymbols",
];

/// Whether the data is a sacrifice of all it names ("sacrifice them"): its count is no amount the text says.
fn sacrifices_all(map: &serde_json::Map<String, Value>) -> bool {
    map.get("filter").is_some_and(|filter| {
        let named = |only: &[Value]| matches!(only, [one] if one.get("Is").is_some());
        filter.as_array().is_some_and(|only| named(only))
            && map.get("count").and_then(|count| count.get("Count")) == Some(filter)
    })
}

/// The counts in the data, each once; what a count holds is not searched.
fn counts(value: &Value, found: &mut Vec<Value>) {
    match value {
        Value::Object(map)
            if map.len() == 1 && map.keys().all(|key| COUNTS.contains(&key.as_str())) =>
        {
            if !found.contains(value) {
                found.push(value.clone());
            }
        }
        // Converge: "where X is the number of colors of mana spent to cast this spell".
        Value::String(name) if name == "ColorsSpent" => {
            if !found.contains(value) {
                found.push(value.clone());
            }
        }
        // "Remove all charge counters from ~" counts the counters it takes, not what the effects count.
        Value::Object(map)
            if map.get("RemoveCounters").is_some_and(|cost| {
                cost.get("from").is_none()
                    && cost
                        .get("count")
                        .and_then(|count| count.get("Counters"))
                        .is_some_and(|counted| counted.get("on") == Some(&Value::from("This")))
            }) => {}
        Value::Object(map) if sacrifices_all(map) => {}
        Value::Object(map) => map.values().for_each(|child| counts(child, found)),
        Value::Array(items) => items.iter().for_each(|child| counts(child, found)),
        _ => {}
    }
}

/// How a card names a characteristic of an object in a where clause.
fn tails(of: &Ref, stat: StatKind) -> Vec<String> {
    // The colors of the spell that was cast are counted, not named.
    if stat == StatKind::Colors && *of == Ref::Triggering {
        return vec!["the number of colors that spell is".to_owned()];
    }
    if stat == StatKind::Kicks && *of == Ref::Triggering {
        return vec!["the number of times that spell was kicked".to_owned()];
    }
    let Some(name) = stat_name(stat) else {
        return Vec::new();
    };
    if *of == Ref::Paid {
        return paid_names(stat);
    }
    // What an earlier step sacrificed: "that creature's power".
    if let Ref::Bound(bound) = of
        && bound.starts_with("sacrificed")
    {
        return ["that creature's", "the sacrificed creature's"]
            .iter()
            .map(|owner| format!("{owner} {name}"))
            .collect();
    }
    // What an earlier step exiled or returned: "the mana value of the permanent exiled this way", "the toughness of the
    // card returned this way", "that creature's toughness".
    if matches!(of, Ref::Bound(_)) {
        let mut found: Vec<String> = ["exiled", "returned"]
            .iter()
            .flat_map(|verb| {
                ["permanent", "card", "creature"]
                    .iter()
                    .map(move |noun| format!("the {name} of the {noun} {verb} this way"))
            })
            .collect();
        found.extend(
            ["that creature's", "that card's"]
                .iter()
                .map(|owner| format!("{owner} {name}")),
        );
        return found;
    }
    let owners: &[&str] = match of {
        Ref::This => &["~'s", "its"],
        Ref::Target(0) => &["its"],
        Ref::Triggering => &["that creature's", "its", "that spell's"],
        _ => &[],
    };
    owners
        .iter()
        .map(|owner| format!("{owner} {name}"))
        .collect()
}

/// How many times a sentence has the amount X (not the `{X}` of a cost).
fn x_count(sentence: &str) -> usize {
    sentence
        .match_indices('X')
        .filter(|(at, _)| {
            let before = sentence[..*at].chars().next_back();
            let after = sentence[at + 1..].chars().next();
            !before.is_some_and(|c| c.is_alphanumeric() || c == '{')
                && !after.is_some_and(|c| c.is_alphanumeric() || c == '}')
        })
        .count()
}

/// The text with each sentence that has X (the text before its period) replaced by the sentences `edit` gives for it,
/// once for each such sentence and each replacement.
fn edit_sentences(text: &str, edit: impl Fn(&str) -> Vec<String>) -> Vec<String> {
    let mut found = Vec::new();
    let mut start = 0;
    for (end, _) in text.match_indices('.') {
        if end + 1 != text.len() && !text[end + 1..].starts_with(' ') {
            continue;
        }
        let sentence = &text[start..end];
        if x_count(sentence) > 0 {
            for edited in edit(sentence) {
                found.push(format!("{}{edited}{}", &text[..start], &text[end..]));
            }
        }
        start = end + 1;
    }
    found
}

/// The text with the tail in front of the period of the sentence that has X, once for each such sentence.
fn insert(text: &str, tail: &str) -> Vec<String> {
    edit_sentences(text, |sentence| vec![format!("{sentence}{tail}")])
}

/// The sentence with `from` replaced by `into`, once.
fn swap(sentence: &str, from: &str, into: &str) -> Option<String> {
    sentence
        .contains(from)
        .then(|| sentence.replacen(from, into, 1))
}

/// The wordings of a sentence with X as the amount of a draw, a mill, a change of life, damage or counters, with the
/// count after "equal to": "draw cards equal to the number of ...", "deals damage equal to ... to any target".
fn equal_to_forms(text: &str, said: &str) -> Vec<String> {
    edit_sentences(text, |sentence| {
        if x_count(sentence) != 1 {
            return Vec::new();
        }
        let mut forms: Vec<String> = Vec::new();
        let verbs: [(&[&str], &str); 2] = [
            (&["draw", "draws", "Draw", "mill", "mills", "Mill"], "cards"),
            (&["lose", "loses", "gain", "gains", "Gain"], "life"),
        ];
        for (verbs, noun) in verbs {
            for verb in verbs {
                forms.extend(swap(
                    sentence,
                    &format!("{verb} X {noun}"),
                    &format!("{verb} {noun} equal to {said}"),
                ));
            }
        }
        if let Some((before, target)) = sentence.cut_once(" deals X damage to ") {
            forms.push(format!("{before} deals damage equal to {said} to {target}"));
            forms.push(format!("{before} deals damage to {target} equal to {said}"));
        }
        // The count follows the objects the verb makes: "put a number of +1/+1 counters on ~ equal to ...".
        for verb in ["Put", "put", "Create", "create"] {
            if let Some((before, rest)) = sentence.cut_once(&format!("{verb} X ")) {
                forms.push(format!("{before}{verb} a number of {rest} equal to {said}"));
            }
        }
        forms
    })
}

/// Whether a condition of the data compares the amount: its X would not be the announced X of a spell.
fn compared(value: &Value, amount: &Value) -> bool {
    match value {
        Value::Object(map) => {
            map.get("Compare").is_some_and(|cmp| {
                cmp.get("left") == Some(amount) || cmp.get("right") == Some(amount)
            }) || map.values().any(|child| compared(child, amount))
        }
        Value::Array(items) => items.iter().any(|child| compared(child, amount)),
        _ => false,
    }
}

/// The ability with the amount in the data written as X.
fn with_x(mut json: Value, amount: &Value) -> Option<Ability> {
    (!compared(&json, amount)).then_some(())?;
    replace(&mut json, amount, &x()).then_some(())?;
    serde_json::from_value(json).ok()
}

/// The wordings of an ability with one count as its amount: X, with the count named at the end of the sentence that
/// says X ("..., where X is the number of artifacts you control") or after "equal to".
fn counted_wordings(json: &Value) -> Vec<String> {
    let mut found = Vec::new();
    counts(json, &mut found);
    if found.len() > 1 {
        return c11e_counted_each(json, &found);
    }
    let [count] = found.as_slice() else {
        return Vec::new();
    };
    let Ok(amount) = serde_json::from_value::<Amount>(count.clone()) else {
        return Vec::new();
    };
    let mut saids = defining::value_texts(&amount);
    saids.extend(defining::their_total_text(&amount));
    let Some(replaced) = with_x(json.clone(), count) else {
        return Vec::new();
    };
    let texts = render::variants(&replaced);
    let mut found = Vec::new();
    // The counters a cost removed are also "that much": "Remove all charge counters from ~: It deals that much damage".
    if matches!(amount, Amount::RemovedThisWay(_)) {
        found.extend(
            texts
                .iter()
                .filter(|text| text.matches(" X ").count() == 1)
                .map(|text| text.swap_once(" X damage", " that much damage"))
                .filter(|text| !text.contains(" X ")),
        );
    }
    for said in &saids {
        let tail = format!(", where X is {said}");
        for text in &texts {
            found.extend(insert(text, &tail));
            found.extend(equal_to_forms(text, said));
            // X named in a sentence of its own after the last one (`rmt0_x_is`).
            if text.ends_with('.') && x_count(text) > 0 {
                found.push(format!("{text} X is {said}."));
            }
        }
    }
    found
}

/// The wordings of an ability with several counts, each in a sentence of its own in the order of the data ("Draw cards
/// equal to that result. Then create a number of Treasure tokens equal to the other result."): every count is written
/// as X and each sentence that says X names its own count, at the end or after "equal to".
fn c11e_counted_each(json: &Value, counts: &[Value]) -> Vec<String> {
    let mut replaced = json.clone();
    for count in counts {
        if compared(json, count) || !replace(&mut replaced, count, &x()) {
            return Vec::new();
        }
    }
    let Ok(replaced) = serde_json::from_value::<Ability>(replaced) else {
        return Vec::new();
    };
    let saids: Option<Vec<Vec<String>>> = counts
        .iter()
        .map(|count| {
            serde_json::from_value::<Amount>(count.clone())
                .ok()
                .map(|amount| defining::value_texts(&amount))
        })
        .collect();
    let Some(saids) = saids else {
        return Vec::new();
    };
    render::variants(&replaced)
        .iter()
        .flat_map(|text| c11e_named_in_turn(text, &saids))
        .collect()
}

/// The text with the k-th sentence that says X naming the k-th count, in every wording of each; none when the sentences
/// that say X are not one for each count.
fn c11e_named_in_turn(text: &str, saids: &[Vec<String>]) -> Vec<String> {
    let mut spans = Vec::new();
    let mut start = 0;
    for (end, _) in text.match_indices('.') {
        if end + 1 != text.len() && !text[end + 1..].starts_with(' ') {
            continue;
        }
        if x_count(&text[start..end]) > 0 {
            spans.push((start, end));
        }
        start = end + 1;
    }
    if spans.len() != saids.len() {
        return Vec::new();
    }
    // The last sentence first, so the spans of those before it stay where they are.
    let mut found = vec![text.to_owned()];
    for ((start, end), said) in spans.iter().zip(saids).rev() {
        found = found
            .iter()
            .flat_map(|text| {
                let sentence = format!("{}.", &text[*start..*end]);
                let mut forms: Vec<String> = said
                    .iter()
                    .flat_map(|said| {
                        let mut forms = insert(&sentence, &format!(", where X is {said}"));
                        forms.extend(equal_to_forms(&sentence, said));
                        forms
                    })
                    .collect();
                // The other result of a roll is said in a sentence that opens with "Then".
                if said.iter().any(|said| said == "the other result") {
                    let opened: Vec<String> =
                        forms.iter().filter_map(|form| c11e_then(form)).collect();
                    forms.extend(opened);
                }
                forms.dedup();
                forms
                    .into_iter()
                    .map(|form| {
                        format!(
                            "{}{}{}",
                            &text[..*start],
                            form.trim_end_matches('.'),
                            &text[*end..]
                        )
                    })
                    .collect::<Vec<_>>()
            })
            .collect();
    }
    found
}

/// The sentence opened with "Then" (after the space that follows the sentence before it).
fn c11e_then(sentence: &str) -> Option<String> {
    let body = sentence.strip_prefix(' ')?;
    let mut letters = body.chars();
    let first = letters.next()?;
    Some(format!(
        " Then {}{}",
        first.to_lowercase(),
        letters.as_str()
    ))
}

/// The wordings of an ability with one characteristic of an object or one count as its amount, in the sentence that
/// says X and names it at its end. Empty for any other ability.
pub(super) fn wordings(ability: &Ability) -> Vec<String> {
    let Some(json) = value_of(ability) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    stats(&json, &mut found);
    let [stat] = found.as_slice() else {
        return if found.is_empty() {
            counted_wordings(&json)
        } else {
            Vec::new()
        };
    };
    let Ok(Amount::Stat { of, stat: kind }) = serde_json::from_value(stat.clone()) else {
        return Vec::new();
    };
    let Some(replaced) = with_x(json.into(), stat) else {
        return Vec::new();
    };
    let said = tails(&of, kind);
    let texts = render::variants(&replaced);
    let mut found: Vec<String> = texts
        .iter()
        .flat_map(|text| {
            said.iter()
                .flat_map(|said| insert(text, &format!(", where X is {said}")))
        })
        .collect();
    // What a cost took is also worded after "equal to" ("draw cards equal to the sacrificed creature's power").
    if of == Ref::Paid {
        for text in &texts {
            for said in &said {
                found.extend(equal_to_forms(text, said));
            }
        }
    }
    found
}

/// The wordings of an ability with one characteristic of an object as its amount that put it after "equal to"
/// ("~ deals damage equal to its power to target opponent"). No template reads them: only the proposal checker writes
/// them.
pub(super) fn equal_to_wordings(ability: &Ability) -> Vec<String> {
    let Some(json) = value_of(ability) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    stats(&json, &mut found);
    let [stat] = found.as_slice() else {
        return Vec::new();
    };
    let Ok(Amount::Stat { of, stat: kind }) = serde_json::from_value(stat.clone()) else {
        return Vec::new();
    };
    let Some(replaced) = with_x(json.into(), stat) else {
        return Vec::new();
    };
    let said = tails(&of, kind);
    let mut wordings = Vec::new();
    for text in render::variants(&replaced) {
        for said in &said {
            wordings.extend(equal_to_forms(&text, said));
        }
    }
    wordings
}
