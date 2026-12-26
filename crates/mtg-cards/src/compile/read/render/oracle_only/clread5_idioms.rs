//! clread5: idioms that several cards share, worded as they are printed (checker only). What a card put onto the
//! battlefield is from the moment it enters ("It's a black Zombie in addition to its other colors and types."), a search
//! for a card one step up the curve from the one sacrificed ("with mana value equal to 1 plus the sacrificed creature's
//! mana value"), half a player's library milled ("mills half their library, rounded down"), a hand traded in ("Discard all
//! the cards in your hand, then draw that many cards."), a permanent card stolen from an opponent's library, a token that copies a
//! card as something else ("a copy of that card, except it's a 4/4 black Zombie"), what a rule makes of
//! a creature or a group ("gets +1/+1, has "...," and is a Rogue in addition to its other types."), and what is cheaper
//! ("Activated abilities of lands you control cost {1} less to activate.", "Spells you cast from your graveyard cost {1}
//! less to cast.").

use crate::seek::Seek as _;
use serde_json::{Map, Value, json};

use super::twin_json::inner_mut;
use super::w4d_parts::wordings;
use crate::ability::Ability;

/// A number no card of these idioms prints: the wordings with it are said again with the idiom in its place.
const STAND_IN: u64 = 7;

/// Adds the wordings of an ability in one of the shapes.
pub(super) fn add(ability: &Ability, texts: &mut Vec<String>) {
    let discount = matches!(ability, Ability::CostModifier { .. });
    let lasting = matches!(ability, Ability::Static { .. });
    if ability.effects().is_empty() && !discount && !lasting {
        return;
    }
    let Ok(value) = serde_json::to_value(ability) else {
        return;
    };
    let mut found = Vec::new();
    if discount {
        found.extend(cheaper(&value));
    }
    if lasting {
        found.extend(attached_is(&value));
    }
    found.extend(enters_as(&value));
    found.extend(one_plus(&value));
    found.extend(half_a_library(&value));
    found.extend(hand_traded_in(&value));
    found.extend(stolen(&value));
    found.extend(copies_as(&value));
    for text in found {
        if !texts.contains(&text) {
            texts.push(text);
        }
    }
}

/// Runs `change` on every object of the JSON that has the key alone, until it makes one change.
pub(super) fn first_step(
    value: &mut Value,
    key: &str,
    change: &mut dyn FnMut(&mut Value) -> bool,
) -> bool {
    match value {
        Value::Array(all) => all.iter_mut().any(|each| first_step(each, key, change)),
        Value::Object(map) => {
            if map.len() == 1
                && let Some(inner) = map.get_mut(key)
                && change(inner)
            {
                return true;
            }
            map.values_mut().any(|each| first_step(each, key, change))
        }
        _ => false,
    }
}

/// How many times the key stands in the JSON.
pub(super) fn times(value: &Value, key: &str) -> usize {
    match value {
        Value::Array(all) => all.iter().map(|each| times(each, key)).sum(),
        Value::Object(map) => {
            usize::from(map.contains_key(key))
                + map.values().map(|each| times(each, key)).sum::<usize>()
        }
        _ => 0,
    }
}

/// The word for what a sacrifice names: its one card type.
fn sacrificed_word(filter: &Value) -> Option<&'static str> {
    let mut types = filter
        .as_array()?
        .iter()
        .filter_map(|pred| pred.get("Type"));
    let word = match types.next()?.as_str()? {
        "Artifact" => "artifact",
        "Creature" => "creature",
        "Enchantment" => "enchantment",
        "Land" => "land",
        "Planeswalker" => "planeswalker",
        _ => return None,
    };
    types.next().is_none().then_some(word)
}

