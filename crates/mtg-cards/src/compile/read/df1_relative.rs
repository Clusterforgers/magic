//! df1: a quality of a group said after the group in a relative clause, as the print says it: "each other creature you
//! control that's a Werewolf or a Wolf", "the number of permanents you control that are creatures and/or Vehicles",
//! "creatures you control that are enchanted". The writers word the group without the quality and with each of its
//! qualities in the quality's place; the word a quality changes there (the noun, or a word before it) names the quality in
//! a clause after the group's noun, its controller and its zone.

use crate::compile::read::ability_json::value_of;
use crate::compile::read::distinct::Distinct as _;
use crate::seek::Seek as _;
use std::cell::Cell;

use serde_json::{Value, json};

use super::cp8_unions::{PLAIN, text_of, words};
use crate::ability::Ability;

/// How many wordings of the group and of each quality the rule compares.
const DF1_TAKE: usize = 6;

thread_local! {
    /// Whether the rule is writing a group or a quality now: their wordings say no quality in a clause again.
    static WRITING: Cell<bool> = const { Cell::new(false) };
}

/// Marks the rule as writing until it is dropped, also when a writer panics.
struct Writing;

impl Writing {
    /// Marks the rule as writing.
    fn start() -> Self {
        WRITING.set(true);
        Writing
    }
}

impl Drop for Writing {
    fn drop(&mut self) {
        WRITING.set(false);
    }
}

/// The words after a group's noun that are still the group's: its controller, owner, zone or mana value.
const AFTER: [&[&str]; 11] = [
    &["you", "control"],
    &["you", "don't", "control"],
    &["an", "opponent", "controls"],
    &["your", "opponents", "control"],
    &["they", "control"],
    &["that", "player", "controls"],
    &["you", "own"],
    &["in", "your", "graveyard"],
    &["in", "all", "graveyards"],
    &["in", "your", "hand"],
    &["with", "mana", "value", "X", "or", "less"],
];

/// The nouns after a type that still name the group: "creature card", "artifact spells".
const NOUNS: [&str; 6] = ["card", "cards", "spell", "spells", "token", "tokens"];

/// The nouns a group is named by before a quality narrows it.
const GROUPS: [&str; 20] = [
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
];

/// What a quality changes in the group's words: the noun at a place, or a word before the noun there.
struct Change {
    /// Where the group's noun stands.
    at: usize,
    /// The word the quality puts there.
    word: String,
    /// Whether the word stands for the noun rather than before it.
    noun: bool,
}

/// The wordings of an ability whose group has a quality, or a group of qualities, the print says in a clause after it.
pub(super) fn df1_relative_wordings(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    if WRITING.get() || super::written_memo::in_parts() {
        return;
    }
    let Some(value) = value_of(ability) else {
        return;
    };
    let Some(quality) = find(&value) else {
        return;
    };
    let colored = is_colored(&quality);
    // An ability no other writer words stays unworded: a clause the print does not use would read as other text. The
    // print has one wording for a colored object.
    if texts.is_empty() && !colored {
        return;
    }
    let members: Vec<Value> = match quality.get("AnyOf").and_then(Value::as_array) {
        Some(parts) => parts.clone(),
        // One color finds the place of the clause.
        None if colored => vec![json!({ "Color": "Green" })],
        None => vec![quality.clone()],
    };
    let (groups, each) = {
        let _writing = Writing::start();
        let groups = wordings(&value, &quality, None, written);
        let each: Vec<Vec<Vec<String>>> = members
            .iter()
            .map(|member| wordings(&value, &quality, Some(member), written))
            .collect();
        (groups, each)
    };
    for group in &groups {
        let Some(mut changes) = changes(group, &each) else {
            continue;
        };
        if colored {
            for change in &mut changes {
                "one or more colors".clone_into(&mut change.word);
            }
        }
        let said = clauses(group, &changes);
        let negated = said
            .iter()
            .filter(|_| colored)
            .map(|text| {
                text.swap_all("that are one or more colors", "that aren't colorless")
                    .swap_all("that's one or more colors", "that isn't colorless")
            })
            .collect::<Vec<_>>();
        texts.add_new(said.into_iter().chain(negated));
    }
}

