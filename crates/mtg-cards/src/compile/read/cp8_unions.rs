//! cp8: a group made of groups (`AnyOf`, a member "not (not A or not B)" being A and B together) or a sum of two counts,
//! said as the print says it: each group in its own words, joined by "and" for the objects a change applies to or that
//! are counted among ("Skeletons you control and other Zombies you control get +1/+1", "this creature and other Vampire
//! creatures you control get +2/+1", "the greatest power among other Dragons you control and Dragon cards in your
//! graveyard"), by "or" for one object of them ("as long as you control another Merfolk or an Island", "target
//! enchanted creature or enchantment creature you control", "for each creature you control with first strike or double
//! strike", "no opponent controls a white or blue creature") and by "plus" for counts of groups apart ("the number of
//! Elves you control plus the number of Elf cards in your graveyard"). The writers word the ability once for each
//! group alone; the words those wordings differ in are the groups' own, the words they share are said once around them,
//! a verb of one object stands for the same verb of several, and two objects alone each get the change ("This creature
//! and enchanted creature each get +1/+1").

use crate::compile::read::ability_json::value_of;
use serde_json::Value;

use crate::ability::Ability;

/// The most wordings of each group alone that are joined.
const CP8_UNION_TAKE: usize = 3;

/// The most words of a group's own words.
const CP8_PHRASE: usize = 6;

/// The most changes of an ability whose groups are written alone.
const CP8_MOST_CHANGES: usize = 3;

/// The most words the groups' own words take from the words the two wordings share, before and after them.
const CP8_BACK: usize = 3;

/// How the print joins the groups.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Join {
    /// The objects a change applies to, or among which the greatest is taken: "and".
    All,
    /// One object of the groups, a target or what a condition asks for: "or".
    One,
    /// A number of objects of the groups: "or" for one quality, "and" and "plus" for groups apart.
    Number,
}

/// Where the groups stand in the ability and how the print joins them.
#[derive(Debug)]
struct Site {
    /// Whether the groups are the counts of a sum.
    sum: bool,
    /// The join.
    join: Join,
    /// Whether the groups are of a target of several objects ("one, two, or three target white and/or blue creatures").
    several: bool,
    /// What stands in the group's place for each group: the items spliced into the list, or the count in the sum's place.
    members: Vec<Vec<Value>>,
    /// The `AnyOf` item or the sum, every copy of which gives way to the group.
    union: Value,
}

/// What the walk knows of the place it is at.
#[derive(Debug, Clone, Copy, Default)]
struct Context {
    /// Inside a target's description: whether the target is of several objects.
    target: Option<bool>,
    /// Inside the objects a change applies to.
    affected: bool,
    /// Inside a comparison: whether it asks for one object or none ("you control a ...", "no opponent controls a ...").
    compared: Option<bool>,
    /// Inside the objects the greatest of a quality is taken among.
    greatest: bool,
}

/// The wordings of an ability with a group made of groups, or a sum of two counts, that no writer words.
pub(super) fn cp8_union_wordings(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    // Only an ability no other writer words, and not a part a join encloses: the groups alone are each written whole.
    if !texts.is_empty() || super::written_memo::in_parts() {
        return;
    }
    let Some(value) = value_of(ability) else {
        return;
    };
    // More than three changes the print says in parts the writers join; each group alone would write them all again.
    if changes(&value) > CP8_MOST_CHANGES {
        return;
    }
    let Some(site) = find(&value, Context::default()) else {
        return;
    };
    let members = &site.members;
    // Four groups of two qualities each from two choices ("creature or planeswalker that's blue or red") are no list.
    if product(members) {
        return;
    }
    let joins: Vec<&str> = match site.join {
        Join::All => vec!["and"],
        Join::One if site.several => vec!["or", "and/or"],
        Join::One => vec!["or"],
        Join::Number if site.sum => vec!["plus"],
        Join::Number if members.iter().all(|member| member.len() == 1) => vec!["or", "and/or"],
        Join::Number if members.len() == 2 && apart(&members[0], &members[1]) => {
            vec!["and", "plus"]
        }
        Join::Number => return,
    };
    // Of two groups a few wordings each, of more the first wording of each.
    let take = if members.len() == 2 {
        CP8_UNION_TAKE
    } else {
        1
    };
    let wordings: Vec<Vec<String>> = members
        .iter()
        .map(|member| {
            with_member(&value, &site, member)
                .map_or_default(|alone| written(&alone).into_iter().take(take).collect())
        })
        .collect();
    let mut found = Vec::new();
    let mut chosen: Vec<&str> = Vec::with_capacity(wordings.len());
    combine(&wordings, &mut chosen, &mut |texts| {
        for join in &joins {
            joined(texts, join, &mut found);
        }
    });
    for text in found {
        if !texts.contains(&text) {
            texts.push(text);
        }
    }
}