/// The word for the permanent a sacrifice bound to `name`, or that the cost of the ability asked for when there is no
/// name; `None` when no single sacrifice of one permanent is meant.
fn the_sacrificed(value: &Value, name: Option<&str>) -> Option<&'static str> {
    fn collect<'a>(value: &'a Value, found: &mut Vec<&'a Map<String, Value>>) {
        match value {
            Value::Array(all) => all.iter().for_each(|each| collect(each, found)),
            Value::Object(map) => {
                found.extend(map.get("Sacrifice").and_then(Value::as_object));
                map.values().for_each(|each| collect(each, found));
            }
            _ => {}
        }
    }
    let mut found = Vec::new();
    match name {
        Some(_) => collect(value, &mut found),
        None => collect(value.get("Activated")?.get("cost")?, &mut found),
    }
    let mut meant = found
        .into_iter()
        .filter(|step| step.get("as").and_then(Value::as_str) == name);
    let one = meant.next()?;
    if meant.next().is_some() || one.contains_key("count") || one.contains_key("who") {
        return None;
    }
    sacrificed_word(one.get("filter")?)
}

/// "Search your library for a creature card with mana value equal to 1 plus the sacrificed creature's mana value".
fn one_plus(value: &Value) -> Vec<String> {
    if times(value, "Search") != 1 {
        return Vec::new();
    }
    let mut plain = value.clone();
    let mut of = None;
    let changed = first_step(&mut plain, "Search", &mut |search| {
        first_step(search, "Compare", &mut |compare| {
            let exact = compare.get("stat") == Some(&json!("ManaValue"))
                && compare.get("op") == Some(&json!("Eq"));
            let Some([stat, one]) = compare
                .pointer("/to/Sum")
                .and_then(Value::as_array)
                .map(Vec::as_slice)
            else {
                return false;
            };
            let named = stat.pointer("/Stat/of").cloned();
            if !exact
                || *one != json!(1)
                || stat.pointer("/Stat/stat") != Some(&json!("ManaValue"))
                || stat
                    .get("Stat")
                    .and_then(Value::as_object)
                    .is_none_or(|stat| stat.len() != 2)
            {
                return false;
            }
            of = named;
            compare["to"] = json!(STAND_IN);
            true
        })
    });
    let Some(of) = of.filter(|_| changed) else {
        return Vec::new();
    };
    let word = if of == json!("Paid") {
        the_sacrificed(value, None)
    } else {
        of.get("Bound")
            .and_then(Value::as_str)
            .and_then(|name| the_sacrificed(value, Some(name)))
    };
    let Some(word) = word else {
        return Vec::new();
    };
    let said = format!("with mana value {STAND_IN}");
    let meant = format!("with mana value equal to 1 plus the sacrificed {word}'s mana value");
    wordings(&plain)
        .iter()
        .filter(|text| text.matches(&said).count() == 1)
        .map(|text| text.swap_once(&said, &meant))
        .collect()
}

/// "Target player mills half their library, rounded down.": the player mills half of what is in their own library.
fn half_a_library(value: &Value) -> Vec<String> {
    if times(value, "Mill") != 1 {
        return Vec::new();
    }
    let mut plain = value.clone();
    let mut up = None;
    first_step(&mut plain, "Mill", &mut |mill| {
        let who = mill.get("who").cloned().unwrap_or(json!("You"));
        // Half of the libraries of several players together is not half of each.
        let one = who == json!("You")
            || who == json!("Defending")
            || who == json!("Triggering")
            || who == json!("TriggeringPlayer")
            || who == json!({"Target": 0});
        let library = json!([{"In": "Library"}, {"OwnedBy": who}]);
        if !one || mill.pointer("/count/Half/of/Count") != Some(&library) {
            return false;
        }
        up = mill.pointer("/count/Half/up").and_then(Value::as_bool);
        mill["count"] = json!(STAND_IN);
        up.is_some()
    });
    let Some(up) = up else {
        return Vec::new();
    };
    let rounded = if up { "up" } else { "down" };
    let mut found = Vec::new();
    for text in wordings(&plain) {
        for (said, whose) in [("mills seven cards", "their"), ("mill seven cards", "your")] {
            if text.matches(said).count() == 1 {
                let verb = said.split(' ').next().unwrap_or_default();
                found.push(text.replacen(
                    said,
                    &format!("{verb} half {whose} library, rounded {rounded}"),
                    1,
                ));
            }
        }
    }
    found
}

