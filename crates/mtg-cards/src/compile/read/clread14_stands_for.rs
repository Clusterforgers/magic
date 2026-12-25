//! An amount or a step worded through a plain one that stands for it, as `clread11_stands_for` words the steps on targets.
//!
//! - Mana of one kind spent on the spell itself stands as a count of artifacts: "scry X, where X is the amount of {S}
//!   spent to cast this spell", "you gain 1 life for each {S} spent to cast this spell" (CR 107.4h, 601.2h).
//! - Counters distributed among a group no target names stand as as many counters on each of the group: "distribute three
//!   +1/+1 counters among any number of creatures you control".
//! - A name an object must have stands as the keyword flying: "each other creature you control named ~", "sacrifice six
//!   creatures named ~", "for each card named ~ in each graveyard", "a creature not named ~", "if you control creatures named
//!   A and B" (CR 201.2).
//! - "Instead" belongs to the step before "Activate only once each turn", whichever sentence the writers end with it.
//! - Creatures that attack the opponents and their planeswalkers stand as attacking creatures: "creatures attacking your
//!   opponents and/or planeswalkers they control get +2/+0", never said of every attacking creature.

use crate::seek::Seek as _;
use serde_json::{Value, json};

use super::selectors::{Form, phrase_text};
use crate::ability::Ability;
use crate::refs::Selector;
use crate::value::Amount;

/// The words of the count that stands for the mana spent: as an amount, and after "for each".
const COUNTED: (&str, &str) = (
    "the number of artifacts you control",
    "artifact you control",
);

/// Adds the wordings of an ability with such an amount or step.
pub(super) fn clread14_wordings(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    for text in made(ability, written, texts) {
        if !texts.contains(&text) {
            texts.push(text);
        }
    }
}

/// Whether every wording of the ability comes from these stand-ins: one that is not the printed text says that no writer
/// words the ability, not that the ability is another one.
pub fn clread14_alone(ability: &Ability) -> bool {
    let texts = super::written_variants(ability);
    if texts.is_empty() || matches!(ability, Ability::Keyword(_)) {
        return false;
    }
    let made = made(ability, super::written_variants, &[]);
    texts.iter().all(|text| made.contains(text))
}

/// The wordings with a stand-in, and those of `texts` with "instead" in its other place.
fn made(ability: &Ability, written: fn(&Ability) -> Vec<String>, texts: &[String]) -> Vec<String> {
    let Ok(value) = serde_json::to_value(ability) else {
        return Vec::new();
    };
    let whole = value.to_string();
    let made = if whole.matches("\"R6702Distribute\"").count() == 1 {
        distributed(&value, written)
    } else if matches!(ability, Ability::Spell { .. }) && whole.contains("\"ManaSpent\":{") {
        spent(&value, written)
    } else if whole.contains("{\"AttackingPlayerOrPlaneswalker\":\"Opponents\"}") {
        attacking(&value, written)
    } else if whole.contains("{\"Named\":") {
        named(&value, written)
    } else {
        None
    };
    let mut made = made.unwrap_or_default();
    made.extend(texts.iter().filter_map(|text| instead_first(text)));
    if whole.contains("{\"Instead\":{\"base\"") {
        made.extend(texts.iter().filter_map(|text| instead_leads(text)));
    }
    let moved: Vec<String> = made.iter().filter_map(|text| instead_first(text)).collect();
    made.extend(moved);
    made
}

/// "..., put two counters on ~. Activate only once each turn instead." with "instead" at the end of its own sentence.
fn instead_first(text: &str) -> Option<String> {
    let (steps, limit) = text
        .strip_suffix(" instead.")?
        .rsplit_once(". Activate only ")?;
    (steps.contains("If you ") && !steps.contains("instead"))
        .then(|| format!("{steps} instead. Activate only {limit}."))
}

/// "Add {C}. If ~ has a luck counter on it, add one mana of any color instead." with "instead" before the step.
fn instead_leads(text: &str) -> Option<String> {
    let (before, last) = text.strip_suffix(" instead.")?.rsplit_once(". If ")?;
    let (condition, step) = last.rsplit_once(", add ")?;
    Some(format!("{before}. If {condition}, instead add {step}."))
}