/// Whether the groups are the four of two choices of two: each of two qualities, four qualities, each in two groups.
fn product(members: &[Vec<Value>]) -> bool {
    if members.len() != 4 || members.iter().any(|member| member.len() != 2) {
        return false;
    }
    let mut qualities: Vec<&Value> = Vec::new();
    for quality in members.iter().flatten() {
        if !qualities.contains(&quality) {
            qualities.push(quality);
        }
    }
    qualities.len() == 4
        && qualities.iter().all(|quality| {
            members
                .iter()
                .filter(|member| member.contains(quality))
                .count()
                == 2
        })
}

/// How many changes the continuous effects and statics of the value make.
fn changes(value: &Value) -> usize {
    match value {
        Value::Object(map) => map
            .iter()
            .map(|(key, child)| match (key.as_str(), child) {
                ("mods", Value::Array(mods)) => mods.len() + changes(child),
                _ => changes(child),
            })
            .sum(),
        Value::Array(items) => items.iter().map(changes).sum(),
        _ => 0,
    }
}

/// Calls `each` with every choice of one wording of each group.
fn combine<'a>(
    wordings: &'a [Vec<String>],
    chosen: &mut Vec<&'a str>,
    each: &mut dyn FnMut(&[&str]),
) {
    let Some(next) = wordings.get(chosen.len()) else {
        each(chosen);
        return;
    };
    for text in next {
        chosen.push(text);
        combine(wordings, chosen, each);
        chosen.pop();
    }
}

/// The first group made of groups in the value, and how the print joins them there.
fn find(value: &Value, context: Context) -> Option<Site> {
    match value {
        Value::Object(map) => {
            for (key, child) in map {
                let mut inner = context;
                match key.as_str() {
                    "targets" => inner.target = Some(false),
                    "what" if context.target.is_some() => {
                        inner.target = Some(several(map.get("bounds")));
                    }
                    "affected" => inner.affected = true,
                    "Greatest" => inner.greatest = true,
                    "Compare" if child.get("left").is_some() => {
                        inner.compared = Some(asks_for_one(child));
                    }
                    "Sum" => {
                        if let Some(site) = sum_site(child, context) {
                            return Some(site);
                        }
                    }
                    _ => {}
                }
                if matches!(
                    key.as_str(),
                    "Each" | "Object" | "Count" | "of" | "selector"
                ) && let Some(site) = list_site(child, key, inner)
                {
                    return Some(site);
                }
                let site = find(child, inner);
                if site.is_some() {
                    return site;
                }
            }
            None
        }
        Value::Array(items) => {
            for item in items {
                let site = find(item, context);
                if site.is_some() {
                    return site;
                }
            }
            None
        }
        _ => None,
    }
}

/// Whether a comparison asks whether there is one object or none: "at least one", "more than none", "none".
fn asks_for_one(compare: &Value) -> bool {
    let op = compare.get("op").and_then(Value::as_str);
    let right = compare.get("right").and_then(Value::as_i64);
    matches!(
        (op, right),
        (Some("Ge" | "Lt"), Some(1)) | (Some("Gt" | "Eq"), Some(0))
    )
}

/// Whether a target's bounds let it be several objects: up to two, X, any number.
fn several(bounds: Option<&Value>) -> bool {
    bounds
        .and_then(|bounds| bounds.get("max"))
        .is_some_and(|max| max.as_i64() != Some(1))
}