/// The step that is said last, a move onto the battlefield as something, made a plain move; what the card is.
fn plain_last(steps: &mut [Value]) -> Option<Vec<Value>> {
    let last = steps.last_mut()?.as_object_mut()?;
    if last.len() != 1 {
        return None;
    }
    if let Some(moved) = last.get_mut("Move").and_then(Value::as_object_mut) {
        let entry = moved
            .get("to")?
            .get("R6502BattlefieldAs")?
            .as_object()?
            .clone();
        let mut plain = Map::new();
        let mut down = false;
        for (key, held) in &entry {
            match key.as_str() {
                "becomes" => {}
                "face_down" => down = true,
                "r110_counters" => {
                    plain.insert("counters".to_owned(), held.clone());
                }
                "under" | "tapped" => {
                    plain.insert(key.clone(), held.clone());
                }
                _ => return None,
            }
        }
        if down && plain.keys().any(|key| key != "under") {
            return None;
        }
        let to = if down {
            "BattlefieldFaceDown"
        } else {
            "Battlefield"
        };
        moved.insert("to".to_owned(), json!({to: plain}));
        moved.remove("as");
        return entry
            .get("becomes")?
            .as_array()
            .filter(|all| !all.is_empty())
            .cloned();
    }
    let (kind, inner) = last.iter_mut().next()?;
    let inner = inner.as_object_mut()?;
    let steps = match kind.as_str() {
        "May" | "Reflexive" | "DelayedTrigger" => "effects",
        "Pay" if !inner.contains_key("unpaid") => "paid",
        "If" if !inner.contains_key("otherwise") => "then",
        _ => return None,
    };
    plain_last(inner.get_mut(steps)?.as_array_mut()?)
}

/// What the changes make of a permanent, in the order the prints say it.
#[derive(Default)]
struct Is {
    size: Option<String>,
    set_colors: Vec<String>,
    colors: Vec<String>,
    subtypes: Vec<String>,
    types: Vec<String>,
    keywords: Vec<String>,
}

/// The words of a list ("flying and haste").
fn listed(words: &[String]) -> String {
    match words {
        [] => String::new(),
        [one] => one.clone(),
        [one, two] => format!("{one} and {two}"),
        [all @ .., last] => format!("{}, and {last}", all.join(", ")),
    }
}

/// The word with its article.
fn with_article(words: &str) -> String {
    let vowel = words.starts_with(['a', 'e', 'i', 'o', 'u', 'A', 'E', 'I', 'O', 'U']);
    format!("{} {words}", if vowel { "an" } else { "a" })
}

/// The phrase in the plural; a noun with another plural ("Elves") is not worded.
fn plural(words: &str) -> String {
    match words.strip_suffix('y') {
        Some(stem) if !stem.ends_with(['a', 'e', 'o', 'u']) => format!("{stem}ies"),
        _ => format!("{words}s"),
    }
}

/// The changes as words; `None` when one of them is no part of such a sentence.
fn read_is(becomes: &[Value]) -> Option<Is> {
    let mut is = Is::default();
    let lower = |value: &Value| value.as_str().map(str::to_lowercase);
    for change in becomes {
        let (kind, held) = change
            .as_object()
            .filter(|map| map.len() == 1)?
            .iter()
            .next()?;
        match kind.as_str() {
            "SetPT" => {
                let (power, toughness) = (
                    held.get("power")?.as_i64()?,
                    held.get("toughness")?.as_i64()?,
                );
                is.size = Some(format!("{power}/{toughness}"));
            }
            "AddColors" => {
                for color in held.as_array()? {
                    is.colors.push(lower(color)?);
                }
            }
            "SetColors" => {
                for color in held.as_array()? {
                    is.set_colors.push(lower(color)?);
                }
            }
            "AddSubtype" => is.subtypes.push(held.as_str()?.to_owned()),
            "AddType" => is.types.push(lower(held)?),
            "AddKeyword" => is.keywords.push(lower(held)?),
            _ => return None,
        }
    }
    Some(is)
}