/// The symbol of the mana an amount counts among what was spent on the spell itself: {S}, or one color or {C}.
fn symbol(amount: &Value) -> Option<&'static str> {
    if amount.as_object()?.len() != 1 {
        return None;
    }
    let spent = amount.get("ManaSpent")?;
    if *spent == json!({ "of": null, "from": { "supertypes": ["Snow"] } }) {
        return Some("{S}");
    }
    if spent.as_object()?.len() != 1 {
        return None;
    }
    Some(match spent.get("of")?.as_str()? {
        "White" => "{W}",
        "Blue" => "{U}",
        "Black" => "{B}",
        "Red" => "{R}",
        "Green" => "{G}",
        "Colorless" => "{C}",
        _ => return None,
    })
}

/// The wordings of a spell that counts such mana once: those of the same spell counting artifacts, in the words of the
/// mana.
fn spent(value: &Value, written: fn(&Ability) -> Vec<String>) -> Option<Vec<String>> {
    let count = json!({ "Count": [{ "Type": "Artifact" }, { "ControlledBy": "You" }] });
    if contains(value, &count) {
        return None;
    }
    let mut plain = value.clone();
    let mut found = Vec::new();
    replace(&mut plain, &mut |inner| {
        let symbol = symbol(inner)?;
        found.push(symbol);
        Some(count.clone())
    });
    let [symbol] = found.as_slice() else {
        return None;
    };
    let plain: Ability = serde_json::from_value(plain).ok()?;
    let said = |text: String| {
        let number = text.matches(COUNTED.0).count();
        let each = text.matches(&format!("for each {}", COUNTED.1)).count();
        let words = match (number, each) {
            (1, 0) => (
                COUNTED.0.to_owned(),
                format!("the amount of {symbol} spent to cast this spell"),
            ),
            (0, 1) => (
                COUNTED.1.to_owned(),
                format!("{symbol} spent to cast this spell"),
            ),
            _ => return None,
        };
        let text = text.swap_once(&words.0, &words.1);
        // Another step that names artifacts could have taken the words of the count.
        (!text.contains(COUNTED.1)).then_some(text)
    };
    Some(written(&plain).into_iter().filter_map(said).collect())
}

/// The wordings of an ability on the creatures that attack the opponents: those of the same ability on every attacking
/// creature.
fn attacking(value: &Value, written: fn(&Ability) -> Vec<String>) -> Option<Vec<String>> {
    let every = json!("Attacking");
    if contains(value, &every) {
        return None;
    }
    let of_opponents = json!({ "AttackingPlayerOrPlaneswalker": "Opponents" });
    let mut plain = value.clone();
    replace(&mut plain, &mut |inner| {
        (*inner == of_opponents).then(|| every.clone())
    });
    let plain: Ability = serde_json::from_value(plain).ok()?;
    let said = |text: String| {
        let (before, after) = text.cut_once("ttacking creatures ")?;
        let (head, first) = match before.strip_suffix('A') {
            Some(head) => (head, "Creatures"),
            None => (before.strip_suffix('a')?, "creatures"),
        };
        let all = head.strip_suffix("ll ").is_none() && !after.contains("ttacking creature");
        all.then(|| {
            format!(
                "{head}{first} attacking your opponents and/or planeswalkers they control {after}"
            )
        })
    };
    Some(written(&plain).into_iter().filter_map(said).collect())
}

