//! czc: small wordings as rows of a table (`czc_words.txt`): a part of the rules with holes, and the words that say it with
//! the same holes. What fills a hole is said by the walk (`clx_toward`) as anywhere else, so a row holds a wording and
//! never a card. A part of the data the row does not name refuses it.

use crate::seek::Seek as _;
use std::collections::HashMap;
use std::sync::OnceLock;

use serde_json::{Value, json};

use super::clx_groups::counter;
use super::clx_steps::entry;
use super::clx_text::{Owed, Place, Said};
use super::clx_toward::Script;

/// The rows.
const TABLE: &str = include_str!("czc_words.txt");

/// A word of a row or a hole in it.
#[derive(Debug, Clone, PartialEq)]
enum Token {
    /// Words said as they are.
    Words(String),
    /// What the rules have there, and how it is said.
    Hole(String, Vec<String>),
    /// A hole that is part of a word ("non-<c kind>", "<t kind>cycling"): what stands before and after it there.
    Part(String, (String, Vec<String>), String),
}

/// A part of the rules and the ways to say it.
#[derive(Debug, Clone)]
struct Row {
    /// What the part is: a step, a condition, an amount.
    kind: String,
    /// The part, with holes.
    data: Value,
    /// Its wordings.
    ways: Vec<Vec<Token>>,
    /// The nouns "that" may take for what is named, and whether it is several.
    nouns: Option<(Vec<String>, bool)>,
    /// The holes that are targets the words choose, each with what may be chosen for it.
    targets: Vec<(String, Value)>,
    /// The holes that are targets chosen before, each with what it was chosen from ("?t {spec}").
    before: Vec<(String, Value)>,
    /// What "it" is in the steps of an ability, or after a condition ("@it [names]").
    it: Vec<Value>,
}

/// The rows by what they are and the name their part opens with.
#[derive(Debug, Default)]
struct Table {
    rows: HashMap<(String, String), Vec<Row>>,
}

/// The fields whose list is of qualities, which have no order.
const QUALITIES: [&str; 9] = [
    "Each", "Object", "filter", "what", "selector", "Count", "AnyOf", "of", "group",
];

/// What stands in the holes.
type Holes = Vec<(String, Value)>;

/// The table in use.
static IN_USE: OnceLock<Table> = OnceLock::new();

/// Takes these rows in place of the built-in ones, before the first clause is read: a wording is tried without a build.
pub fn czc_try_words(text: &str) -> Result<(), String> {
    let table = parse(text)?;
    IN_USE
        .set(table)
        .map_err(|_| "the words are in use already".to_owned())
}

/// The rows in use; none when the built-in ones do not read, which a test rules out.
fn table() -> &'static Table {
    IN_USE.get_or_init(|| parse(TABLE).unwrap_or_default())
}

/// The name a part opens with.
fn opens(value: &Value) -> String {
    match value {
        Value::Array(items) => items.first().map_or_else(String::new, opens),
        Value::String(name) if !name.starts_with('$') => name.clone(),
        _ => entry(value).map_or_else(String::new, |(name, _)| name.to_owned()),
    }
}

/// Whether the part has a hole that is never said.
fn has_any(data: &Value) -> bool {
    match data {
        Value::String(name) => name.trim_end_matches("..") == "$_",
        Value::Array(items) => items.iter().any(has_any),
        Value::Object(map) => map.values().any(has_any),
        _ => false,
    }
}

/// Reads the table: a line of a kind and its data, the lines after it indented, one for each wording.
fn parse(text: &str) -> Result<Table, String> {
    let mut rows: Vec<Row> = Vec::new();
    for (at, line) in text.lines().enumerate() {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with(' ') {
            let row = rows
                .last_mut()
                .ok_or_else(|| format!("line {}: words of nothing", at + 1))?;
            if let Some(nouns) = line.trim().strip_prefix("= ") {
                let (nouns, many) = nouns
                    .strip_suffix(" many")
                    .map_or((nouns, false), |nouns| (nouns, true));
                let nouns = nouns.split(", ").map(str::to_owned).collect();
                row.nouns = Some((nouns, many));
                continue;
            }
            if let Some(names) = line.trim().strip_prefix("@it ") {
                row.it =
                    serde_json::from_str(names).map_err(|err| format!("line {}: {err}", at + 1))?;
                continue;
            }
            if let Some(target) = line.trim().strip_prefix('@') {
                let (hole, spec) = target
                    .split_once(' ')
                    .ok_or_else(|| format!("line {}: a target of nothing", at + 1))?;
                let spec =
                    serde_json::from_str(spec).map_err(|err| format!("line {}: {err}", at + 1))?;
                if has_any(&spec) {
                    return Err(format!("line {}: something goes unsaid", at + 1));
                }
                row.targets.push((hole.to_owned(), spec));
                continue;
            }
            if let Some(target) = line.trim().strip_prefix('?') {
                let (hole, spec) = target
                    .split_once(' ')
                    .ok_or_else(|| format!("line {}: a target of nothing", at + 1))?;
                let spec =
                    serde_json::from_str(spec).map_err(|err| format!("line {}: {err}", at + 1))?;
                row.before.push((hole.to_owned(), spec));
                continue;
            }
            for way in either(line.trim()) {
                let way = tokens(&way).map_err(|fault| format!("line {}: {fault}", at + 1))?;
                unsaid(row, &way).map_err(|fault| format!("line {}: {fault}", at + 1))?;
                row.ways.push(way);
            }
            continue;
        }
        let (kind, data) = line
            .split_once(' ')
            .ok_or_else(|| format!("line {}: a kind without data", at + 1))?;
        let data = serde_json::from_str(data).map_err(|err| format!("line {}: {err}", at + 1))?;
        if kind != "ability" && by_number(&data) {
            return Err(format!("line {}: a target by its number", at + 1));
        }
        if has_any(&data) {
            return Err(format!("line {}: something goes unsaid", at + 1));
        }
        rows.push(Row {
            kind: kind.to_owned(),
            data,
            ways: Vec::new(),
            nouns: None,
            targets: Vec::new(),
            before: Vec::new(),
            it: Vec::new(),
        });
    }
    let mut table = Table::default();
    for row in rows {
        // The qualities of a group have no order, so none of them opens it.
        let opening = match row.kind.as_str() {
            "group" | "groups" => String::new(),
            _ => opens(&row.data),
        };
        let key = (row.kind.clone(), opening);
        table.rows.entry(key).or_default().push(row);
    }
    Ok(table)
}