/// The sentences that say what the card is as it enters.
fn is_sentences(becomes: &[Value]) -> Vec<String> {
    let mut found = Vec::new();
    // "It's an artifact.", "It's a Spirit Detective.": it is nothing else.
    if let [only] = becomes {
        let kinds = |key: &str| -> Option<Vec<&str>> {
            let all = only.get(key)?.as_array()?;
            all.iter().map(Value::as_str).collect()
        };
        if let Some([kind]) = kinds("SetTypes").as_deref() {
            let kind = kind.to_lowercase();
            found.push(format!("It's {}.", with_article(&kind)));
            found.push(format!("They're {}.", plural(&kind)));
        }
        if let Some(kinds) = kinds("SetCreatureTypes") {
            found.push(format!("It's {}.", with_article(&kinds.join(" "))));
        }
    }
    let Some(is) = read_is(becomes) else {
        return found;
    };
    let mut words: Vec<String> = is.size.iter().cloned().collect();
    if !is.colors.is_empty() {
        words.push(listed(&is.colors));
    }
    words.extend(is.subtypes.iter().cloned());
    words.extend(is.types.iter().cloned());
    if is.subtypes.is_empty() && is.types.is_empty() {
        return found;
    }
    let with = if is.keywords.is_empty() {
        String::new()
    } else {
        format!(" with {}", listed(&is.keywords))
    };
    let mut others = vec!["types"];
    if !is.colors.is_empty() {
        others = vec!["colors and types"];
    } else if is.types.is_empty() {
        others.push("creature types");
    }
    let one = with_article(&words.join(" "));
    let many = plural(&words.join(" "));
    for other in others {
        let its = format!("{with} in addition to its other {other}.");
        if is.set_colors.is_empty() {
            for subject in [
                "It's",
                "That creature is",
                "That permanent is",
                "Each of them is",
            ] {
                found.push(format!("{subject} {one}{its}"));
            }
            if is.size.is_none() {
                found.push(format!(
                    "They're {many}{with} in addition to their other {other}."
                ));
            }
        } else if is.colors.is_empty() {
            let colors = listed(&is.set_colors);
            found.push(format!("That creature is {colors} and is {one}{its}"));
            found.push(format!("It's {colors} and is {one}{its}"));
        }
    }
    found
}

/// The move said plainly and then, in a sentence of its own, what the card is as it enters.
fn enters_as(value: &Value) -> Vec<String> {
    if times(value, "R6502BattlefieldAs") != 1 {
        return Vec::new();
    }
    let mut plain = value.clone();
    let holder = if inner_mut(&mut plain).is_some() {
        inner_mut(&mut plain)
    } else {
        plain.get_mut("Loyalty")
    };
    let Some(inner) = holder.and_then(Value::as_object_mut) else {
        return Vec::new();
    };
    let mut tail = String::new();
    let sorcery = json!("Sorcery");
    if inner.get("timing") == Some(&sorcery) {
        inner.remove("timing");
        tail.push_str(" Activate only as a sorcery.");
    }
    let Some(steps) = inner.get_mut("effects").and_then(Value::as_array_mut) else {
        return Vec::new();
    };
    if steps.len() > 1 && steps.last() == Some(&json!({"Exile": {"what": "This"}})) {
        steps.pop();
        tail.insert_str(0, " Exile ~.");
    }
    let Some(becomes) = plain_last(steps) else {
        return Vec::new();
    };
    let sentences = is_sentences(&becomes);
    if sentences.is_empty() {
        return Vec::new();
    }
    let texts = wordings(&plain);
    let mut found = Vec::new();
    for text in texts.iter().filter(|text| text.ends_with('.')) {
        found.extend(
            sentences
                .iter()
                .map(|sentence| format!("{text} {sentence}{tail}")),
        );
    }
    found
}

/// Every zone a card may be in: "that many cards" counts the discarded cards wherever they went.
fn any_zone() -> Value {
    let zones = [
        "Battlefield",
        "Hand",
        "Library",
        "Graveyard",
        "Exile",
        "Stack",
    ];
    json!({"AnyOf": zones.map(|zone| json!({"In": zone}))})
}