/// The wordings of an ability that asks objects for one name, or a condition for a permanent of each of two names: those
/// of the same ability asking for flying.
fn named(value: &Value, written: fn(&Ability) -> Vec<String>) -> Option<Vec<String>> {
    if value.to_string().contains("Flying") {
        return None;
    }
    let mut plain = value.clone();
    let mut pairs = Vec::new();
    replace(&mut plain, &mut |inner| {
        let (one, words) = one_of_each(inner)?;
        pairs.push(words);
        Some(one)
    });
    if let [(one, both)] = pairs.as_slice() {
        // A third name would take the words of the pair.
        if plain.to_string().contains("{\"Named\":") {
            return None;
        }
        let plain: Ability = serde_json::from_value(plain).ok()?;
        let said = |text: String| {
            let said = text.replacen(one, both, 1);
            (said != text && !said.contains("flying")).then_some(said)
        };
        return Some(written(&plain).into_iter().filter_map(said).collect());
    }
    if !pairs.is_empty() {
        return None;
    }
    let mut names: Vec<String> = Vec::new();
    replace(&mut plain, &mut |inner| {
        let name = inner.as_object().filter(|only| only.len() == 1)?;
        let name = name.get("Named")?.as_str()?;
        if !names.iter().any(|known| known == name) {
            names.push(name.to_owned());
        }
        Some(json!({ "HasKeyword": "Flying" }))
    });
    let [name] = names.as_slice() else {
        return None;
    };
    let said = |text: String| {
        let said = text
            .swap_all(" with flying", &format!(" named {name}"))
            .swap_all(" without flying", &format!(" not named {name}"));
        (said != text && !said.to_lowercase().contains("flying")).then_some(said)
    };
    let ability: Ability = serde_json::from_value(plain.clone()).ok()?;
    let mut texts: Vec<String> = written(&ability).into_iter().filter_map(said).collect();
    if let Some(yours) = in_your_graveyard(plain) {
        // Cards of no one's graveyard in particular: "for each card named ~ in each graveyard".
        let every = |text: String| {
            let text = said(text)?;
            (text.matches(" in your graveyard").count() == 1)
                .then(|| text.swap_once(" in your graveyard", " in each graveyard"))
        };
        texts.extend(written(&yours).into_iter().filter_map(every));
    }
    Some(texts)
}

/// The ability with the cards it counts in any graveyard counted in yours, when it names no one's cards or permanents.
fn in_your_graveyard(mut value: Value) -> Option<Ability> {
    let text = value.to_string();
    if ["\"OwnedBy\"", "\"ControlledBy\"", "\"Move\""]
        .iter()
        .any(|owner| text.contains(owner))
    {
        return None;
    }
    let mut narrowed = false;
    replace(&mut value, &mut |inner| {
        let mut list = inner.as_array()?.clone();
        let place = list
            .iter()
            .position(|pred| *pred == json!({ "In": "Graveyard" }))?;
        list.insert(place, json!({ "OwnedBy": "You" }));
        narrowed = true;
        Some(Value::Array(list))
    });
    narrowed.then(|| serde_json::from_value(value).ok())?
}

/// A condition that asks for a permanent of yours of each of two names, as the condition that asks for one with flying,
/// and the words of both: "a creature with flying", "creatures named A and B".
fn one_of_each(condition: &Value) -> Option<(Value, (String, String))> {
    let [first, second] = condition.get("All")?.as_array()?.as_slice() else {
        return None;
    };
    let (kind, a) = one_named(first)?;
    let (other, b) = one_named(second)?;
    if kind != other || a == b {
        return None;
    }
    let mut with_flying = kind.clone();
    with_flying.push(json!({ "HasKeyword": "Flying" }));
    let one: Selector = serde_json::from_value(Value::Array(with_flying.clone())).ok()?;
    let one = phrase_text(&one, Form::Subject)?;
    with_flying.insert(1, json!({ "ControlledBy": "You" }));
    let many: Selector = serde_json::from_value(Value::Array(kind)).ok()?;
    let many = phrase_text(&many, Form::Targets)?;
    let article = if one.starts_with(['a', 'e', 'i', 'o', 'u']) {
        "an"
    } else {
        "a"
    };
    Some((
        json!({ "Compare": { "left": { "Count": with_flying }, "op": "Ge", "right": 1 } }),
        (
            format!("you control {article} {one}"),
            format!("you control {many} named {a} and {b}"),
        ),
    ))
}

/// The kind of permanent and the name of a condition that asks whether you control one of that name.
fn one_named(condition: &Value) -> Option<(Vec<Value>, String)> {
    let mut kind = condition
        .pointer("/Compare/left/Count")?
        .as_array()?
        .clone();
    if *condition != json!({ "Compare": { "left": { "Count": kind }, "op": "Ge", "right": 1 } }) {
        return None;
    }
    let at = kind.iter().position(|pred| pred.get("Named").is_some())?;
    let name = kind.remove(at).get("Named")?.as_str()?.to_owned();
    let yours = kind
        .iter()
        .position(|pred| *pred == json!({ "ControlledBy": "You" }))?;
    kind.remove(yours);
    // The type alone is left.
    (kind.len() == 1 && kind.iter().all(|pred| pred.get("Type").is_some())).then_some((kind, name))
}