/// Whether the data names a target by its number: its words would say what may be chosen, and the row not know.
fn by_number(data: &Value) -> bool {
    match data {
        Value::Array(items) => items.iter().any(by_number),
        Value::Object(map) => map
            .iter()
            .any(|(key, value)| (key == "Target" && value.is_u64()) || by_number(value)),
        _ => false,
    }
}

/// The texts of a line with "[one|other]" in it.
fn either(line: &str) -> Vec<String> {
    let Some((head, rest)) = line.split_once('[') else {
        return vec![line.to_owned()];
    };
    let Some((ways, tail)) = rest.split_once(']') else {
        return vec![line.to_owned()];
    };
    let tails = either(tail);
    ways.split('|')
        .flat_map(|way| tails.iter().map(move |tail| format!("{head}{way}{tail}")))
        .collect()
}

/// The words and holes of a wording.
fn tokens(way: &str) -> Result<Vec<Token>, String> {
    let mut found = Vec::new();
    // The clause has the mark after a plural as a word of its own.
    let way = way.swap_all("s' ", "s ' ");
    let mut rest = way.as_str();
    while let Some((head, tail)) = rest.split_once('<') {
        let (hole, after) = tail
            .split_once('>')
            .ok_or_else(|| "a hole without an end".to_owned())?;
        // What touches the hole is of the same word.
        let at = head.rfind(char::is_whitespace).map_or(0, |at| at + 1);
        let (head, before) = head.split_at(at);
        let letter = |c: char| !c.is_alphanumeric();
        let (behind, after) = after.split_at(after.find(letter).unwrap_or(after.len()));
        if !head.trim().is_empty() {
            found.push(Token::Words(head.trim().to_owned()));
        }
        let mut words = hole.split(' ').map(str::to_owned);
        let name = words.next().unwrap_or_default();
        let how: Vec<String> = words.collect();
        // What says nothing of its own touches the word before it for its sake alone.
        let silent = how
            .first()
            .is_some_and(|word| ["known", "said", "done", "them", "hand"].contains(&word.as_str()))
            || how.last().is_some_and(|word| word == "known");
        if silent {
            let words = [before, behind].into_iter().filter(|word| !word.is_empty());
            found.extend(words.map(|word| Token::Words(word.to_owned())));
        }
        found.push(if silent || before.is_empty() && behind.is_empty() {
            Token::Hole(name, how)
        } else {
            Token::Part(before.to_owned(), (name, how), behind.to_owned())
        });
        rest = after;
    }
    if !rest.trim().is_empty() {
        found.push(Token::Words(rest.trim().to_owned()));
    }
    Ok(found)
}

/// The holes of the data, those that only keep a name left out.
fn holes(data: &Value, key: &str, found: &mut Vec<String>) {
    match data {
        Value::String(name) => {
            let names = matches!(
                key,
                "as" | "rest_as"
                    | "SetColorsChosen"
                    | "revealed_as"
                    | "winner"
                    | "Bound"
                    | "ChosenAs"
                    | "SetLandTypesChosen"
            );
            if let Some(name) = name.strip_prefix('$').filter(|_| !names) {
                let name = name.trim_end_matches("..");
                if name != ANY {
                    found.push(name.split(':').next().unwrap_or(name).to_owned());
                }
            }
        }
        Value::Array(items) => items.iter().for_each(|item| holes(item, key, found)),
        Value::Object(map) => {
            for (key, child) in map {
                holes(child, key.split(['=', '?']).next().unwrap_or(key), found);
            }
        }
        _ => {}
    }
}

/// Refuses a wording that leaves a hole of the data unsaid.
fn unsaid(row: &Row, way: &[Token]) -> Result<(), String> {
    let mut all = Vec::new();
    holes(&row.data, "", &mut all);
    let targets = || row.targets.iter().chain(&row.before);
    targets().for_each(|(_, spec)| holes(spec, "", &mut all));
    all.retain(|hole| !targets().any(|(target, _)| target == hole));
    for hole in all {
        let said = way.iter().any(|token| match token {
            Token::Hole(name, how) | Token::Part(_, (name, how), _) => {
                name.split('+').any(|name| name == hole) || how.contains(&hole)
            }
            Token::Words(_) => false,
        });
        if !said {
            return Err(format!("{hole} is not said"));
        }
    }
    Ok(())
}

/// The value a default in a key stands for.
fn default(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or_else(|_| json!(text))
}

/// Whether the value is what a hole takes.
fn takes(guard: &str, value: &Value) -> bool {
    match guard {
        "num" => value.is_u64(),
        "less" => value.as_i64().is_some_and(|number| number < 0),
        "str" => value.is_string(),
        "list" => value.is_array(),
        "data" => value.is_object(),
        "target" => value.get("Target").is_some(),
        "bound" => value.get("Bound").is_some(),
        "player" => super::clx_names::names_player(value),
        "each" => value.get("Each").is_some(),
        _ => false,
    }
}