/// "Discard all the cards in your hand, then draw that many cards plus one.": what is drawn counts what was discarded.
fn hand_traded_in(value: &Value) -> Vec<String> {
    let mut plain = value.clone();
    let holder = if inner_mut(&mut plain).is_some() {
        inner_mut(&mut plain)
    } else {
        plain.get_mut("Loyalty")
    };
    let Some(steps) = holder
        .and_then(|inner| inner.get_mut("effects"))
        .and_then(Value::as_array_mut)
    else {
        return Vec::new();
    };
    let hand = json!([{"In": "Hand"}, {"OwnedBy": "You"}]);
    let Some(at) = steps
        .iter()
        .position(|step| step.pointer("/Discard/count/Count") == Some(&hand))
    else {
        return Vec::new();
    };
    let Some(name) = steps[at].pointer("/Discard/as").cloned() else {
        return Vec::new();
    };
    if steps[at] != json!({"Discard": {"count": {"Count": hand}, "as": name}}) {
        return Vec::new();
    }
    let many = json!({"Count": [{"Is": {"Bound": name}}, any_zone()]});
    let drawn = steps.get(at + 1);
    let more = if drawn == Some(&json!({"Draw": {"count": many}})) {
        ""
    } else if drawn == Some(&json!({"Draw": {"count": {"Sum": [many, 1]}}})) {
        " plus one"
    } else {
        return Vec::new();
    };
    steps.remove(at);
    steps[at] = json!({"Draw": {"count": STAND_IN}});
    // A later step that names the discarded cards has nothing to name in the plain ability.
    if times(&plain, "Bound") != times(value, "Bound") - 1
        || plain.to_string().contains(&name.to_string())
    {
        return Vec::new();
    }
    let mut found = Vec::new();
    for text in wordings(&plain) {
        for (said, meant) in [
            ("Draw seven cards", "Discard"),
            ("draw seven cards", "discard"),
        ] {
            if text.matches("raw seven cards").count() == 1 && text.contains(said) {
                let traded =
                    format!("{meant} all the cards in your hand, then draw that many cards{more}");
                found.push(text.replacen(said, &traded, 1));
            }
        }
    }
    found
}

/// "Search target opponent's library for a creature card and put that card onto the battlefield under your control. Then
/// that player shuffles."
fn stolen(value: &Value) -> Vec<String> {
    let Some(spell) = value.get("Spell").and_then(Value::as_object) else {
        return Vec::new();
    };
    let Some(filter) = spell
        .get("effects")
        .and_then(|steps| steps.pointer("/0/Search/filter"))
    else {
        return Vec::new();
    };
    let whole = json!({
        "targets": [{"what": "Opponent"}],
        "effects": [
            {"Search": {"of": {"Target": 0}, "filter": filter, "as": "found"}},
            {"Move": {"what": {"Bound": "found"}, "to": {"Battlefield": {"under": "You"}}}},
            {"Shuffle": {"who": {"Target": 0}}},
        ],
    });
    if json!(spell) != whole {
        return Vec::new();
    }
    let own = json!({"Spell": {"effects": [
        {"Search": {"filter": filter, "as": "found"}},
        {"Move": {"what": {"Bound": "found"}, "to": {"Battlefield": {}}}},
        {"Shuffle": {}},
    ]}});
    let mut found = Vec::new();
    for text in wordings(&own) {
        let card = text
            .strip_prefix("Search your library for ")
            .and_then(|rest| {
                rest.strip_suffix(", put that card onto the battlefield, then shuffle.")
            });
        if let Some(card) = card {
            found.push(format!(
                "Search target opponent's library for {card} and put that card onto the battlefield under your control. Then that player shuffles."
            ));
        }
    }
    found
}

/// The group a selector names, in the plural ("lands you control"), from the wording of a rule about all of it.
fn group(selector: &Value) -> Vec<String> {
    let rule = json!({"Static": {
        "affected": {"Each": selector},
        "mods": [{"AddKeyword": "Vigilance"}],
    }});
    let mut found = Vec::new();
    for text in wordings(&rule) {
        let Some(all) = text.strip_suffix(" have vigilance.") else {
            continue;
        };
        let all = all.strip_prefix("All ").unwrap_or(all);
        // A creature type or an artifact type keeps its capital.
        let named = times(selector, "Subtype") > 0;
        let all = if named {
            all.to_owned()
        } else {
            super::twin_json::lowered(all)
        };
        if !found.contains(&all) {
            found.push(all);
        }
    }
    found
}

