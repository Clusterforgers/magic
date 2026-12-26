//! clx: the printed clause as words, and what it has said so far. The writer that follows a clause (`clx_toward`) keeps
//! the objects and players named up to each place, so "it", "that creature" and "that player" are written only for the
//! one the words can mean: the last of its kind named.

use serde_json::Value;

/// The name of those taken together that moved as they were taken.
pub(super) const MOVED: &str = "~moved";

/// What stands for some being taken from several, among their nouns.
pub(super) const LEFT: &str = "left";

/// The kinds a card calls itself by after "this".
const SELF: [&str; 22] = [
    "creature",
    "artifact",
    "enchantment",
    "land",
    "aura",
    "equipment",
    "vehicle",
    "permanent",
    "card",
    "spell",
    "token",
    "saga",
    "planeswalker",
    "class",
    "case",
    "room",
    "siege",
    "battle",
    "spacecraft",
    "fortification",
    "role",
    "background",
];

/// The words an apostrophe and "s" shorten "is" or "has" after; after any other they make the possessive.
const SHORT: [&str; 7] = ["it", "that", "he", "she", "there", "what", "who"];

/// The words and marks of a text in lower case: "this creature" is "~", the card's own name inside a quoted ability is
/// "~~" (another object than the one that has the ability), and "creature's" is two words.
pub(super) fn words_of(text: &str) -> Vec<String> {
    let mut raw: Vec<String> = Vec::new();
    let mut word = String::new();
    let mut quoted = false;
    let mut in_symbol = false;
    let text = text
        .replace(['\u{2212}', '\u{2013}'], "-")
        .replace('\u{2019}', "'");
    let flush = |word: &mut String, raw: &mut Vec<String>| {
        if word.is_empty() {
            return;
        }
        let whole = std::mem::take(word);
        if let Some(owner) = whole.strip_suffix("'s")
            && !SHORT.contains(&owner)
        {
            raw.push(owner.to_owned());
            raw.push("'s".to_owned());
        } else if let Some(owners) = whole.strip_suffix('\'')
            && !owners.is_empty()
        {
            raw.push(owners.to_owned());
            raw.push("'".to_owned());
        } else {
            raw.push(whole);
        }
    };
    for c in text.chars() {
        if in_symbol {
            word.extend(c.to_lowercase());
            if c == '}' {
                in_symbol = false;
                flush(&mut word, &mut raw);
            }
            continue;
        }
        match c {
            '{' => {
                flush(&mut word, &mut raw);
                word.push('{');
                in_symbol = true;
            }
            '~' => {
                flush(&mut word, &mut raw);
                word.push_str(if quoted { "~~" } else { "~" });
            }
            c if c.is_alphanumeric() || matches!(c, '+' | '-' | '/' | '\'') => {
                word.extend(c.to_lowercase());
            }
            c if c.is_whitespace() => flush(&mut word, &mut raw),
            c => {
                flush(&mut word, &mut raw);
                if c == '"' {
                    quoted = !quoted;
                }
                raw.push(c.to_string());
            }
        }
    }
    flush(&mut word, &mut raw);
    // The symbols of one mana cost in one order.
    for run in raw.chunk_by_mut(|a, b| a.starts_with('{') && b.starts_with('{')) {
        run.sort();
    }
    let mut out: Vec<String> = Vec::with_capacity(raw.len());
    let mut open = false;
    for word in raw {
        if word == "\"" {
            // The period of a quoted ability's last sentence says nothing.
            if open && out.last().is_some_and(|last| last == ".") {
                out.pop();
            }
            open = !open;
        }
        if out.last().is_some_and(|last| last == "this") && SELF.contains(&word.as_str()) {
            out.pop();
            out.push("~".to_owned());
        } else {
            out.push(word);
        }
    }
    out
}

/// An object or a player the clause has named.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Said {
    /// The names the data has for it now.
    pub(super) now: Vec<Value>,
    /// The names of what it was before it moved: its owner and its qualities are still asked by them.
    pub(super) was: Vec<Value>,
    /// The words that may follow "that" or "those" for it.
    pub(super) nouns: Vec<String>,
    /// Whether it is several.
    pub(super) many: bool,
    /// Whether it is a player.
    pub(super) player: bool,
}