/// Whether the value has the shape, what stands in its holes noted.
fn fits(shape: &Value, value: &Value, key: &str, holes: &mut Holes) -> bool {
    match shape {
        Value::String(name) => {
            let Some(hole) = name.strip_prefix('$') else {
                return shape == value;
            };
            if hole == ANY {
                return true;
            }
            // "$x~moved" is a name made from another.
            let (hole, tail) = hole
                .split_once('~')
                .map_or((hole, None), |(a, b)| (a, Some(b)));
            let (hole, guard) = hole
                .split_once(':')
                .map_or((hole, None), |(a, b)| (a, Some(b)));
            let value = match tail {
                None => value.clone(),
                Some(tail) => {
                    let head = value
                        .as_str()
                        .and_then(|name| name.strip_suffix(tail)?.strip_suffix('~'));
                    match head {
                        Some(head) => json!(head),
                        None => return false,
                    }
                }
            };
            if guard.is_some_and(|guard| !takes(guard, &value)) {
                return false;
            }
            if let Some((_, known)) = holes.iter().find(|(name, _)| name == hole) {
                return *known == value;
            }
            // Two names are two targets: a creature that fights itself is not "those creatures fight each other".
            if guard == Some("target") && holes.iter().any(|(_, known)| *known == value) {
                return false;
            }
            holes.push((hole.to_owned(), value));
            true
        }
        Value::Array(shapes) => {
            let Some(items) = value.as_array() else {
                return false;
            };
            let rest = shapes
                .iter()
                .position(|shape| shape.as_str().is_some_and(|name| name.ends_with("..")));
            match rest {
                // The qualities of a group have no order.
                None if QUALITIES.contains(&key) => {
                    shapes.len() == items.len() && among(shapes, items.clone(), None, holes)
                }
                None => {
                    shapes.len() == items.len()
                        && shapes
                            .iter()
                            .zip(items)
                            .all(|(shape, item)| fits(shape, item, "", holes))
                }
                Some(at) => {
                    let mut shapes = shapes.clone();
                    let rest = shapes.remove(at);
                    let rest = rest.as_str().unwrap_or_default().trim_end_matches("..");
                    among(&shapes, items.clone(), Some(rest), holes)
                }
            }
        }
        Value::Object(shapes) => {
            let Some(map) = value.as_object() else {
                return false;
            };
            let mut seen = 0;
            // "..": the other fields, as one part of their own.
            let mut others = shapes.contains_key("..").then(|| map.clone());
            for (key, shape) in shapes.iter().filter(|(key, _)| *key != "..") {
                let (key, or) = key
                    .split_once('=')
                    .map_or((key.as_str(), None), |(key, or)| (key, Some(or)));
                let fine = match (map.get(key), or) {
                    (Some(value), _) => {
                        seen += 1;
                        fits(shape, value, key, holes)
                    }
                    (None, Some(or)) => fits(shape, &default(or), key, holes),
                    (None, None) => false,
                };
                if !fine {
                    return false;
                }
                if let Some(others) = &mut others {
                    others.remove(key);
                }
            }
            match others {
                Some(others) => {
                    !others.is_empty() && fits(&shapes[".."], &Value::Object(others), "", holes)
                }
                None => seen == map.len(),
            }
        }
        _ => shape == value,
    }
}

/// Whether each shape is of an item of its own, the other items noted as the rest when the shape has one.
fn among(shapes: &[Value], items: Vec<Value>, rest: Option<&str>, holes: &mut Holes) -> bool {
    let Some((shape, others)) = shapes.split_first() else {
        return rest.is_none_or(|rest| fits(&json!(rest), &Value::Array(items), "", holes));
    };
    for at in 0..items.len() {
        let mut tried = holes.clone();
        if fits(shape, &items[at], "", &mut tried) {
            let mut left = items.clone();
            left.remove(at);
            if among(others, left, rest, &mut tried) {
                *holes = tried;
                return true;
            }
        }
    }
    false
}

/// The hole of what a target chosen before may be besides: it is not said again.
const ANY: &str = "_";

/// The qualities of a group, given as they are or as each of it.
fn qualities(value: &Value) -> Option<&Vec<Value>> {
    value.as_array().or_else(|| value.get("Each")?.as_array())
}

/// The word of a kind.
fn kind_word(value: &Value) -> Option<String> {
    let name = value
        .as_str()
        .or_else(|| entry(value).and_then(|(_, name)| name.as_str()))?;
    Some(name.to_lowercase())
}

/// The words of a time.
fn time(value: &Value) -> &'static [&'static str] {
    match value.as_str() {
        Some("UntilEndOfTurn") => &["until end of turn", "this turn"],
        Some("UntilYourNextTurn") => &["until your next turn"],
        Some("UntilYourNextEndStep") => &["until your next end step"],
        Some("UntilEndOfYourNextTurn") => &[
            "until the end of your next turn",
            "until end of your next turn",
        ],
        Some("TheirNextTurn") => &["during their next turn"],
        Some("UntilEndOfCombat") => &["this combat"],
        _ => &[],
    }
}

/// The symbol of a color of mana.
fn symbol(value: &Value) -> Option<&'static str> {
    Some(match value.as_str()? {
        "White" => "{w}",
        "Blue" => "{u}",
        "Black" => "{b}",
        "Red" => "{r}",
        "Green" => "{g}",
        "Colorless" => "{c}",
        _ => return None,
    })
}

/// What stands in the holes joined by "+", a constant written "=Name".
fn joined(names: &str, holes: &Holes) -> Option<Value> {
    if !names.contains('+') && !names.starts_with('=') {
        let known = holes.iter().find(|(known, _)| known == names);
        return known.map(|(_, value)| value.clone());
    }
    let mut all = Vec::new();
    for name in names.split('+') {
        let part = match name.strip_prefix('=') {
            // Cards that lie nowhere in the words: "a land card".
            Some("Card") => json!({ "In": "Pile" }),
            Some(name) => json!(name),
            None => holes.iter().find(|(known, _)| known == name)?.1.clone(),
        };
        match part {
            Value::Array(items) => all.extend(items),
            Value::Object(map) if map.len() == 1 && map.contains_key("Each") => {
                all.extend(map["Each"].as_array().cloned().unwrap_or_default());
            }
            part => all.push(part),
        }
    }
    Some(if names.contains('+') {
        Value::Array(all)
    } else {
        all.remove(0)
    })
}