/// A group made of groups in a list of qualities, with the join of the place.
fn list_site(list: &Value, key: &str, context: Context) -> Option<Site> {
    let items = list.as_array()?;
    let (at, parts) = items.iter().enumerate().find_map(|(at, item)| {
        let parts = item.get("AnyOf")?.as_array()?;
        (2..=4).contains(&parts.len()).then_some((at, parts))
    })?;
    let union = items.get(at)?.clone();
    let join = if context.target.is_some() {
        Join::One
    } else if let Some(one) = context.compared {
        if !one {
            return None;
        }
        Join::One
    } else if key == "Count" {
        Join::Number
    } else if context.greatest || context.affected {
        Join::All
    } else {
        return None;
    };
    Some(Site {
        sum: false,
        join,
        several: context.target == Some(true),
        members: parts.iter().map(together).collect(),
        union,
    })
}

/// A sum of two counts compared with one or none ("you control a ... or a ...") or said as a number ("the number of ...
/// plus the number of ...").
fn sum_site(sum: &Value, context: Context) -> Option<Site> {
    let [first, second] = sum.as_array()?.as_slice() else {
        return None;
    };
    if first.get("Count").is_none() || second.get("Count").is_none() {
        return None;
    }
    let join = match context.compared {
        Some(true) => Join::One,
        Some(false) => return None,
        None => Join::Number,
    };
    Some(Site {
        sum: true,
        join,
        several: false,
        members: vec![vec![first.clone()], vec![second.clone()]],
        union: serde_json::json!({ "Sum": sum }),
    })
}

/// The qualities a group holds together: those of "not (not A or not B)", else the group itself.
pub(super) fn together(group: &Value) -> Vec<Value> {
    group
        .get("Not")
        .and_then(|not| not.get("AnyOf"))
        .and_then(Value::as_array)
        .and_then(|parts| {
            parts
                .iter()
                .map(|part| part.get("Not").cloned())
                .collect::<Option<Vec<_>>>()
        })
        .unwrap_or_else(|| vec![group.clone()])
}

/// Whether two groups of qualities held together share no object: they are in different zones.
fn apart(first: &[Value], second: &[Value]) -> bool {
    let zone = |group: &[Value]| {
        group
            .iter()
            .find_map(|quality| quality.get("In").and_then(Value::as_str).map(str::to_owned))
            .unwrap_or_else(|| "Battlefield".to_owned())
    };
    zone(first) != zone(second)
}

/// The ability with one group in the place of the groups, wherever they stand.
fn with_member(value: &Value, site: &Site, member: &[Value]) -> Option<Ability> {
    serde_json::from_value(replaced(value, site, member)).ok()
}

/// The value with every copy of the groups given way to one group: its qualities in the list the `AnyOf` stood in, its
/// count in the sum's place; one object alone is the object ("this creature", "enchanted creature").
fn replaced(value: &Value, site: &Site, member: &[Value]) -> Value {
    match value {
        Value::Object(map) => {
            let mut changed = serde_json::Map::new();
            for (key, child) in map {
                let child = match member {
                    [count] if site.sum && *child == site.union => count.clone(),
                    _ => replaced(child, site, member),
                };
                if key == "Each"
                    && map.len() == 1
                    && !site.sum
                    && child != map[key]
                    && let Some([only]) = child.as_array().map(Vec::as_slice)
                {
                    match only {
                        Value::String(word) if word == "This" => return only.clone(),
                        Value::Object(inner) if inner.len() == 1 && inner.contains_key("Is") => {
                            return inner["Is"].clone();
                        }
                        _ => {}
                    }
                }
                changed.insert(key.clone(), child);
            }
            Value::Object(changed)
        }
        Value::Array(items) => {
            let mut changed = Vec::with_capacity(items.len());
            for item in items {
                if *item == site.union {
                    match member {
                        [count] if site.sum => changed.push(count.clone()),
                        _ => changed.extend(member.iter().cloned()),
                    }
                } else {
                    changed.push(replaced(item, site, member));
                }
            }
            Value::Array(changed)
        }
        other => other.clone(),
    }
}