impl Said {
    /// Whether the data's name is one of its names, those from before a move included when `was` is asked.
    pub(super) fn is(&self, name: &Value, was: bool) -> bool {
        self.now.contains(name) || (was && self.was.contains(name))
    }
}

/// Who does the steps of the sentence under way.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Doer {
    /// The player.
    pub(super) who: Value,
    /// Whether the verbs after it have no "s": it is "they", several players, or "may" came before.
    pub(super) bare: bool,
}

/// A choice made for a later step: it is said where the step names it.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Owed {
    /// The name the choice binds.
    pub(super) name: String,
    /// What is chosen from.
    pub(super) from: Value,
    /// How many.
    pub(super) count: Value,
    /// Who chooses.
    pub(super) who: Value,
    /// Whether a "may" was said for a choice that may take none.
    pub(super) may: bool,
    /// Whether the game chooses: "a card at random".
    pub(super) random: bool,
    /// The name of what is not chosen.
    pub(super) rest: Option<String>,
    /// Whether it is no choice but each of the group in turn.
    pub(super) every: bool,
}

/// How far a clause is written, with what it has said.
#[derive(Debug, Clone, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a fact of its own about the words before"
)]
pub(super) struct Place {
    /// The next word.
    pub(super) at: usize,
    /// What was named, the last one last.
    pub(super) said: Vec<Said>,
    /// Who does the steps of this sentence.
    pub(super) doer: Option<Doer>,
    /// The value "X" stands for until "where X is" says it.
    pub(super) x: Option<Value>,
    /// The amount "equal to" says at the end of the step under way.
    pub(super) due: Option<Value>,
    /// The choices not said yet.
    pub(super) owed: Vec<Owed>,
    /// The amounts bound to a name.
    pub(super) lets: Vec<(String, Value)>,
    /// Whether "you may have" came before: the verb after a name has no "s".
    pub(super) have: bool,
    /// The players who own the cards named.
    pub(super) owners: Vec<(Value, Value)>,
    /// The zone each card named lies in, where a choice said it.
    pub(super) zones: Vec<(Value, String)>,
    /// What was named before the last condition or choice, for "otherwise".
    pub(super) before: Vec<Said>,
    /// Whether the step under way named the card itself by its name: "it" is another then.
    pub(super) by_name: bool,
    /// Whether nothing of the run of steps under way was said.
    pub(super) fresh: bool,
    /// Whether only a new sentence may follow: a joint would leave open what the "if" or "may" before it covers.
    pub(super) closed: bool,
    /// The names known where the condition or the choice around the steps began; none outside of one.
    pub(super) inner: Option<Vec<Value>>,
    /// The names the last step bound, for "if you do".
    pub(super) did: Vec<String>,
    /// The targets said in a case another case no longer knows: each is chosen before any case is.
    pub(super) aimed: Vec<Value>,
}

impl Place {
    /// The start of a clause.
    pub(super) fn start(at: usize) -> Place {
        Place {
            at,
            said: Vec::new(),
            doer: None,
            x: None,
            due: None,
            owed: Vec::new(),
            lets: Vec::new(),
            have: false,
            owners: Vec::new(),
            zones: Vec::new(),
            before: Vec::new(),
            by_name: false,
            fresh: true,
            closed: false,
            inner: None,
            did: Vec::new(),
            aimed: Vec::new(),
        }
    }

    /// The targets said so far, those only an earlier case named included.
    pub(super) fn aims(&self) -> Vec<Value> {
        let names = self
            .said
            .iter()
            .flat_map(|said| said.now.iter().chain(&said.was));
        let mut aims = self.aimed.clone();
        aims.extend(names.filter(|name| name.get("Target").is_some()).cloned());
        aims
    }

    /// The place with only what was known before the case that ended here: its targets stay said.
    pub(super) fn other_case(mut self, known: &[Said]) -> Place {
        self.aimed = self.aims();
        self.said = known.to_vec();
        self
    }

    /// The same place `more` words on.
    pub(super) fn on(&self, more: usize) -> Place {
        Place {
            at: self.at + more,
            ..self.clone()
        }
    }

    /// The place with the object or player named, the last one now.
    pub(super) fn saying(mut self, said: Said) -> Place {
        self.said
            .retain(|old| !old.now.iter().any(|name| said.now.contains(name)));
        self.said.push(said);
        self
    }

    /// The place with the entry at `index` named again.
    pub(super) fn again(mut self, index: usize) -> Place {
        let said = self.said.remove(index);
        self.said.push(said);
        self
    }

