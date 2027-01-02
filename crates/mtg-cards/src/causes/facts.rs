//! What the rules of a face say, as names to look up: every key, every word and every pair of them.

use std::collections::HashMap;

use serde_json::Value;

/// The names the rules of a face use, with how often each is used.
#[derive(Debug, Default)]
pub(super) struct Facts<'a> {
    /// The keys, and the values that are words.
    names: HashMap<&'a str, usize>,
    /// A key with the word right below it, or with a key right below it.
    pairs: Vec<(&'a str, &'a str)>,
    /// A key with the number right below it.
    pub(super) numbers: Vec<(&'a str, i64)>,
    /// A key with the truth value right below it.
    flags: Vec<(&'a str, bool)>,
    /// The colors a "hexproof from [color]" of the rules names.
    pub(super) colors_warded: Vec<&'a str>,
}

/// Whether a key only names something for a later step, or says where the text has it.
fn is_label(key: &str) -> bool {
    matches!(key, "as" | "span" | "Bound" | "slot" | "name")
        || key.ends_with("_as") && key != "spend_as"
}

impl<'a> Facts<'a> {
    /// The facts of rules written as JSON.
    pub(super) fn of(rules: &'a Value) -> Self {
        let mut facts = Facts {
            names: HashMap::with_capacity(64),
            ..Facts::default()
        };
        facts.read(rules, "");
        facts
    }

    fn read(&mut self, value: &'a Value, parent: &'a str) {
        match value {
            Value::Object(fields) => {
                for (key, inner) in fields {
                    if is_label(key) {
                        continue;
                    }
                    *self.names.entry(key).or_default() += 1;
                    self.pairs.push((parent, key));
                    if let ("HexproofFrom", "Color", Value::String(color)) =
                        (parent, key.as_str(), inner)
                    {
                        self.colors_warded.push(color);
                    }
                    self.read(inner, key);
                }
            }
            Value::Array(items) => {
                for item in items {
                    self.read(item, parent);
                }
            }
            Value::String(word) => {
                *self.names.entry(word).or_default() += 1;
                self.pairs.push((parent, word));
            }
            Value::Number(number) => {
                if let Some(number) = number.as_i64() {
                    self.numbers.push((parent, number));
                }
            }
            Value::Bool(flag) => self.flags.push((parent, *flag)),
            Value::Null => {}
        }
    }

    /// How often a key or a word is used.
    pub(super) fn count(&self, name: &str) -> usize {
        self.names.get(name).copied().unwrap_or(0)
    }

    /// Whether a key or a word is used.
    pub(super) fn has(&self, name: &str) -> bool {
        self.count(name) > 0
    }

    /// How often `key` has `below` right below it, a word or a key.
    pub(super) fn below(&self, key: &str, below: &str) -> usize {
        self.pairs
            .iter()
            .filter(|(parent, name)| *parent == key && *name == below)
            .count()
    }

    /// How often `key` is given as `value`: a word, a number or a truth value.
    pub(super) fn valued(&self, key: &str, value: &str) -> usize {
        if let Ok(number) = value.parse::<i64>() {
            return self
                .numbers
                .iter()
                .filter(|(parent, n)| *parent == key && *n == number)
                .count();
        }
        if let Ok(flag) = value.parse::<bool>() {
            return self.flags.iter().filter(|f| **f == (key, flag)).count();
        }
        self.below(key, value)
    }

    /// The words right below one of `keys`.
    pub(super) fn words_below(&self, keys: &[&str]) -> impl Iterator<Item = &'a str> {
        self.pairs
            .iter()
            .filter(move |(parent, _)| keys.contains(parent))
            .map(|(_, word)| *word)
    }

    /// Whether some word is there `number` times or more: "add six {R}", "flip three coins".
    pub(super) fn repeats(&self, number: i64) -> bool {
        usize::try_from(number).is_ok_and(|number| {
            [
                "White",
                "Blue",
                "Black",
                "Red",
                "Green",
                "Colorless",
                "FlipCoin",
                "Combat",
                "PayLifeForOneSymbol",
            ]
            .iter()
            .any(|name| {
                self.count(name)
                    >= number.min(if *name == "PayLifeForOneSymbol" {
                        1
                    } else {
                        number
                    })
            })
        })
    }

    /// Whether any name has `part` in it.
    pub(super) fn any_name(&self, holds: impl Fn(&str) -> bool) -> bool {
        self.names.keys().any(|name| holds(name))
    }
}