/// The first quality in a list of a group's qualities that the print may say in a clause: a group of two to four
/// single qualities, what is attached to the object, or having a color.
fn find(value: &Value) -> Option<Value> {
    match value {
        Value::Array(items) => {
            if items.len() > 1
                && let Some(found) = items.iter().find(|item| candidate(item))
            {
                return Some(found.clone());
            }
            items.iter().find_map(find)
        }
        Value::Object(map) => map.values().find_map(find),
        _ => None,
    }
}

/// Whether a quality is said in a clause: a group of two to four single qualities, what is attached to the object, or
/// having a color.
fn candidate(item: &Value) -> bool {
    match item.get("AnyOf").and_then(Value::as_array) {
        Some(parts) => (2..=4).contains(&parts.len()) && parts.iter().all(single),
        None => item.get("HasAttached").is_some() || is_colored(item),
    }
}

/// Whether a quality is that of having a color.
fn is_colored(quality: &Value) -> bool {
    quality.get("Not").and_then(Value::as_str) == Some("Colorless")
}

/// Whether a quality is one of a type, a subtype, a supertype, a color or what is attached to the object.
fn single(part: &Value) -> bool {
    part.as_object().is_some_and(|map| {
        map.len() == 1
            && map.keys().all(|key| {
                matches!(
                    key.as_str(),
                    "Type" | "Subtype" | "Supertype" | "Color" | "HasAttached"
                )
            })
    })
}

/// The first wordings of the ability with the quality given way to the member, or taken away, as words.
fn wordings(
    value: &Value,
    quality: &Value,
    member: Option<&Value>,
    written: fn(&Ability) -> Vec<String>,
) -> Vec<Vec<String>> {
    let Ok(ability) = serde_json::from_value::<Ability>(put(value, quality, member)) else {
        return Vec::new();
    };
    written(&ability)
        .into_iter()
        .take(DF1_TAKE)
        .map(|text| words(&text))
        .collect()
}