/// A verb of one object and the same verb of several.
const VERBS: [(&str, &str); 11] = [
    ("gets", "get"),
    ("has", "have"),
    ("is", "are"),
    ("gains", "gain"),
    ("loses", "lose"),
    ("becomes", "become"),
    ("doesn't", "don't"),
    ("isn't", "aren't"),
    ("deals", "deal"),
    ("attacks", "attack"),
    ("blocks", "block"),
];

/// The verb of several objects for a verb of one, any other word as it is.
fn many(word: &str) -> &str {
    VERBS
        .iter()
        .find(|(one, _)| *one == word)
        .map_or(word, |(_, several)| several)
}

/// The words of a text, a period or a comma at a word's end a word of its own.
pub(super) fn words(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    for word in text.split(' ') {
        match word.strip_suffix(['.', ',']) {
            Some(stem) if !stem.is_empty() && !stem.ends_with('"') => {
                found.push(stem.to_owned());
                found.push(word[stem.len()..].to_owned());
            }
            _ => found.push(word.to_owned()),
        }
    }
    found
}

/// The text of words, with no space before a period or a comma.
pub(super) fn text_of(words: &[String]) -> String {
    let mut text = String::new();
    for word in words {
        if !text.is_empty() && word != "." && word != "," {
            text.push(' ');
        }
        text.push_str(word);
    }
    text
}

/// Words that open a group in the print with a capital only at the start of a sentence.
pub(super) const PLAIN: [&str; 45] = [
    "other",
    "another",
    "each",
    "all",
    "this",
    "target",
    "enchanted",
    "equipped",
    "creatures",
    "creature",
    "artifact",
    "artifacts",
    "enchantment",
    "enchantments",
    "land",
    "lands",
    "planeswalker",
    "planeswalkers",
    "permanent",
    "permanents",
    "instant",
    "sorcery",
    "spell",
    "spells",
    "card",
    "cards",
    "token",
    "tokens",
    "tapped",
    "untapped",
    "attacking",
    "blocking",
    "basic",
    "legendary",
    "snow",
    "white",
    "blue",
    "black",
    "red",
    "green",
    "colorless",
    "multicolored",
    "modified",
    "up",
    "an",
];

/// The group's words after the start of a sentence: a plain word ("White", "Nonblack", "Artifact") in lower case, a
/// subtype or a name as it is.
fn inside(words: &[String]) -> Vec<String> {
    let mut words = words.to_vec();
    if let Some(first) = words.first_mut() {
        let lower = first.to_lowercase();
        if PLAIN.contains(&lower.as_str()) || lower == "a" || lower.starts_with("non") {
            *first = lower;
        }
    }
    words
}

/// The group's words at the start of a sentence.
fn opening(words: &[String]) -> Vec<String> {
    let mut words = words.to_vec();
    if let Some(first) = words.first_mut() {
        *first = super::render::capitalize(first);
    }
    words
}

/// The words after objects joined by "and": the verbs of several, the first one after "each" or not.
fn of_several(tail: &[String]) -> Vec<Vec<String>> {
    let Some(first) = tail.first() else {
        return Vec::new();
    };
    if many(first) == first {
        return Vec::new();
    }
    let mut plural: Vec<String> = Vec::with_capacity(tail.len());
    for (at, word) in tail.iter().enumerate() {
        let after_and = at > 0 && tail[at - 1] == "and";
        if at == 0 || after_and {
            plural.push(many(word).to_owned());
        } else {
            plural.push(word.clone());
        }
    }
    let mut each = vec!["each".to_owned()];
    each.extend(plural.iter().cloned());
    vec![each, plural]
}

/// How many words two wordings share at the start.
fn shared_front(one: &[String], other: &[String]) -> usize {
    one.iter()
        .zip(other)
        .take_while(|(left, right)| left == right)
        .count()
}

