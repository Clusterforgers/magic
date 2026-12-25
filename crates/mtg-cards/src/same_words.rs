//! Same words, same rules: the clauses of printed cards with the rules that stand for them in a normal form, so that two
//! cards whose clauses say the same and whose rules differ are found.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value};

use crate::card::Card;
use crate::compile::compile;
use crate::proposal::ClauseState;
use crate::proposal::pairing::pair_card;
use crate::support::PrintedCard;

/// The words of the clauses one ability stands for, and what it reads as.
type WordsAndValues<'a> = (Vec<&'a str>, Vec<Value>);

/// The keys whose lists have an order that matters.
const ORDERED: &[&str] = &[
    "effects",
    "then",
    "otherwise",
    "paid",
    "unpaid",
    "first",
    "second",
    "modes",
    "targets",
];

/// The nouns a card calls itself by after "this".
const NOUNS: &[&str] = &[
    "creature",
    "artifact",
    "enchantment",
    "land",
    "permanent",
    "aura",
    "equipment",
    "vehicle",
    "planeswalker",
    "spell",
    "card",
    "class",
    "token",
];

/// The clauses of a card that rules stand for: the words, with the card's name and "this creature" as `~`, and the rules
/// in the normal form.
pub fn clauses(card: &Card, printed: &PrintedCard) -> Vec<(String, String)> {
    let all = compile(printed).clauses;
    let whole = pair_card(card, &all, printed);
    let paired = whole.clauses;
    let of = |state: &ClauseState| match state {
        ClauseState::Reads { ability }
        | ClauseState::Unwritten { ability, .. }
        | ClauseState::Differs { ability, .. } => Some(*ability),
        ClauseState::Manual { .. } | ClauseState::Open => None,
    };
    // An ability may stand for several clauses, and several for one: those a clause does not name have its place, and one
    // without a place belongs to the one before it.
    let mut read: BTreeMap<(usize, usize), WordsAndValues<'_>> = BTreeMap::new();
    let mut starts: BTreeMap<(usize, u32), usize> = BTreeMap::new();
    for clause in &paired {
        if let Some(ability) = of(&clause.state) {
            let (words, _) = read.entry((clause.face, ability)).or_default();
            words.push(&clause.text);
            starts.insert((clause.face, clause.span.start), ability);
        }
    }
    for (face, rules) in card.faces.iter().enumerate() {
        let places = whole.places.get(face).map_or(&[][..], Vec::as_slice);
        let mut before = None;
        for (at, ability) in rules.abilities.iter().enumerate() {
            if (whole.strays.iter()).any(|stray| (stray.face, stray.ability) == (face, at)) {
                continue;
            }
            let place = places.get(at).copied().flatten();
            let shared = place.and_then(|start| starts.get(&(face, start)).copied());
            let named = read.contains_key(&(face, at)).then_some(at);
            before = named.or(shared).or(before);
            if let Some((_, rules)) = before.and_then(|first| read.get_mut(&(face, first)))
                && let Ok(ability) = serde_json::to_value(ability)
            {
                rules.push(normal(ability, &printed.name));
            }
        }
    }
    (read.into_values())
        .map(|(said, rules)| (words(&said.join("\n")), Value::Array(rules).to_string()))
        .collect()
}

/// The words of a clause in lowercase, with "this creature" and its like as `~`.
fn words(text: &str) -> String {
    let mut out = text.to_lowercase();
    for noun in NOUNS {
        out = out.replace(&format!("this {noun}"), "~");
    }
    out
}

/// The normal form of an ability's rules: lists without an order sorted, the names steps give each other numbered in the
/// order they are given, the name of the card as `~`, and what a trigger on the card itself is about written as the card.
fn normal(mut rules: Value, name: &str) -> Value {
    replaced(&mut rules, name, "~");
    itself(&mut rules);
    let mut names = Vec::new();
    given(&rules, &mut names);
    renamed(&mut rules, &names);
    sorted(&mut rules, "");
    rules
}

/// Writes `Triggering` as `This` in the steps of a trigger on the card itself, and leaves out a `source` of damage that is
/// the card.
fn itself(rules: &mut Value) {
    match rules {
        Value::Array(all) => all.iter_mut().for_each(itself),
        Value::Object(fields) => {
            if fields.contains_key("amount") && fields.get("source") == Some(&"This".into()) {
                fields.remove("source");
            }
            let own = fields
                .get("when")
                .and_then(Value::as_object)
                .is_some_and(|when| {
                    (when.values()).any(|event| event.get("what") == Some(&vec!["This"].into()))
                });
            if own && let Some(effects) = fields.get_mut("effects") {
                replaced(effects, "Triggering", "This");
            }
            fields.values_mut().for_each(itself);
        }
        _ => {}
    }
}

/// Every `from` as `to`.
fn replaced(rules: &mut Value, from: &str, to: &str) {
    match rules {
        Value::String(text) if text == from => to.clone_into(text),
        Value::Array(all) => all.iter_mut().for_each(|one| replaced(one, from, to)),
        // "It" of a trigger inside another names what that one is about.
        Value::Object(fields) if from != "Triggering" || !fields.contains_key("when") => {
            fields.values_mut().for_each(|one| replaced(one, from, to));
        }
        _ => {}
    }
}

/// Whether the value under the key is a name one step gives and another reads.
fn is_name(key: &str) -> bool {
    key == "Bound" || key == "as" || key.ends_with("_as")
}