/// "Activated abilities of lands you control cost {1} less to activate." with "This effect can't reduce the mana in that
/// cost to less than one mana.", and "Spells you cast from your graveyard cost {2} less to cast."
fn cheaper(value: &Value) -> Vec<String> {
    let Some(modifier) = value.get("CostModifier").and_then(Value::as_object) else {
        return Vec::new();
    };
    let (Some(applies), Some(mana)) = (
        modifier.get("applies_to"),
        modifier.get("mana").and_then(Value::as_str),
    ) else {
        return Vec::new();
    };
    if modifier.get("change") != Some(&json!("Reduce")) {
        return Vec::new();
    }
    let yours = json!([
        "Spell",
        {"WasCast": {"from": "Graveyard"}},
        {"OwnedBy": "You"},
        {"ControlledBy": "You"},
    ]);
    if *applies == yours && modifier.len() == 3 {
        return vec![format!(
            "Spells you cast from your graveyard cost {mana} less to cast."
        )];
    }
    let floor = match modifier.get("least") {
        None => "",
        Some(least) if *least == json!(1) => {
            " This effect can't reduce the mana in that cost to less than one mana."
        }
        Some(_) => return Vec::new(),
    };
    let known = 4 + usize::from(!floor.is_empty());
    if modifier.get("activating") != Some(&json!("Every")) || modifier.len() != known {
        return Vec::new();
    }
    group(applies)
        .iter()
        .map(|all| format!("Activated abilities of {all} cost {mana} less to activate.{floor}"))
        .collect()
}

/// What a copy is instead ("a 4/4 black Zombie") or as well ("a Nightmare in addition to its other types").
fn except_words(except: &[Value]) -> Option<String> {
    let only = |key: &str| {
        let mut all = except.iter().filter_map(|change| change.get(key));
        let one = all.next();
        all.next().is_none().then_some(one)
    };
    let words = |held: Option<&Value>| -> Option<Vec<String>> {
        match held {
            None => Some(Vec::new()),
            Some(Value::String(word)) => Some(vec![word.clone()]),
            Some(held) => held
                .as_array()?
                .iter()
                .map(|word| word.as_str().map(str::to_owned))
                .collect(),
        }
    };
    let (size, colors, kinds) = (
        only("SetPT")?,
        only("SetColors")?,
        only("SetCreatureTypes")?,
    );
    let (kind, more) = (only("AddSubtype")?, only("AddType")?);
    let known = [size, colors, kinds, kind, more].iter().flatten().count();
    if known != except.len()
        || (kinds.is_some() == kind.is_some())
        || (kinds.is_some() && more.is_some())
    {
        return None;
    }
    let mut said = Vec::new();
    if let Some(size) = size {
        let (power, toughness) = (
            size.get("power")?.as_i64()?,
            size.get("toughness")?.as_i64()?,
        );
        said.push(format!("{power}/{toughness}"));
    }
    let colors: Vec<String> = words(colors)?
        .iter()
        .map(|word| word.to_lowercase())
        .collect();
    if !colors.is_empty() {
        said.push(listed(&colors));
    }
    said.extend(words(kinds)?);
    said.extend(words(kind)?);
    said.extend(words(more)?.iter().map(|word| word.to_lowercase()));
    let what = with_article(&said.join(" "));
    Some(match kind {
        Some(_) => format!("{what} in addition to its other types"),
        None => what,
    })
}