    /// The place with an owner known for the name.
    pub(super) fn owned(mut self, name: &Value, owner: Option<&Value>) -> Place {
        if let Some(owner) = owner {
            self.owners.retain(|(known, _)| known != name);
            self.owners.push((name.clone(), owner.clone()));
        }
        self
    }

    /// Notes that one of the cards under this name was taken: "the rest" are those left.
    pub(super) fn leave(&mut self, name: &Value, taken: &str) {
        if let Some(index) = self.find(name, false)
            && self.said[index].many
        {
            self.said[index].nouns.push(LEFT.to_owned());
            self.said[index].nouns.push(format!("{LEFT} {taken}"));
        }
    }

    /// Whether some of the cards under this name were taken, and each of those moved: the name alone means the others.
    pub(super) fn others(&self, name: &Value) -> bool {
        let Some(index) = self.find(name, false) else {
            return false;
        };
        let mut taken = self.said[index]
            .nouns
            .iter()
            .filter_map(|noun| noun.strip_prefix(LEFT)?.strip_prefix(' '))
            .peekable();
        taken.peek().is_some()
            && taken.all(|taken| {
                let name = serde_json::json!({ "Bound": taken });
                taken == MOVED
                    || self.find(&name, false).is_none() && self.find(&name, true).is_some()
            })
    }

    /// The cards a selector takes the ones chosen from out of: "the rest" after a choice that has not moved, or has.
    pub(super) fn all_but<'v>(&self, name: &'v Value) -> Option<&'v Value> {
        let sel = name.get("Each")?.as_array()?;
        let is = sel.iter().find_map(|item| item.get("Is"))?;
        let zone = sel.iter().find_map(|item| item.get("In"))?.as_str()?;
        let not: Vec<&str> = sel
            .iter()
            .filter_map(|item| item.get("Not")?.get("Is")?.get("Bound")?.as_str())
            .collect();
        let taken: Vec<&str> = self.said[self.find(is, false)?]
            .nouns
            .iter()
            .filter_map(|noun| noun.strip_prefix(LEFT)?.strip_prefix(' '))
            .collect();
        let same = !not.is_empty()
            && not.iter().all(|one| taken.contains(one))
            && taken.iter().all(|one| not.contains(one));
        (same && sel.len() == 2 + not.len() && self.lies(sel, zone)).then_some(is)
    }

    /// The object a selector names when it only asks further that it still lies where it was.
    pub(super) fn still<'v>(&self, name: &'v Value) -> Option<&'v Value> {
        let sel = name.get("Each")?.as_array()?;
        let is = sel.iter().find_map(|item| item.get("Is"))?;
        let zone = sel.iter().find_map(|item| item.get("In"))?.as_str()?;
        (sel.len() == 2 && self.lies(sel, zone)).then_some(is)
    }

    /// Whether "exiled this way" and the like can only mean the entry: no other thing was.
    pub(super) fn alone(&self, index: usize, done: &str) -> bool {
        let is = |said: &Said| {
            said.nouns.iter().any(|noun| {
                noun.strip_prefix(done)
                    .is_some_and(|rest| rest.starts_with(' '))
            })
        };
        is(&self.said[index])
            && self
                .said
                .iter()
                .enumerate()
                .all(|(at, said)| at == index || !is(said))
    }

    /// Whether the cards the selector names by "is" lie in this zone after the step that named them.
    pub(super) fn lies(&self, sel: &[Value], zone: &str) -> bool {
        sel.iter().filter_map(|item| item.get("Is")).any(|name| {
            if let Some((_, known)) = self.zones.iter().rev().find(|(known, _)| known == name) {
                return known == zone;
            }
            self.find(name, false).is_some_and(|index| {
                let nouns = &self.said[index].nouns;
                let has = |word: &str| nouns.iter().any(|noun| noun.starts_with(word));
                let lies = if has("milled ") || has("discarded ") || has("sacrificed ") {
                    "Graveyard"
                } else if has("exiled ") {
                    "Exile"
                } else {
                    "Library"
                };
                lies == zone
            })
        })
    }

    /// The entry with this name.
    pub(super) fn find(&self, name: &Value, was: bool) -> Option<usize> {
        self.said.iter().rposition(|said| said.is(name, was))
    }
}