/// The wordings of an ability that distributes counters among a group once.
fn distributed(value: &Value, written: fn(&Ability) -> Vec<String>) -> Option<Vec<String>> {
    let mut plain = value.clone();
    let mut found = None;
    replace(&mut plain, &mut |inner| {
        if inner.as_object()?.len() != 1 {
            return None;
        }
        let step = inner.get("R6702Distribute")?.clone();
        let put = json!({ "PutCounters": {
            "on": step.get("among")?, "counter": step.get("counter")?, "count": 3,
        } });
        found = Some(step);
        Some(put)
    });
    let step = found?;
    let group: Selector = serde_json::from_value(step.get("among")?.get("Each")?.clone()).ok()?;
    let one = phrase_text(&group, Form::Each)?;
    let many = phrase_text(&group, Form::Targets)?;
    let plain: Ability = serde_json::from_value(plain).ok()?;
    let mut said = Vec::new();
    for text in written(&plain) {
        let on = format!(" counters on each {one}");
        if text.matches(&on).count() != 1 {
            continue;
        }
        if let Some((before, after)) = text.cut_once(&on) {
            distributing(before, after, &many, step.get("count")?, &mut said);
        }
    }
    Some(said)
}

/// "Put three +1/+1" before the counters of the plain step as "Distribute" so many among the group.
fn distributing(before: &str, after: &str, many: &str, count: &Value, said: &mut Vec<String>) {
    let Some((head, kind)) = before.rsplit_once("ut three ") else {
        return;
    };
    let verb = if head.ends_with('P') {
        "Distribute"
    } else {
        "distribute"
    };
    let Some(head) = head
        .strip_suffix(['P', 'p'])
        .filter(|_| !kind.contains(' '))
    else {
        return;
    };
    let mut among = vec![format!("any number of {many}")];
    // Vehicles beside another type of permanent may be both.
    if many.contains(" and Vehicles") {
        among.push(format!(
            "any number of {}",
            many.swap_once(" and Vehicles", " and/or Vehicles")
        ));
    }
    if let Some(fixed) = count.as_u64() {
        // Each of them gets at least one, so as many as there are counters are any number of them.
        match fixed {
            2 => among.push(format!("one or two {many}")),
            3 => among.push(format!("one, two, or three {many}")),
            _ => {}
        }
        let number = u32::try_from(fixed)
            .ok()
            .filter(|number| *number > 1)
            .and_then(super::amounts::count_word);
        if let Some(number) = number {
            said.extend(among.iter().map(|among| {
                format!("{head}{verb} {number} {kind} counters among {among}{after}")
            }));
        }
        return;
    }
    let number = match symbol(count) {
        Some(symbol) => Some(format!("the amount of {symbol} spent to cast this spell")),
        None => serde_json::from_value::<Amount>(count.clone())
            .ok()
            .and_then(|amount| super::counting_text(&amount)),
    };
    let Some(number) = number else {
        return;
    };
    for among in &among {
        said.push(format!(
            "{head}{verb} X {kind} counters among {among}, where X is {number}{after}"
        ));
        said.push(format!(
            "{head}{verb} a number of {kind} counters equal to {number} among {among}{after}"
        ));
    }
}

/// Whether the value is, or holds, the other.
fn contains(value: &Value, other: &Value) -> bool {
    value == other
        || match value {
            Value::Object(fields) => fields.values().any(|inner| contains(inner, other)),
            Value::Array(list) => list.iter().any(|inner| contains(inner, other)),
            _ => false,
        }
}

/// Puts what `change` makes of each value in its place, outermost first.
fn replace(value: &mut Value, change: &mut dyn FnMut(&Value) -> Option<Value>) {
    if let Some(changed) = change(value) {
        *value = changed;
        return;
    }
    match value {
        Value::Object(fields) => fields.values_mut().for_each(|inner| replace(inner, change)),
        Value::Array(list) => list.iter_mut().for_each(|inner| replace(inner, change)),
        _ => {}
    }
}