/// The value with every copy of the quality in a list given way to the member, or taken away.
fn put(value: &Value, quality: &Value, member: Option<&Value>) -> Value {
    match value {
        Value::Array(items) => items
            .iter()
            .filter_map(|item| {
                if item == quality {
                    member.cloned()
                } else {
                    Some(put(item, quality, member))
                }
            })
            .collect(),
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(key, child)| (key.clone(), put(child, quality, member)))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// What each member changes in the group's words, the first wording of each that changes the noun at one place.
fn changes(group: &[String], each: &[Vec<Vec<String>>]) -> Option<Vec<Change>> {
    let mut found: Vec<Change> = Vec::with_capacity(each.len());
    for wordings in each {
        let change = wordings.iter().find_map(|with| {
            change(group, with)
                .filter(|change| found.first().is_none_or(|first| first.at == change.at))
        })?;
        found.push(change);
    }
    Some(found)
}

/// What the member's words change in the group's: its noun, or a word put before it.
fn change(group: &[String], with: &[String]) -> Option<Change> {
    let front = group
        .iter()
        .zip(with)
        .take_while(|(one, other)| one == other)
        .count();
    let shortest = group.len().min(with.len());
    let back = group
        .iter()
        .rev()
        .zip(with.iter().rev())
        .take_while(|(one, other)| one == other)
        .count()
        .min(shortest - front);
    let noun = group.get(front)?;
    if !GROUPS.contains(&noun.to_lowercase().as_str()) {
        return None;
    }
    let own = &group[front..group.len() - back];
    let new = &with[front..with.len() - back];
    let (word, replaces) = match (own, new) {
        ([_], [word]) => (word, true),
        ([], [word]) => (word, false),
        ([own], [word, same]) if same.eq_ignore_ascii_case(own) => (word, false),
        _ => return None,
    };
    let word = lowered(word);
    // A word before the noun names a kind when it keeps its capital inside a sentence: a subtype ("Wolf creatures").
    let noun = replaces || word.starts_with(char::is_uppercase);
    Some(Change {
        at: front,
        word,
        noun,
    })
}

/// The word as it stands inside a sentence: a type, a color or another plain word in lower case, a subtype as it is.
fn lowered(word: &str) -> String {
    let lower = word.to_lowercase();
    if PLAIN.contains(&lower.as_str()) || GROUPS.contains(&lower.as_str()) {
        lower
    } else {
        word.to_owned()
    }
}

/// The group's wording with the members said in a clause after the group: "that's a Werewolf or a Wolf", "that are
/// creatures and/or Vehicles", the article before each member or before the first alone.
fn clauses(group: &[String], changes: &[Change]) -> Vec<String> {
    let Some(at) = changes.first().map(|change| change.at) else {
        return Vec::new();
    };
    let plural = group[at].ends_with('s');
    let mut end = at + 1;
    while group
        .get(end)
        .is_some_and(|word| NOUNS.contains(&word.as_str()))
    {
        end += 1;
    }
    if let Some(after) = AFTER.iter().find(|after| {
        group.get(end..end + after.len()).is_some_and(|words| {
            words
                .iter()
                .zip(after.iter())
                .all(|(word, after)| word == after)
        })
    }) {
        end += after.len();
    }
    let said: Vec<(Option<&str>, String)> = changes
        .iter()
        .map(|change| member(change, plural))
        .collect();
    let mut forms = vec![said.clone()];
    if said.len() > 1 && said.iter().all(|(article, _)| article.is_some()) {
        forms.push(
            said.iter()
                .enumerate()
                .map(|(at, (article, word))| (article.filter(|_| at == 0), word.clone()))
                .collect(),
        );
    }
    let opening: &[&str] = if plural {
        &["that", "are"]
    } else {
        &["that's"]
    };
    let mut texts = Vec::new();
    for form in &forms {
        for join in ["or", "and/or"] {
            let mut clause: Vec<String> = opening.iter().map(|word| (*word).to_owned()).collect();
            clause.extend(listed(form, join));
            let mut all = group[..end].to_vec();
            all.extend(clause);
            all.extend(group[end..].iter().cloned());
            let text = text_of(&all);
            if !texts.contains(&text) {
                texts.push(text);
            }
            if form.len() == 1 {
                break;
            }
        }
    }
    texts
}

/// A member's words in the clause: a noun with its article ("a Werewolf") or in its plural ("Werewolves"), a word
/// before the noun as it is ("enchanted", "green").
fn member(change: &Change, plural: bool) -> (Option<&'static str>, String) {
    if !change.noun {
        return (None, change.word.clone());
    }
    if plural {
        let word = if change.word.ends_with('s') {
            change.word.clone()
        } else {
            super::subtypes::plural_subtype(&change.word)
        };
        return (None, word);
    }
    let article = if change
        .word
        .starts_with(['A', 'E', 'I', 'O', 'U', 'a', 'e', 'i', 'o', 'u'])
    {
        "an"
    } else {
        "a"
    };
    (Some(article), change.word.clone())
}

/// The members' words joined: "A or B", "A, B, and/or C".
fn listed(said: &[(Option<&str>, String)], join: &str) -> Vec<String> {
    let mut all = Vec::new();
    let last = said.len().saturating_sub(1);
    for (at, (article, word)) in said.iter().enumerate() {
        if at > 0 {
            if said.len() > 2 {
                all.push(",".to_owned());
            }
            if at == last {
                all.push(join.to_owned());
            }
        }
        if let Some(article) = article {
            all.push((*article).to_owned());
        }
        all.push(word.clone());
    }
    all
}