/// The names steps give what they find, in the order of the rules.
fn given(rules: &Value, names: &mut Vec<String>) {
    match rules {
        Value::Array(all) => all.iter().for_each(|one| given(one, names)),
        Value::Object(fields) => {
            for (key, value) in fields {
                match value {
                    Value::String(name) if is_name(key) => {
                        if !names.contains(name) {
                            names.push(name.clone());
                        }
                    }
                    _ => given(value, names),
                }
            }
        }
        _ => {}
    }
}

/// The names as their places in the list.
fn renamed(rules: &mut Value, names: &[String]) {
    match rules {
        Value::Array(all) => all.iter_mut().for_each(|one| renamed(one, names)),
        Value::Object(fields) => {
            for (key, value) in fields {
                match value {
                    Value::String(name) if is_name(key) => {
                        if let Some(at) = names.iter().position(|known| known == name) {
                            *name = format!("#{at}");
                        }
                    }
                    _ => renamed(value, names),
                }
            }
        }
        _ => {}
    }
}

/// Sorts every list whose order means nothing; the keys of an object are in order already.
fn sorted(rules: &mut Value, key: &str) {
    match rules {
        Value::Array(all) => {
            for one in all.iter_mut() {
                sorted(one, "");
            }
            if !ORDERED.contains(&key) {
                all.sort_by_cached_key(Value::to_string);
            }
        }
        Value::Object(fields) => {
            let old = std::mem::take(fields);
            let mut keyed: Vec<(String, Value)> = old.into_iter().collect();
            keyed.sort_by(|a, b| a.0.cmp(&b.0));
            for (key, value) in &mut keyed {
                sorted(value, key);
            }
            *fields = keyed.into_iter().collect::<Map<_, _>>();
        }
        _ => {}
    }
}

/// The clauses of many cards by their words: the rules that stand for them, each with the cards that have them.
#[derive(Debug, Clone, Default)]
pub struct SameWords {
    by: BTreeMap<String, BTreeMap<String, BTreeSet<String>>>,
}

impl SameWords {
    /// Adds the clauses of a card.
    pub fn add(&mut self, name: &str, clauses: Vec<(String, String)>) {
        for (words, rules) in clauses {
            let of = self.by.entry(words).or_default().entry(rules).or_default();
            of.insert(name.to_owned());
        }
    }

    /// The words that stand on cards with rules that differ: each form of the rules with its cards.
    pub fn split(&self) -> impl Iterator<Item = (&str, &BTreeMap<String, BTreeSet<String>>)> {
        (self.by.iter())
            .filter(|(_, rules)| rules.len() > 1)
            .map(|(words, rules)| (words.as_str(), rules))
    }

    /// The rules other cards have for the words, when none of them has these rules.
    pub fn others(&self, words: &str, rules: &str) -> Option<&BTreeMap<String, BTreeSet<String>>> {
        self.by
            .get(words)
            .filter(|known| !known.contains_key(rules))
    }
}

#[cfg(test)]
mod tests {
    //! Goal: rules that mean the same are equal in the normal form whatever order a list without one has, whatever names the steps use and whether a trigger on the card itself says "it" or the card; rules with other steps, orders of steps, filters or numbers stay apart.
    #![allow(clippy::unwrap_used)]

    use rstest::rstest;
    use serde_json::{Value, json};

    fn draw(what: &Value) -> Value {
        json!({"Triggered": {"when": {"ZoneChange": {"what": ["This"]}}, "effects": [{"PutCounters": {"on": what}}, {"Draw": {}}]}})
    }

    #[rstest]
    #[case::filter_order(json!({"Each": [{"Type": "Creature"}, "Other"]}), json!({"Each": ["Other", {"Type": "Creature"}]}), true)]
    #[case::names(json!([{"Choose": {"as": "a"}}, {"Move": {"what": {"Bound": "a"}}}]), json!([{"Choose": {"as": "b"}}, {"Move": {"what": {"Bound": "b"}}}]), true)]
    #[case::itself(draw(&json!("Triggering")), draw(&json!("This")), true)]
    #[case::other_filter(json!({"Each": [{"Type": "Creature"}]}), json!({"Each": [{"Type": "Creature"}, "Other"]}), false)]
    #[case::other_object(draw(&json!("Dealer")), draw(&json!("This")), false)]
    #[case::steps(json!({"effects": [{"Draw": {}}, {"Discard": {}}]}), json!({"effects": [{"Discard": {}}, {"Draw": {}}]}), false)]
    #[case::number(json!({"Draw": {"count": 2}}), json!({"Draw": {"count": 3}}), false)]
    fn the_normal_form_keeps_what_rules_mean(
        #[case] one: Value,
        #[case] other: Value,
        #[case] same: bool,
    ) {
        assert_eq!(
            super::normal(one, "Bear") == super::normal(other, "Bear"),
            same
        );
    }

    #[test]
    fn words_that_stand_for_two_rules_are_found() {
        let mut all = super::SameWords::default();
        for (name, words, rules) in [
            ("A", "draw", "1"),
            ("B", "draw", "2"),
            ("C", "fly", "3"),
            ("D", "fly", "3"),
        ] {
            all.add(name, vec![(words.to_owned(), rules.to_owned())]);
        }
        assert_eq!(
            all.split().map(|(words, _)| words).collect::<Vec<_>>(),
            ["draw"]
        );
        assert!(all.others("fly", "3").is_none() && all.others("swim", "3").is_none());
        assert_eq!(all.others("fly", "4").unwrap().len(), 1);
    }
}