/// The adjectives the table has for a quality.
pub(super) fn adjectives(item: &Value) -> Vec<String> {
    let rows = table().rows.get(&("adj".to_owned(), opens(item)));
    let rows = rows.into_iter().flatten();
    let same = rows.filter(|row| fits(&row.data, item, "", &mut Holes::new()));
    same.flat_map(|row| &row.ways)
        .filter_map(|way| match way.as_slice() {
            [Token::Words(words)] => Some(words.clone()),
            _ => None,
        })
        .collect()
}

/// The rows of a kind that have the part, each with what stands in its holes.
fn of_kind<'t>(kind: &'t str, part: &'t Value) -> impl Iterator<Item = (&'static Row, Holes)> + 't {
    let mut keys = vec![opens(part), String::new()];
    keys.dedup();
    let rows = keys
        .into_iter()
        .filter_map(|key| table().rows.get(&(kind.to_owned(), key)));
    rows.flatten().filter_map(|row| {
        let mut holes = Holes::new();
        let key = if kind.starts_with("group") {
            "Each"
        } else {
            ""
        };
        fits(&row.data, part, key, &mut holes).then_some((row, holes))
    })
}

/// Whether the table has words for the part.
pub(super) fn has_rows(kind: &str, part: &Value) -> bool {
    of_kind(kind, part).next().is_some()
}

/// The texts the table has for a part of this kind whose holes have words of their own: the name of a keyword.
pub(super) fn texts(kind: &str, part: &Value) -> Vec<String> {
    let mut found = Vec::new();
    for (row, holes) in of_kind(kind, part) {
        for way in &row.ways {
            let mut all = vec![String::new()];
            for token in way {
                let (before, hole, behind) = match token {
                    Token::Words(words) => (words.as_str(), None, ""),
                    Token::Hole(name, how) => ("", Some((name, how)), ""),
                    Token::Part(before, (name, how), behind) => {
                        (before.as_str(), Some((name, how)), behind.as_str())
                    }
                };
                let said = match hole {
                    None => vec![before.to_owned()],
                    Some((name, how)) => {
                        let how: Vec<&str> = how.iter().map(String::as_str).collect();
                        let words = joined(name, &holes)
                            .and_then(|value| fixed_words(&value, &how, &holes))
                            .unwrap_or_default();
                        let words = words.iter();
                        words
                            .map(|word| format!("{before}{word}{behind}"))
                            .collect()
                    }
                };
                all = all
                    .iter()
                    .flat_map(|head| said.iter().map(move |word| format!("{head} {word}")))
                    .collect();
            }
            found.extend(all.iter().map(|text| text.trim().to_owned()));
        }
    }
    found
}

/// The holes at the "as" of the steps, and of those inside them that add to what they name.
fn named_holes(steps: &[Value]) -> Vec<&str> {
    let mut found = Vec::new();
    for (kind, body) in steps.iter().filter_map(entry) {
        found.extend(body.get("as").and_then(Value::as_str));
        if kind == "RepeatEach" {
            // What each time adds to is known when all are done; the one of this time is not.
            found.pop();
            let inner = body["effects"].as_array().map_or(&[][..], Vec::as_slice);
            let adds = (inner.iter().filter_map(entry))
                .filter(|(_, body)| body.get("adds") == Some(&json!(true)))
                .filter_map(|(_, body)| body["as"].as_str());
            found.extend(adds);
        }
    }
    found
}

/// The names the steps of a row give what they take, by the holes at their "as": one thing under all of them.
fn names_given(data: &Value, holes: &Holes) -> Vec<Value> {
    let steps = match data {
        Value::Array(steps) => steps.as_slice(),
        step => std::slice::from_ref(step),
    };
    (named_holes(steps).into_iter())
        .filter_map(|hole| hole.strip_prefix('$'))
        .filter_map(|hole| holes.iter().find(|(name, _)| name == hole))
        .map(|(_, name)| json!({ "Bound": name }))
        .collect()
}

/// What stands in a hole.
fn in_hole<'a>(holes: &'a Holes, hole: &str) -> Option<&'a Value> {
    let known = holes.iter().find(|(known, _)| known == hole);
    known.map(|(_, value)| value)
}

/// The texts of a hole that is said in words of its own wherever it stands; nothing for the ways that walk the clause.
fn fixed_words(value: &Value, how: &[&str], holes: &Holes) -> Option<Vec<String>> {
    let name = |name: &str| super::clx_text::words_of(name).join(" ");
    let one = |text: Option<String>| text.into_iter().collect::<Vec<_>>();
    let other = |hole: &str| in_hole(holes, hole).unwrap_or(&Value::Null).clone();
    Some(match how {
        ["ctr"] => vec![counter(value)],
        ["kind"] => one(kind_word(value)),
        ["kinds"] => one(kind_word(value).map(|word| super::clx_names::many(&word))),
        ["name" | "mana"] => one(value.as_str().map(name)),
        ["named"] => value
            .as_str()
            .map_or_else(Vec::new, |text| vec![name(text), "~".to_owned()]),
        ["stat"] => one(super::clx_groups::stat_word(value).map(str::to_owned)),
        // A figure: "between 0 and 13".
        ["fig"] => vec![value.to_string()],
        ["nth"] => {
            let names = ["first", "second", "third", "fourth", "fifth", "sixth"];
            let at = value.as_u64().and_then(|at| usize::try_from(at).ok());
            let name = at.and_then(|at| names.get(at.checked_sub(1)?));
            name.map_or_else(Vec::new, |name| vec![(*name).to_owned()])
        }
        ["die"] => match value.as_u64() {
            Some(6) => vec!["six-sided".to_owned()],
            Some(20) => vec!["twenty-sided".to_owned()],
            _ => Vec::new(),
        },
        ["dn"] => vec![format!("d{value}")],
        // Power and toughness.
        ["pt", hole] => vec![format!("{value}/{}", other(hole))],
        // A change of power and toughness: "+1/+3".
        ["plus", hole] => vec![format!("+{value}/+{}", other(hole))],
        ["minus0"] => vec![format!("{value}/-0")],
        ["plus0"] => vec![format!("+{value}/+0")],
        // Generic mana: "{2}".
        ["gen"] => vec![format!("{{{value}}}")],
        ["sym"] => one(symbol(value).map(str::to_owned)),
        _ => return None,
    })
}