/// How many words two wordings share at the end, a verb of one object the same as the verb of several.
fn shared_back(one: &[String], other: &[String]) -> usize {
    one.iter()
        .rev()
        .zip(other.iter().rev())
        .take_while(|(left, right)| many(left) == many(right))
        .count()
}

/// The groups' own words joined: "A and B", "A, B, and C".
fn listed(groups: &[Vec<String>], join: &str) -> Vec<String> {
    let mut all = Vec::new();
    let last = groups.len().saturating_sub(1);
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

/// Whether the words are a group's phrase: no sentence break, comma, colon, dash, quote or line, no verb or amount, a
/// few words at most.
fn phrase(words: &[String]) -> bool {
    words.len() <= CP8_PHRASE
        && words.iter().all(|word| {
            !matches!(word.as_str(), "." | "," | ":")
                && !word.contains(['\n', '\u{2014}', '"', '{', '/'])
                && !VERBS
                    .iter()
                    .any(|(one, several)| word == one || word == several)
        })
}

/// The groups of one object each joined by "or" with the article said once, before the first ("an artifact or
/// creature you control"), when each group opens with one.
fn bare_after_first(groups: &[Vec<String>], join: &str) -> Option<Vec<Vec<String>>> {
    let article = |group: &Vec<String>| {
        group.len() > 1 && matches!(group[0].to_lowercase().as_str(), "a" | "an")
    };
    if join == "and" || join == "plus" || groups.len() < 2 || !groups.iter().all(article) {
        return None;
    }
    let mut bare = groups.to_vec();
    for group in bare.iter_mut().skip(1) {
        group.remove(0);
    }
    Some(bare)
}

/// The texts of wordings that differ in the words of their groups, joined: the shared words before and after said once,
/// up to three of them said with each group, in the order of the groups and the other way round.
fn joined(texts: &[&str], join: &str, found: &mut Vec<String>) {
    let all: Vec<Vec<String>> = texts.iter().map(|text| words(text)).collect();
    let Some((first, rest)) = all.split_first() else {
        return;
    };
    let shortest = all.iter().map(Vec::len).min().unwrap_or(0);
    let front = rest
        .iter()
        .map(|other| shared_front(first, other))
        .min()
        .unwrap_or(0)
        .min(shortest);
    let back = rest
        .iter()
        .map(|other| shared_back(first, other))
        .min()
        .unwrap_or(0)
        .min(shortest - front);
    if front + back >= shortest {
        return;
    }
    // The words each group has of its own are a phrase.
    if !all
        .iter()
        .all(|words| phrase(&words[front..words.len() - back]))
    {
        return;
    }
    // A verb said of one object in one wording and of several in another is said of several.
    let shared: Vec<String> = (0..back)
        .map(|at| {
            let word = &first[first.len() - back + at];
            let same = rest
                .iter()
                .all(|other| other[other.len() - back + at] == *word);
            if same {
                word.clone()
            } else {
                many(word).to_owned()
            }
        })
        .collect();
    for before in 0..=front.min(CP8_BACK) {
        for after in 0..=back.min(CP8_BACK) {
            let head = &first[..front - before];
            let own: Vec<Vec<String>> = all
                .iter()
                .map(|words| words[front - before..words.len() - back + after].to_vec())
                .collect();
            // The words each group says again are of its phrase, never a verb or an amount after it.
            if !own.iter().all(|group| phrase(group)) {
                continue;
            }
            let tail = &shared[after..];
            let mut tails = vec![tail.to_vec()];
            if join == "and" {
                tails.extend(of_several(tail));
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
                    .map(|(at, group)| {
                        if at == 0 && start {
                            opening(group)
                        } else {
                            inside(group)
                        }
                    })
                    .collect();
                let bare = bare_after_first(&groups, join);
                for groups in std::iter::once(&groups).chain(bare.as_ref()) {
                    for tail in &tails {
                        let mut words = head.to_vec();
                        words.extend(listed(groups, join));
                        words.extend(tail.iter().cloned());
                        let text = text_of(&words);
                        if !found.contains(&text) {
                            found.push(text);
                        }
                    }
                }
            }
        }
    }
}
