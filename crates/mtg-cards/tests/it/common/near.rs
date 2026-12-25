//! Near misses made from a clause and its rules: the clause with one word of another meaning, or one word less, and the
//! rules with one number, player, zone, object or time changed, or one quality, step or rider left out. A writer that says
//! the clause for the rules must refuse every one of them.

use serde_json::Value;

/// Words of a clause and what another meaning says in their place; nothing for a word left out.
const WORDS: &[(&str, &str)] = &[
    ("your", "their"),
    ("their", "your"),
    ("you", "they"),
    ("an opponent", "a player"),
    ("opponent", "player"),
    ("opponents", "players"),
    ("target player", "target opponent"),
    ("each player", "each opponent"),
    ("that player", "an opponent"),
    ("controller", "owner"),
    ("owner", "controller"),
    ("hand", "graveyard"),
    ("graveyard", "hand"),
    ("graveyard", "exile"),
    ("library", "graveyard"),
    ("top", "bottom"),
    ("bottom", "top"),
    ("until end of turn", ""),
    ("until end of turn", "until your next turn"),
    ("until your next turn", "until end of turn"),
    ("this turn", "this combat"),
    ("this turn", "this game"),
    ("this turn", ""),
    ("the next end step", "your next end step"),
    ("your next", "the next"),
    ("upkeep", "end step"),
    ("end step", "upkeep"),
    ("first", "second"),
    ("one", "two"),
    ("two", "three"),
    ("three", "four"),
    ("four", "five"),
    ("five", "six"),
    ("seven", "eight"),
    ("half", "twice"),
    ("twice", "three times"),
    ("greater", "less"),
    ("less", "greater"),
    ("more", "fewer"),
    ("fewer", "more"),
    ("greatest", "least"),
    ("least", "greatest"),
    ("up", "down"),
    ("down", "up"),
    ("power", "toughness"),
    ("toughness", "power"),
    ("creature", "artifact"),
    ("creatures", "artifacts"),
    ("artifact", "enchantment"),
    ("land", "creature"),
    ("lands", "creatures"),
    ("permanent", "creature"),
    ("instant", "artifact"),
    ("sorcery", "artifact"),
    ("nonland", ""),
    ("noncreature", ""),
    ("nontoken", ""),
    ("basic", ""),
    ("legendary", ""),
    ("tapped", "untapped"),
    ("untapped", "tapped"),
    ("tapped", ""),
    ("attacking", "blocking"),
    ("blocking", "attacking"),
    ("attacks", "blocks"),
    ("combat damage", "damage"),
    ("dies", "enters"),
    ("enters", "dies"),
    ("another", "a"),
    ("other", ""),
    ("each", "target"),
    ("all", "target"),
    ("target", ""),
    ("may", ""),
    ("up to", ""),
    ("any number of", "two"),
    ("only", ""),
    ("instead", ""),
    ("if", "while"),
    ("if", "unless"),
    ("unless", "if"),
    ("as long as", "if"),
    ("for as long as", "until"),
    ("can't", "can"),
    ("doesn't", "does"),
    ("don't", "do"),
    ("isn't", "is"),
    ("and", "or"),
    ("or", "and"),
    ("no", "a"),
    ("rounded up", "rounded down"),
    ("rounded down", "rounded up"),
    ("at random", ""),
    ("face down", ""),
    ("simultaneously", ""),
];

/// Whether the text between two bytes stands as words of its own.
fn stands(text: &str, from: usize, to: usize) -> bool {
    let letter = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '\'' || c == '-');
    !letter(text[..from].chars().next_back()) && !letter(text[to..].chars().next())
}

/// The clauses one word away.
pub fn clauses(clause: &str) -> Vec<String> {
    let lower = clause.to_lowercase();
    let mut near = Vec::new();
    if lower.len() != clause.len() {
        return near;
    }
    for (from, to) in WORDS {
        for (at, _) in lower.match_indices(from) {
            if stands(&lower, at, at + from.len()) {
                near.push(format!(
                    "{}{to}{}",
                    &clause[..at],
                    &clause[at + from.len()..]
                ));
            }
        }
    }
    // One more of every number printed as a digit.
    for (at, c) in clause.char_indices() {
        if let Some(digit) = c.to_digit(10) {
            near.push(format!(
                "{}{}{}",
                &clause[..at],
                (digit + 1) % 10,
                &clause[at + 1..]
            ));
        }
    }
    near.sort();
    near.dedup();
    near.retain(|other| other != clause);
    near
}