/// The sentences for the step at `at`, a token that copies the card the step before exiled or the card of the event.
fn copy_sentences(steps: &[Value], at: usize) -> Option<Vec<String>> {
    let made = steps[at]
        .as_object()
        .filter(|step| step.len() == 1)?
        .get("CreateToken")?;
    let copy = made
        .pointer("/token/CopyOf")?
        .as_object()
        .filter(|copy| copy.len() == 2)?;
    let what = except_words(copy.get("except")?.as_array()?)?;
    let set = |key: &str| made.get(key) == Some(&json!(true));
    let entry = match (set("tapped"), set("attacking")) {
        (false, false) => "",
        (true, false) => "tapped ",
        (true, true) => "tapped and attacking ",
        (false, true) => return None,
    };
    let known = 1 + usize::from(set("tapped")) + usize::from(set("attacking"));
    if made.as_object()?.len() != known {
        return None;
    }
    let of = copy.get("of")?;
    let before = at.checked_sub(1).and_then(|before| steps.get(before));
    let exiled = before
        .and_then(|step| step.get("Exile"))
        .is_some_and(|exile| {
            // One card: a sentence about several says so.
            exile.get("what") == Some(&json!({"Target": 0}))
                && exile
                    .get("as")
                    .is_some_and(|name| *of == json!({"Bound": name}))
        });
    if !exiled && *of != json!("Triggering") {
        return None;
    }
    Some(
        ["that card", "it"]
            .iter()
            .map(|card| {
                format!("create a {entry}token that's a copy of {card}, except it's {what}")
            })
            .collect(),
    )
}

/// Replaces the first token of the shape by a plain draw; the sentences of the token.
fn copy_step(value: &mut Value) -> Option<Vec<String>> {
    match value {
        Value::Array(steps) => {
            for at in 0..steps.len() {
                if let Some(said) = copy_sentences(steps, at) {
                    steps[at] = json!({"Draw": {}});
                    return Some(said);
                }
            }
            steps.iter_mut().find_map(copy_step)
        }
        Value::Object(map) => map.values_mut().find_map(copy_step),
        _ => None,
    }
}

/// "Exile target creature card from a graveyard. Create a token that's a copy of it, except it's a 4/4 black Zombie."
fn copies_as(value: &Value) -> Vec<String> {
    // More than one card exiled needs a sentence for each of them.
    let several = value
        .pointer("/Spell/targets/0/bounds")
        .or_else(|| value.pointer("/Activated/targets/0/bounds"))
        .or_else(|| value.pointer("/Triggered/targets/0/bounds"))
        .and_then(|bounds| bounds.get("max"))
        .is_some_and(|max| *max != json!(1));
    if several || times(value, "CopyOf") != 1 || times(value, "Draw") != 0 {
        return Vec::new();
    }
    let mut plain = value.clone();
    let Some(said) = copy_step(&mut plain) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for text in wordings(&plain) {
        if text.matches("raw a card").count() != 1 {
            continue;
        }
        for sentence in &said {
            found.push(if text.contains("Draw a card") {
                text.swap_once("Draw a card", &super::super::capitalize(sentence))
            } else {
                text.swap_once("draw a card", sentence)
            });
        }
    }
    found
}

/// "Equipped creature gets +1/+1, has \"...,\" and is a Rogue in addition to its other types.", "Artifacts you control are
/// Foods in addition to their other types and have \"...\"": the size first, then what they have and are in either order.
fn attached_is(value: &Value) -> Vec<String> {
    let Some(rule) = value.get("Static").and_then(Value::as_object) else {
        return Vec::new();
    };
    let (Some(affected), Some(mods)) = (
        rule.get("affected"),
        rule.get("mods").and_then(Value::as_array),
    ) else {
        return Vec::new();
    };
    let named = *affected == json!("Attached") || affected.get("Each").is_some();
    if !named || rule.len() != 2 {
        return Vec::new();
    }
    made_wordings(affected, mods).unwrap_or_default()
}

/// What changes of a creature or a group, and the ability it is given.
#[derive(Default)]
struct Made {
    size: Option<(bool, i64, i64)>,
    granted: Option<Value>,
    keywords: Vec<String>,
    colors: Vec<String>,
    subtypes: Vec<String>,
    types: Vec<String>,
}