/// The token after which the one target of a row is known: the end of the sentence that chooses it, when more follows.
fn named_early(row: &Row, way: &[Token]) -> Option<usize> {
    if row.targets.len() != 1 {
        return None;
    }
    let mut chosen = false;
    way.iter().position(|token| {
        let Token::Words(words) = token else {
            return false;
        };
        let words = words.split(' ');
        let ends = chosen && words.clone().next() == Some(".");
        chosen |= words.clone().any(|word| word == "target");
        ends
    })
}

impl Script<'_> {
    /// The places after the rows of a kind that have the part, with how many steps each took.
    fn rows(&self, kind: &str, part: &Value, place: &Place) -> Vec<(usize, Place)> {
        let mut found = Vec::new();
        for key in [opens(part), String::new()] {
            let Some(rows) = table().rows.get(&(kind.to_owned(), key)) else {
                continue;
            };
            for row in rows {
                let mut holes = Holes::new();
                // Several steps are the first of those that are left.
                let (count, whole) = match (&row.data, part) {
                    (Value::Array(shapes), Value::Array(steps)) if kind == "step" => {
                        if steps.len() < shapes.len() {
                            continue;
                        }
                        let first = Value::Array(steps[..shapes.len()].to_vec());
                        (shapes.len(), fits(&row.data, &first, "", &mut holes))
                    }
                    (shape, Value::Array(steps)) if kind == "step" => (
                        1,
                        steps
                            .first()
                            .is_some_and(|step| fits(shape, step, "", &mut holes)),
                    ),
                    (shape, part) => (1, fits(shape, part, "", &mut holes)),
                };
                if !whole
                    || !self.chosen_here(row, &mut holes, place)
                    || !self.chosen_before(row, &mut holes, place)
                {
                    continue;
                }
                // What an ability is about is known before its steps, what a condition is about once it is said.
                let about = |on: Place| match &row.nouns {
                    Some((nouns, many)) if !row.it.is_empty() => on.saying(Said {
                        now: row.it.clone(),
                        was: Vec::new(),
                        nouns: nouns.clone(),
                        many: *many,
                        player: nouns.iter().any(|noun| noun == "player"),
                    }),
                    _ => on,
                };
                let place = &match kind {
                    "ability" => about(place.clone()),
                    _ => place.clone(),
                };
                for way in &row.ways {
                    let early = named_early(row, way);
                    let after = |on: Place| match early {
                        Some(_) => self.chose(row, &holes, on),
                        None => on,
                    };
                    let (head, tail) = way.split_at(early.unwrap_or(way.len()));
                    let heads = self.way(head, &holes, place).into_iter().map(after);
                    let whole = heads.flat_map(|on| self.way(tail, &holes, &on));
                    for on in whole {
                        let on = match &row.nouns {
                            _ if early.is_some() => on,
                            _ if !row.it.is_empty() => match kind {
                                "ability" => on,
                                _ => about(on),
                            },
                            _ if !row.targets.is_empty() => self.chose(row, &holes, on),
                            Some((nouns, many)) => {
                                let now = if kind == "step" {
                                    names_given(&row.data, &holes)
                                } else {
                                    vec![part.clone()]
                                };
                                // A card a step takes from what is yours is yours.
                                let mut on = on;
                                if kind == "step"
                                    && row.data.to_string().contains(r#"{"OwnedBy":"You"}"#)
                                {
                                    for name in &now {
                                        on = on.owned(name, Some(&json!("You")));
                                    }
                                }
                                on.saying(Said {
                                    now,
                                    was: Vec::new(),
                                    nouns: nouns.clone(),
                                    many: *many,
                                    player: kind == "player"
                                        || nouns.iter().any(|noun| noun == "player"),
                                })
                            }
                            None => on,
                        };
                        found.push((count, on));
                    }
                }
            }
        }
        found
    }

    /// Whether the targets a row chooses are of its kind and were not named before.
    fn chosen_here(&self, row: &Row, holes: &mut Holes, place: &Place) -> bool {
        row.targets.iter().all(|(hole, shape)| {
            let named = holes.iter().find(|(known, _)| known == hole);
            let Some(target) = named.map(|(_, target)| target.clone()) else {
                return false;
            };
            let index = target.get("Target").and_then(Value::as_u64);
            let spec = index
                .and_then(|index| usize::try_from(index).ok())
                .and_then(|index| self.targets.get(index));
            place.find(&target, true).is_none()
                && spec.is_some_and(|spec| fits(shape, spec, "", holes))
        })
    }

    /// Whether the targets a row calls by what they are were chosen as that, and before.
    fn chosen_before(&self, row: &Row, holes: &mut Holes, place: &Place) -> bool {
        row.before.iter().all(|(hole, shape)| {
            let Some(target) = in_hole(holes, hole).cloned() else {
                return false;
            };
            let index = target.get("Target").and_then(Value::as_u64);
            let spec = index
                .and_then(|index| usize::try_from(index).ok())
                .and_then(|index| self.targets.get(index));
            place.find(&target, true).is_some()
                && spec.is_some_and(|spec| fits(shape, spec, "", holes))
        })
    }

    /// The place with the targets of a row named.
    fn chose(&self, row: &Row, holes: &Holes, place: Place) -> Place {
        let (nouns, many) = row.nouns.clone().unwrap_or_default();
        let targets = row.targets.iter();
        let targets = targets.filter_map(|(hole, _)| holes.iter().find(|(known, _)| known == hole));
        targets.fold(place, |mut on, (_, target)| {
            // "Target permanent you both own and control": it goes back to your hand.
            let own = row.targets.iter().any(|(_, spec)| {
                let spec = spec.get("what");
                let spec = spec.and_then(|what| what["ChosenBy"].get("what")).or(spec);
                spec.and_then(|what| what["Object"].as_array())
                    .is_some_and(|sel| sel.contains(&json!({ "OwnedBy": "You" })))
            });
            if own && row.targets.len() == 1 {
                on = on.owned(target, Some(&json!("You")));
            }
            // Without nouns of its own it has those of what may be chosen.
            let index = target.get("Target").and_then(Value::as_u64);
            if row.nouns.is_none()
                && let Some(index) = index
                && let Some(spec) = usize::try_from(index)
                    .ok()
                    .and_then(|at| self.targets.get(at))
            {
                return Self::with_reals(on, &[(index, spec.clone())]);
            }
            on.saying(Said {
                now: vec![target.clone()],
                was: Vec::new(),
                nouns: nouns.clone(),
                many,
                player: nouns.iter().any(|noun| noun == "player"),
            })
        })
    }

    /// The places after a wording.
    fn way(&self, way: &[Token], holes: &Holes, place: &Place) -> Vec<Place> {
        let mut places = vec![place.clone()];
        for token in way {
            let mut next = Vec::new();
            for on in &places {
                // A wording that does not begin here costs nothing.
                if !matches!(token, Token::Words(_)) && !self.work() {
                    return Vec::new();
                }
                match token {
                    Token::Words(words) => {
                        if let Some(mut on) = self.lit(on, words) {
                            // Who did the sentence before is not who does the next.
                            if words.split(' ').any(|word| word == ".") {
                                on.doer = None;
                                on.have = false;
                            }
                            next.push(on);
                        }
                    }
                    Token::Part(before, (name, how), behind) => {
                        let how: Vec<&str> = how.iter().map(String::as_str).collect();
                        let words = joined(name, holes)
                            .and_then(|value| fixed_words(&value, &how, holes))
                            .unwrap_or_default();
                        let words = words.iter();
                        next.extend(
                            words.filter_map(|word| {
                                self.lit(on, &format!("{before}{word}{behind}"))
                            }),
                        );
                    }
                    Token::Hole(name, how) => {
                        let value = match name.as_str() {
                            "you" => Some(json!("You")),
                            "this" => Some(json!("This")),
                            // What a row before named without a name in the rules ("@it"): the cards of a hand.
                            name if name.starts_with('?') => Some(json!({ "Bound": name })),
                            // "a+=Card": both qualities as one group.
                            name => joined(name, holes),
                        };
                        if let Some(value) = value {
                            next.extend(self.filled(&value, how, holes, on));
                        }
                    }
                }
            }
            Self::few(&mut next);
            places = next;
        }
        places
    }

    /// The places after what stands in a hole, said as the wording asks.
    fn filled(&self, value: &Value, how: &[String], holes: &Holes, place: &Place) -> Vec<Place> {
        let words: Vec<&str> = how.iter().map(String::as_str).collect();
        if let Some(texts) = fixed_words(value, &words, holes) {
            let texts = texts.iter();
            return texts.filter_map(|words| self.lit(place, words)).collect();
        }
        if let Some(places) = self.relied_on(value, &words, place) {
            return places;
        }
        match words.as_slice() {
            // The player the words before it told of first, known by the name from there on.
            ["first", noun] => {
                let name = json!({ "Bound": value });
                let told = super::clx_names::someone(&name, noun, false);
                vec![place.clone().saying(told)]
            }
            ["obj"] => Self::places(self.object(value, place)),
            ["its"] => self.owner(value, place),
            ["who"] => Self::places(self.player(value, place)),
            ["do", verb] => self.doing(value, verb, place),
            ["may"] => self.may(value, place),
            ["n"] => self.number(value, place),
            ["amt"] => self.amount(value, place),
            // An amount that differs for each player just told of: "the number of cards in that player's hand".
            ["amt", who] => in_hole(holes, who).map_or_else(Vec::new, |who| {
                let on = Self::each_told(who, "player", place);
                self.amount(value, &on)
            }),
            // "for each card in your hand"; a number of times would go unsaid.
            ["each"] if value.get("Times").is_none() => {
                self.for_each(std::slice::from_ref(value), place)
            }
            ["cond"] => self.condition(value, place),
            // The wordings of another kind of row: "if a player would gain life".
            ["say", kind] => self.worded(kind, value, place),
            // What happens to the thing in the other hole, after its name.
            ["mods", hole] => in_hole(holes, hole).map_or_else(Vec::new, |who| {
                let body = json!({ "affected": who, "mods": value });
                self.changes(&body, &[], place, Some(place), Self::static_stoods)
            }),
            ["cost"] => self.one_cost(value, false, place),
            // All that is paid at once: "pay {b} and 1 life".
            ["costs"] => self.costs_paid(&super::czb_costs::costs(value), place),
            ["steps"] => {
                let one = std::slice::from_ref(value);
                self.inside(value.as_array().map_or(one, Vec::as_slice), place)
            }
            // Steps the player just told of does: "each opponent who can't loses 1 life".
            ["by", who] => in_hole(holes, who).map_or_else(Vec::new, |who| {
                let one = std::slice::from_ref(value);
                self.done_by(who, value.as_array().map_or(one, Vec::as_slice), place)
            }),
            // The steps of a "when you do", which choose their own targets.
            ["reflex"] => self.reflexive(value, place),
            ["event"] => self.happens(value, place),
            ["kw"] => {
                let texts = self.keyword(value);
                texts
                    .iter()
                    .filter_map(|words| self.lit(place, words))
                    .collect()
            }
            ["time" | "ahead"] => self.timed(value, words[0] == "ahead", place),
            // The last thing named, which the words mean without a name.
            ["known"] => {
                // "That many cards": a count is named after what was counted.
                let counted = value.as_str().map(|name| json!({ "Bound": name }));
                let find = |named| place.find(super::clx_names::plain(named), true);
                // How many were moved is of what was moved.
                let moved = (value.as_str().or_else(|| value["Bound"].as_str()))
                    .and_then(|name| name.strip_suffix("~moved"))
                    .map(|name| json!({ "Bound": name }));
                let at = find(value)
                    .or_else(|| counted.as_ref().and_then(find))
                    .or_else(|| moved.as_ref().and_then(find));
                let last = at.is_some_and(|at| {
                    let said = &place.said[at];
                    !place.said[at + 1..]
                        .iter()
                        .any(|other| other.player == said.player)
                });
                last.then(|| place.clone()).into_iter().collect()
            }
            // "Artifacts, creatures, and lands".
            ["list"] => {
                let words: Option<Vec<String>> = value
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(kind_word)
                    .collect();
                let listed = words.map(|words| self.listed(&words, true, place));
                listed.into_iter().flatten().map(|(on, ())| on).collect()
            }
            // A number the rules take away.
            ["less"] => value
                .as_i64()
                .map_or_else(Vec::new, |number| self.number(&json!(-number), place)),
            ["quote"] => self.lit(place, "\"").map_or_else(Vec::new, |on| {
                let ends = self.quoted(value, &on);
                ends.iter().filter_map(|on| self.lit(on, "\"")).collect()
            }),
            ["clause"] => self.clause(value, false, place),
            ["clauses"] => self.clause(value, true, place),
            ["pick", hole, rest @ ..] => self.picked_as(value, (hole, rest.first()), holes, place),
            [way, rest @ ..] => self.of_a_group(value, way, rest, holes, place),
            [] => Vec::new(),
        }
    }

    /// The places after a time, or after a time at the front of its sentence.
    fn timed(&self, value: &Value, ahead: bool, place: &Place) -> Vec<Place> {
        let times = time(value);
        if ahead {
            return times
                .iter()
                .filter(|words| words.starts_with("until"))
                .filter_map(|words| self.lit(place, &format!("{words},")))
                .collect();
        }
        let mut found: Vec<Place> = times
            .iter()
            .filter_map(|words| self.lit(place, words))
            .collect();
        if times.iter().any(|words| self.opened_by(words, place)) {
            found.push(place.clone());
        }
        found
    }

    /// What is taken from among the group, under the name the step gives it; the second hole is how many.
    fn picked_as(
        &self,
        value: &Value,
        (hole, many): (&str, Option<&&str>),
        holes: &Holes,
        place: &Place,
    ) -> Vec<Place> {
        let Some(name) = in_hole(holes, hole) else {
            return Vec::new();
        };
        let count = many.and_then(|hole| in_hole(holes, hole)).cloned();
        let owed = Owed {
            name: name.as_str().unwrap_or_default().to_owned(),
            from: value.clone(),
            count: count.unwrap_or(json!(1)),
            who: json!("You"),
            may: false,
            random: false,
            rest: None,
            every: false,
        };
        Self::places(self.choice(&owed, place))
    }

    /// One of a group, or several, known by a name from there on where the wording says "as".
    fn of_a_group(
        &self,
        value: &Value,
        way: &str,
        rest: &[&str],
        holes: &Holes,
        place: &Place,
    ) -> Vec<Place> {
        let Some(sel) = qualities(value) else {
            return Vec::new();
        };
        let found = match way {
            "one" => self.one_of(sel, false, place),
            "single" | "many" => self.group(sel, way == "many", place),
            _ => return Vec::new(),
        };
        let hole = match rest {
            [] => return found.into_iter().map(|(on, _)| on).collect(),
            ["as", hole] => in_hole(holes, hole),
            _ => None,
        };
        let Some(name) = hole.map(|name| json!({ "Bound": name })) else {
            return Vec::new();
        };
        let owner = super::clx_groups::owner_in(sel);
        found
            .into_iter()
            .map(|(on, nouns)| {
                on.owned(&name, owner).saying(Said {
                    now: vec![name.clone()],
                    was: Vec::new(),
                    nouns,
                    many: way == "many",
                    player: false,
                })
            })
            .collect()
    }

    /// The places after a group as the table words it, with the nouns it has from there on.
    pub(super) fn worded_group(
        &self,
        sel: &[Value],
        many: bool,
        place: &Place,
    ) -> Vec<(Place, Vec<String>)> {
        let kind = if many { "groups" } else { "group" };
        let mut found = Vec::new();
        for (row, holes) in of_kind(kind, &json!(sel)) {
            let nouns = row.nouns.as_ref().map(|(nouns, _)| nouns.clone());
            for way in &row.ways {
                let ends = self.way(way, &holes, place).into_iter();
                found.extend(ends.map(|on| (on, nouns.clone().unwrap_or_default())));
            }
        }
        found
    }

    /// The places after one change of a thing as the table words it, with the verb it opens with: one the change before it
    /// opened with too may go unsaid.
    pub(super) fn worded_change(
        &self,
        change: &Value,
        last: Option<&str>,
        place: &Place,
    ) -> Vec<(String, Place)> {
        let mut found = Vec::new();
        for (row, holes) in of_kind("mod", change) {
            for way in &row.ways {
                let Some((Token::Words(words), tail)) = way.split_first() else {
                    continue;
                };
                let (verb, more) = words.split_once(' ').unwrap_or((words, ""));
                let verbs: &[&str] = match verb {
                    "has" => &["has", "have", "gains", "gain"],
                    "gets" => &["gets", "get"],
                    "is" => &["is", "are"],
                    "becomes" => &["becomes", "become"],
                    "loses" => &["loses", "lose"],
                    _ => &[verb],
                };
                let mut starts: Vec<(String, Place)> = verbs
                    .iter()
                    .filter_map(|verb| Some(((*verb).to_owned(), self.lit(place, verb)?)))
                    .collect();
                if let Some(last) = last.filter(|last| verbs.contains(last)) {
                    starts.push((last.to_owned(), place.clone()));
                }
                for (verb, on) in starts {
                    let on = self.lit(&on, more);
                    let ends = on.map_or_else(Vec::new, |on| self.way(tail, &holes, &on));
                    found.extend(ends.into_iter().map(|on| (verb.clone(), on)));
                }
            }
        }
        found
    }

    /// The places after the first steps as the table words them, with how many those are.
    pub(super) fn worded_steps(&self, effects: &[Value], place: &Place) -> Vec<(usize, Place)> {
        let mut found = self.rows("step", &json!(effects), place);
        for (count, on) in &mut found {
            *on = Self::told(&effects[..*count], on.clone());
        }
        found
    }

    /// The places after a part of this kind as the table words it.
    pub(super) fn worded(&self, kind: &str, part: &Value, place: &Place) -> Vec<Place> {
        let found = self.rows(kind, part, place);
        found.into_iter().map(|(_, on)| on).collect()
    }
}