/// Names of the rules and what stands in their place in rules of another meaning.
const NAMES: &[(&str, &str)] = &[
    ("You", "Opponents"),
    ("Opponents", "You"),
    ("Opponents", "EachPlayer"),
    ("EachPlayer", "Opponents"),
    ("Player", "Opponent"),
    ("Opponent", "Player"),
    ("TriggeringPlayer", "You"),
    ("ActivePlayer", "You"),
    ("Triggering", "This"),
    ("This", "Triggering"),
    ("Attached", "This"),
    ("Hand", "Graveyard"),
    ("Graveyard", "Exile"),
    ("Exile", "Graveyard"),
    ("Library", "Graveyard"),
    ("Top", "Bottom"),
    ("Bottom", "Top"),
    ("Power", "Toughness"),
    ("Toughness", "Power"),
    ("ManaValue", "Power"),
    ("Ge", "Gt"),
    ("Ge", "Le"),
    ("Le", "Ge"),
    ("Gt", "Lt"),
    ("Lt", "Gt"),
    ("Eq", "Ge"),
    ("UntilEndOfTurn", "Forever"),
    ("UntilEndOfTurn", "UntilYourNextTurn"),
    ("Forever", "UntilEndOfTurn"),
    ("UntilYourNextTurn", "UntilEndOfTurn"),
    ("Upkeep", "End"),
    ("End", "Upkeep"),
    ("Creature", "Artifact"),
    ("Artifact", "Enchantment"),
    ("Land", "Creature"),
    ("Instant", "Artifact"),
    ("Tapped", "Untapped"),
    ("Untapped", "Tapped"),
    ("Random", "Chosen"),
    ("Chosen", "Random"),
];

/// Lists whose members each narrow or add something: one less is another rule.
const LISTS: &[&str] = &[
    "Each",
    "Object",
    "filter",
    "what",
    "selector",
    "Count",
    "effects",
    "then",
    "otherwise",
    "paid",
    "unpaid",
    "mods",
    "cost",
    "All",
    "AnyOf",
    "targets",
    "abilities",
    "spell",
    "source",
    "sources",
    "counters",
    "except",
    "keywords",
];

/// Fields that are names only: a change there is no other rule.
const PLAIN: &[&str] = &["as", "span", "label", "name", "rest_as", "revealed_as"];

/// Changes one thing of the value in every way there is and gives each whole to `out`.
fn vary(value: &Value, key: &str, out: &mut dyn FnMut(Value)) {
    match value {
        Value::Number(number) => {
            if let Some(number) = number.as_i64() {
                out(Value::from(number + 1));
            }
        }
        Value::String(name) => {
            for (from, to) in NAMES {
                if name == from {
                    out(Value::from(*to));
                }
            }
        }
        Value::Bool(yes) => out(Value::from(!yes)),
        Value::Array(items) => {
            for (at, item) in items.iter().enumerate() {
                if LISTS.contains(&key) {
                    let mut less = items.clone();
                    less.remove(at);
                    out(Value::Array(less));
                }
                vary(item, "", &mut |item| {
                    let mut other = items.clone();
                    other[at] = item;
                    out(Value::Array(other));
                });
            }
        }
        Value::Object(map) => {
            for (name, child) in map {
                if PLAIN.contains(&name.as_str()) {
                    continue;
                }
                if map.len() > 1 {
                    let mut less = map.clone();
                    less.remove(name);
                    out(Value::Object(less));
                }
                if name == "Not" && map.len() == 1 {
                    out(child.clone());
                }
                vary(child, name, &mut |child| {
                    let mut other = map.clone();
                    other.insert(name.clone(), child);
                    out(Value::Object(other));
                });
            }
        }
        Value::Null => {}
    }
}

/// The rules one change away.
pub fn rules(ability: &Value) -> Vec<Value> {
    let mut near = Vec::new();
    vary(ability, "", &mut |other| near.push(other));
    near
}
