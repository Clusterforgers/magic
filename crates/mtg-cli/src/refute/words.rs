//! The word model: which nodes of a card's rules the phrases of its Oracle text ask for, counted over proven cards. A
//! draft is doubtful when it holds a node none of its phrases explains, or lacks one a phrase nearly always brings.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde_json::Value;

/// The rules fields that carry no meaning.
const UNREAD: [&str; 9] = [
    "oracle_id",
    "name",
    "impl_status",
    "oracle_fingerprint",
    "as",
    "rest_as",
    "span",
    "reason",
    "label",
];
/// A phrase is learnt from at least this many cards and from fewer than `COMMON`.
const RARE: u32 = 5;
/// A phrase on this many cards says nothing.
const COMMON: u32 = 4000;
/// A node is learnt from at least this many cards.
const NODE_CARDS: u32 = 10;
/// A phrase asks for a node it was seen beside at least this often.
const PAIRED: u32 = 4;

/// The nodes of a rules tree: names, fields, values under their parents and numbers, with a second and a third mark for
/// one that occurs so often.
pub fn nodes(rules: &Value) -> BTreeSet<String> {
    let mut counts = BTreeMap::new();
    count(rules, "root", "root", &mut counts);
    let mut out = BTreeSet::new();
    for (node, times) in counts {
        if times > 1 {
            out.insert(format!("{node}#2"));
        }
        if times > 2 {
            out.insert(format!("{node}#3"));
        }
        out.insert(node);
    }
    out
}

fn count(value: &Value, above: &str, key: &str, counts: &mut BTreeMap<String, u32>) {
    let mut add = |node: String| *counts.entry(node).or_default() += 1;
    let word = match value {
        Value::Null | Value::Bool(false) => return,
        Value::Array(list) => {
            for item in list {
                count(item, above, key, counts);
            }
            return;
        }
        Value::Object(map) => {
            for (name, inner) in map {
                if UNREAD.contains(&name.as_str()) {
                    continue;
                }
                let empty = matches!(inner, Value::Null | Value::Bool(false))
                    || inner.as_array().is_some_and(Vec::is_empty);
                if !empty {
                    *counts.entry(format!("{key}.{name}")).or_default() += 1;
                }
                count(inner, key, name, counts);
            }
            return;
        }
        Value::String(word) => word.clone(),
        other => other.to_string(),
    };
    add(format!("{key}={word}"));
    add(format!("{above}.{key}={word}"));
    if value.is_number() {
        add(format!("#{word}"));
    }
}

/// The phrases of an Oracle text: one to three words in a row on a line, reminder text left out and the card's name as
/// `~`, with a second mark for one that occurs twice.
pub fn phrases(text: &str, name: &str) -> BTreeSet<String> {
    let text = without_reminders(&text.replace(name, "~").to_lowercase());
    let mut out = BTreeSet::new();
    for line in text.lines() {
        let mut words = vec!["^".to_owned()];
        words.extend(split(line));
        for start in 0..words.len() {
            for end in start + 1..=(start + 3).min(words.len()) {
                let phrase = words[start..end].join(" ");
                if out.contains(&phrase) {
                    out.insert(format!("{phrase}#2"));
                } else {
                    out.insert(phrase);
                }
            }
        }
    }
    out
}

/// The text without what stands in parentheses.
fn without_reminders(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('(') {
        out.push_str(&rest[..open]);
        let Some(close) = rest[open..].find(')') else {
            rest = &rest[open..];
            break;
        };
        rest = &rest[open + close + 1..];
    }
    out.push_str(rest);
    out
}

/// The words, numbers, symbols (`{T}`), signed numbers and stops of a line.
fn split(line: &str) -> Vec<String> {
    let chars: Vec<char> = line.chars().collect();
    let mut out = Vec::new();
    let mut at = 0;
    while at < chars.len() {
        let run = |from: usize, holds: fn(char) -> bool| {
            chars[from..].iter().take_while(|c| holds(**c)).count()
        };
        let letters = run(at, |c| c.is_ascii_lowercase() || matches!(c, '~' | '\''));
        let digits = run(at, |c| c.is_ascii_digit());
        let length = if letters > 0 {
            letters
        } else if digits > 0 {
            digits
        } else {
            match chars[at] {
                '{' => chars[at..]
                    .iter()
                    .position(|c| *c == '}')
                    .map_or(0, |end| end + 1),
                '+' | '-' => match run(at + 1, |c| c.is_ascii_digit() || c == 'x') {
                    0 => 0,
                    signed => signed + 1,
                },
                '—' | '.' | ',' | ':' | '•' => 1,
                _ => 0,
            }
        };
        if length > 0 {
            out.push(chars[at..at + length].iter().collect());
        }
        at += length.max(1);
    }
    out
}