/// The changes read; `None` when one of them is no part of such a sentence.
fn read_made(mods: &[Value]) -> Option<Made> {
    let mut made = Made::default();
    for change in mods {
        let (kind, held) = change
            .as_object()
            .filter(|map| map.len() == 1)?
            .iter()
            .next()?;
        match kind.as_str() {
            "ModifyPT" | "SetPT" if made.size.is_none() => {
                let (power, toughness) = (
                    held.get("power")?.as_i64()?,
                    held.get("toughness")?.as_i64()?,
                );
                made.size = Some((kind == "SetPT", power, toughness));
            }
            "AddKeyword" => made.keywords.push(held.as_str()?.to_lowercase()),
            "AddColors" if made.colors.is_empty() => {
                for color in held.as_array()? {
                    made.colors.push(color.as_str()?.to_lowercase());
                }
            }
            "AddSubtype" => made.subtypes.push(held.as_str()?.to_owned()),
            // Lands with a land type have their own writer, which asks for a land type.
            "AddType" if held != "Land" => made.types.push(held.as_str()?.to_lowercase()),
            "GrantAbility" if made.granted.is_none() => made.granted = Some(held.clone()),
            _ => return None,
        }
    }
    (!made.subtypes.is_empty() || !made.types.is_empty()).then_some(made)
}

/// What the changes say of one ("is a Rogue in addition to its other types") or of `many`.
fn is_part(made: &Made, many: bool, others: &str) -> String {
    let mut said = Vec::new();
    if !made.colors.is_empty() {
        said.push(listed(&made.colors));
    }
    said.extend(made.subtypes.iter().cloned());
    said.extend(made.types.iter().cloned());
    let what = said.join(" ");
    if many {
        format!("are {} in addition to their other {others}", plural(&what))
    } else {
        format!(
            "is {} in addition to its other {others}",
            with_article(&what)
        )
    }
}

/// The wordings of what the creature or the group gets, has and is.
fn made_wordings(affected: &Value, mods: &[Value]) -> Option<Vec<String>> {
    let made = read_made(mods)?;
    let others: &[&str] = if !made.colors.is_empty() {
        &["colors and types"]
    } else if made.types.is_empty() {
        &["types", "creature types"]
    } else {
        &["types"]
    };
    let quotes = match &made.granted {
        Some(ability) => wordings(ability),
        None => vec![String::new()],
    };
    let plain = json!({"Static": {"affected": affected, "mods": [{"AddKeyword": "Vigilance"}]}});
    let mut found = Vec::new();
    for subject in wordings(&plain) {
        let one = subject.strip_suffix(" has vigilance.");
        let Some(subject) = one.or_else(|| subject.strip_suffix(" have vigilance.")) else {
            continue;
        };
        let many = one.is_none();
        let have = if many { "have" } else { "has" };
        let size = made
            .size
            .map(|(base, power, toughness)| match (base, many) {
                (true, _) => format!("{have} base power and toughness {power}/{toughness}"),
                (false, true) => format!("get {power:+}/{toughness:+}"),
                (false, false) => format!("gets {power:+}/{toughness:+}"),
            });
        for quote in &quotes {
            let mut has = made.keywords.clone();
            if !quote.is_empty() {
                has.push(format!("\"{quote}\""));
            }
            let has = (!has.is_empty()).then(|| format!("{have} {}", listed(&has)));
            for other in others {
                let is = is_part(&made, many, other);
                for is_last in [true, false] {
                    let mut parts: Vec<&str> = size.as_deref().into_iter().collect();
                    let rest = [has.as_deref(), Some(is.as_str())];
                    if is_last {
                        parts.extend(rest.into_iter().flatten());
                    } else {
                        parts.extend(rest.into_iter().rev().flatten());
                    }
                    found.push(sentence_of(subject, &parts));
                }
            }
        }
    }
    Some(found)
}

/// The parts joined as a sentence: a quotation gives its period to the sentence, or its place to the comma after it.
fn sentence_of(subject: &str, parts: &[&str]) -> String {
    let mut text = format!("{subject} ");
    for (at, part) in parts.iter().enumerate() {
        let last = at + 1 == parts.len();
        if at > 0 && last {
            text.push_str(" and ");
        }
        let stop = match (last, parts.len()) {
            (true, _) => ".",
            (false, 2) => "",
            (false, _) => ",",
        };
        match part.strip_suffix(".\"") {
            Some(words) => text.extend([words, stop, "\""]),
            None => text.extend([part, stop]),
        }
        if !last && at + 2 < parts.len() {
            text.push(' ');
        }
    }
    text
}