#[cfg(test)]
mod tests {
    //! Goal: every row reads and says all it holds, a shape takes only data that has nothing more, and words of a hole left
    //! out are a fault.
    use rstest::rstest;
    use serde_json::{Value, json};

    use super::{Holes, TABLE, either, fits, parse};

    #[test]
    fn every_row_says_all_it_holds() {
        let table = parse(TABLE).unwrap();
        for row in table.rows.values().flatten() {
            assert!(!row.ways.is_empty(), "no words: {}", row.data);
        }
    }

    #[rstest]
    #[case::unsaid("step {\"Draw\":{\"count\":\"$n\"}}\n  draw cards")]
    #[case::no_data("  draw cards")]
    #[case::not_json("step {Draw}\n  draw")]
    #[case::unsaid_part("step {\"Draw\":{\"count\":\"$_\"}}\n  draw cards")]
    #[case::unsaid_of_a_choice("object \"$t\"\n  @t {\"what\":\"$_\"}\n  target creature")]
    #[case::a_target_before_of_nothing("object \"$t\"\n  ?t\n  the creature")]
    #[case::a_target_before_unsaid("object \"$t\"\n  ?t {\"what\":\"$q\"}\n  the creature")]
    #[case::open_hole("step {\"Draw\":{\"count\":\"$n\"}}\n  draw <n n cards")]
    fn a_faulty_row_is_told(#[case] text: &str) {
        assert!(parse(text).is_err());
    }