/// The strongest doubt of each kind about one card: how surprising it is, and why.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Doubt {
    /// The node of the rules no phrase explains.
    pub unexplained: (f64, String),
    /// The node a phrase asks for that the rules lack.
    pub missing: (f64, String),
}

/// How often phrases and nodes occur, and occur together, on the cards learnt.
#[derive(Debug, Default)]
pub struct Words {
    cards: u32,
    phrases: HashMap<String, usize>,
    phrase_cards: Vec<u32>,
    nodes: HashMap<String, usize>,
    node_names: Vec<String>,
    node_cards: Vec<u32>,
    together: Vec<HashMap<usize, u32>>,
}

/// How many cards each item is on.
fn tally<'a>(sets: impl Iterator<Item = &'a BTreeSet<String>>) -> HashMap<&'a str, u32> {
    let mut out = HashMap::new();
    for item in sets.flatten() {
        *out.entry(item.as_str()).or_insert(0) += 1;
    }
    out
}

impl Words {
    /// Learns from proven cards, each as its phrases and nodes.
    pub fn learn(cards: &[(BTreeSet<String>, BTreeSet<String>)]) -> Self {
        let phrase_cards = tally(cards.iter().map(|(phrases, _)| phrases));
        let node_cards = tally(cards.iter().map(|(_, nodes)| nodes));
        let mut model = Self {
            cards: u32::try_from(cards.len()).unwrap_or(u32::MAX),
            ..Self::default()
        };
        for (phrases, nodes) in cards {
            let nodes: Vec<usize> = nodes
                .iter()
                .filter(|node| node_cards[node.as_str()] >= NODE_CARDS)
                .map(|node| model.node(node))
                .collect();
            for phrase in phrases {
                if !(RARE..COMMON).contains(&phrase_cards[phrase.as_str()]) {
                    continue;
                }
                let next = model.phrases.len();
                let phrase = *model.phrases.entry(phrase.clone()).or_insert(next);
                if phrase == next {
                    model.phrase_cards.push(0);
                    model.together.push(HashMap::new());
                }
                model.phrase_cards[phrase] += 1;
                for node in &nodes {
                    *model.together[phrase].entry(*node).or_default() += 1;
                }
            }
        }
        model
    }

    /// The number of a node, counted once more.
    fn node(&mut self, name: &str) -> usize {
        let next = self.nodes.len();
        let node = *self.nodes.entry(name.to_owned()).or_insert(next);
        if node == next {
            self.node_names.push(name.to_owned());
            self.node_cards.push(0);
        }
        self.node_cards[node] += 1;
        node
    }

    /// The strongest doubts about a card with these phrases and nodes.
    pub fn doubt(&self, phrases: &BTreeSet<String>, nodes: &BTreeSet<String>) -> Doubt {
        let phrases: Vec<(&String, usize)> = phrases
            .iter()
            .filter_map(|phrase| Some((phrase, *self.phrases.get(phrase)?)))
            .collect();
        let held: BTreeSet<usize> = nodes
            .iter()
            .filter_map(|node| self.nodes.get(node).copied())
            .collect();
        let mut doubt = Doubt::default();
        for node in &held {
            let base = f64::from(self.node_cards[*node]) / f64::from(self.cards.max(1));
            let explained = phrases
                .iter()
                .filter_map(|(_, phrase)| {
                    let both = self.together[*phrase].get(node)?;
                    Some(f64::from(*both) / f64::from(self.phrase_cards[*phrase] + 2))
                })
                .fold(base, f64::max);
            let surprise = -(explained + 1e-3).ln();
            if surprise > doubt.unexplained.0 {
                doubt.unexplained = (surprise, self.node_names[*node].clone());
            }
        }
        for (words, phrase) in &phrases {
            let seen = f64::from(self.phrase_cards[*phrase]) + 1.5;
            for (node, both) in &self.together[*phrase] {
                if *both < PAIRED || held.contains(node) {
                    continue;
                }
                let surprise = -(1.0 - f64::from(*both) / seen).ln();
                let why = || format!("\"{words}\" asks for {}", self.node_names[*node]);
                let ahead = surprise > doubt.missing.0
                    || (surprise >= doubt.missing.0 && why() < doubt.missing.1);
                if ahead {
                    doubt.missing = (surprise, why());
                }
            }
        }
        doubt
    }
}