    #[rstest]
    #[case::same(json!({ "Draw": { "count": "$n" } }), json!({ "Draw": { "count": 2 } }), true)]
    #[case::one_field_more(json!({ "Draw": { "count": "$n" } }), json!({ "Draw": { "count": 2, "who": "You" } }), false)]
    #[case::one_field_less(json!({ "Draw": { "count": "$n" } }), json!({ "Draw": {} }), false)]
    #[case::a_default(json!({ "Draw": { "count=1": "$n" } }), json!({ "Draw": {} }), true)]
    #[case::another_default(json!({ "Draw": { "who=You": "You" } }), json!({ "Draw": { "who": "Opponents" } }), false)]
    #[case::twice(json!(["$a", "$a"]), json!([1, 2]), false)]
    #[case::twice_the_same(json!(["$a", "$a"]), json!([2, 2]), true)]
    #[case::a_name_made(json!(["$a", "$a~moved"]), json!(["x", "x~moved"]), true)]
    #[case::another_name(json!(["$a", "$a~moved"]), json!(["x", "y~moved"]), false)]
    #[case::the_rest(json!([{ "In": "Exile" }, "$rest.."]), json!(["Other", { "In": "Exile" }]), true)]
    #[case::not_among(json!([{ "In": "Exile" }, "$rest.."]), json!(["Other"]), false)]
    #[case::two_targets(json!(["$a:target", "$b:target"]), json!([{ "Target": 0 }, { "Target": 1 }]), true)]
    #[case::one_target_twice(json!(["$a:target", "$b:target"]), json!([{ "Target": 0 }, { "Target": 0 }]), false)]
    #[case::a_longer_list(json!(["$a"]), json!([1, 2]), false)]
    #[case::anything_unsaid(json!({ "what": "$_" }), json!({ "what": { "Object": [] } }), true)]
    #[case::the_rest_unsaid(json!(["Spell", "$_.."]), json!(["Spell", { "In": "Stack" }]), true)]
    #[case::unsaid_beside_another(json!(["Spell", "$_.."]), json!([{ "In": "Stack" }]), false)]
    #[case::unsaid_is_there(json!({ "what": "$_" }), json!({}), false)]
    #[case::a_number(json!("$a:num"), json!("X"), false)]
    #[case::the_other_fields(json!({ "a": 1, "..": "$r" }), json!({ "a": 1, "b": 2, "c": 3 }), true)]
    #[case::no_other_field(json!({ "a": 1, "..": "$r" }), json!({ "a": 1 }), false)]
    #[case::the_named_field_differs(json!({ "a": 1, "..": "$r" }), json!({ "a": 2, "b": 2 }), false)]
    #[case::in_any_order(json!({ "Each": ["Other", "$a"] }), json!({ "Each": ["Token", "Other"] }), true)]
    #[case::steps_in_order(json!({ "then": ["Other", "$a"] }), json!({ "then": ["Token", "Other"] }), false)]
    fn a_shape_takes_only_its_own(#[case] shape: Value, #[case] value: Value, #[case] yes: bool) {
        assert_eq!(fits(&shape, &value, "", &mut Holes::new()), yes);
    }

    #[test]
    fn each_way_is_a_text_of_its_own() {
        assert_eq!(either("a [b|c|]d"), ["a bd", "a cd", "a d"]);
    }
}
