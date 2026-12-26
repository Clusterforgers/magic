//! rk4: a step that chooses a creature type and the steps on what is of it (checker only): "Choose a creature type. Destroy
//! all creatures that aren't of the chosen type.", "When ~ enters, choose a creature type. Draw a card for each creature
//! you control of that type." The steps after the choice are written with a color in the type's place, an adjective of the
//! same nouns, and every noun of that color is said "of the chosen type" or "of that type" instead.

use crate::seek::Seek as _;
use mtg_core::color::Color;
use serde_json::{Value, json};

use super::super::capitalize;
use super::super::written_variants;
use super::standin::with_effects;
use super::twin_json::lowered;
use crate::ability::Ability;
use crate::effect::{Effect, ValueKind};
use crate::refs::Ref;

/// The most wordings taken of the steps after the choice.
const TAKE: usize = 48;

/// The most places the type is named in.
const PLACES: usize = 3;

/// The nouns a color stands before, the longest first.
const NOUNS: [&str; 8] = [
    "creature cards",
    "creature card",
    "creatures",
    "creature",
    "permanents",
    "permanent",
    "cards",
    "card",
];

/// Whose objects they are, after the noun.
const OWNERS: [&str; 3] = [" you control", " they control", " that player controls"];

/// The colors that can stand in, with the words of each.
const COLORS: [(Color, &str); 5] = [
    (Color::Red, "red"),
    (Color::Green, "green"),
    (Color::Blue, "blue"),
    (Color::White, "white"),
    (Color::Black, "black"),
];

/// The JSON with the color in the place of every predicate that names the chosen type.
fn colored(value: &Value, name: &str, color: &Value) -> Value {
    match value {
        Value::Object(map) if map.len() == 1 && map.get("ChosenAs") == Some(&json!(name)) => {
            color.clone()
        }
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(key, inner)| (key.clone(), colored(inner, name, color)))
                .collect(),
        ),
        Value::Array(list) => Value::Array(
            list.iter()
                .map(|inner| colored(inner, name, color))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// The words of a noun of the type, each way the print says them; `not` for one that isn't of it.
fn phrases(noun: &str, owner: &str, not: bool) -> Vec<String> {
    let link = match (not, noun.ends_with('s')) {
        (false, _) => "of",
        (true, true) => "that aren't of",
        (true, false) => "that isn't of",
    };
    let mut found = Vec::new();
    for kind in ["the chosen type", "that type"] {
        for wording in [
            format!("{noun}{owner} {link} {kind}"),
            format!("{noun} {link} {kind}{owner}"),
        ] {
            if !found.contains(&wording) {
                found.push(wording);
            }
        }
    }
    found
}

/// The text with every noun of the color said of the type instead; nothing when the color stands anywhere else.
fn of_the_type(text: &str, color: &str) -> Vec<String> {
    let lower = text.to_lowercase();
    let Some(at) = lower.place_of(&format!("{color} ")) else {
        return if lower.contains(color) {
            Vec::new()
        } else {
            vec![text.to_owned()]
        };
    };
    let (Some(before), Some(after)) = (text.get(..at), text.get(at + color.len() + 1..)) else {
        return Vec::new();
    };
    let lead = before.to_lowercase();
    let not = lead.ends_with("non");
    let before = if not {
        &before[..before.len() - "non".len()]
    } else {
        before
    };
    // "colored" and the like hold the color's letters.
    if before.ends_with(char::is_alphabetic) {
        return Vec::new();
    }
    let Some(noun) = NOUNS.iter().find(|noun| after.starts_with(**noun)) else {
        return Vec::new();
    };
    let rest = &after[noun.len()..];
    let owner = OWNERS
        .iter()
        .find(|owner| rest.starts_with(**owner))
        .copied()
        .unwrap_or_default();
    let opens = before.is_empty() || before.ends_with(". ");
    let mut found = Vec::new();
    for tail in of_the_type(&rest[owner.len()..], color) {
        for phrase in phrases(noun, owner, not) {
            let phrase = if opens { capitalize(&phrase) } else { phrase };
            // "All creatures of that type get -1/-1": the whole group opens the sentence.
            if opens && !not && owner.is_empty() && tail.starts_with(" get ") {
                found.push(format!("{before}All {}{tail}", lowered(&phrase)));
            }
            found.push(format!("{before}{phrase}{tail}"));
        }
    }
    found
}

/// The steps of an ability whose first step chooses a creature type, its name, and the types it can't be.
fn chosen(ability: &Ability) -> Option<(&[Effect], &str, &[String])> {
    let (Ability::Spell { effects, .. }
    | Ability::Triggered { effects, .. }
    | Ability::Activated { effects, .. }) = ability
    else {
        return None;
    };
    let (first, rest) = effects.split_first()?;
    let Effect::ChooseValue {
        who: Ref::You,
        kind,
        bind,
        ..
    } = first
    else {
        return None;
    };
    let except: &[String] = match kind {
        ValueKind::CreatureType => &[],
        ValueKind::CreatureTypeExcept(types) => types,
        _ => return None,
    };
    (!rest.is_empty()).then_some((rest, bind, except))
}

/// Adds the wordings of an ability that chooses a creature type first.
pub(super) fn add(ability: &Ability, texts: &mut Vec<String>) {
    let Some((rest, name, except)) = chosen(ability) else {
        return;
    };
    let mut found = Vec::new();
    if let [but] = except {
        // The same ability with any type to choose, said with the one type it can't be.
        if let Some(any) = any_type(ability) {
            for text in written_variants(&any) {
                if text.matches("hoose a creature type.").count() == 1 {
                    let words = format!("hoose a creature type other than {but}.");
                    found.push(text.swap_once("hoose a creature type.", &words));
                }
            }
        }
    } else if except.is_empty() {
        found = of_steps(ability, rest, name);
    }
    for text in found {
        if !texts.contains(&text) {
            texts.push(text);
        }
    }
}

/// The ability with a choice of any creature type.
fn any_type(ability: &Ability) -> Option<Ability> {
    let mut any = ability.clone();
    let (Ability::Spell { effects, .. }
    | Ability::Triggered { effects, .. }
    | Ability::Activated { effects, .. }) = &mut any
    else {
        return None;
    };
    let Some(Effect::ChooseValue { kind, .. }) = effects.first_mut() else {
        return None;
    };
    *kind = ValueKind::CreatureType;
    Some(any)
}

/// "Choose a creature type." and the steps after it, written alone as a spell's.
fn of_steps(ability: &Ability, rest: &[Effect], name: &str) -> Vec<String> {
    let (Ability::Spell { targets, .. }
    | Ability::Triggered { targets, .. }
    | Ability::Activated { targets, .. }) = ability
    else {
        return Vec::new();
    };
    let Ok(value) = serde_json::to_value(rest) else {
        return Vec::new();
    };
    let json = value.to_string();
    let named = json
        .matches(&json!({ "ChosenAs": name }).to_string())
        .count();
    // What the event binds can't be said without its head, and one choice alone is "the chosen type".
    let other = ["ChooseValue", "Triggering", "Dealer"];
    if named == 0 || named > PLACES || other.iter().any(|word| json.contains(word)) {
        return Vec::new();
    }
    let lower = json.to_lowercase();
    let Some((color, word)) = COLORS.iter().find(|(_, word)| !lower.contains(word)) else {
        return Vec::new();
    };
    let twin = colored(&value, name, &json!({ "Color": color }));
    let Ok(effects) = serde_json::from_value::<Vec<Effect>>(twin) else {
        return Vec::new();
    };
    let body = Ability::Spell {
        targets: targets.clone(),
        effects,
    };
    let bodies: Vec<String> = written_variants(&body)
        .iter()
        .take(TAKE)
        .flat_map(|text| {
            let said = of_the_type(text, word);
            // Each place the rules name the type in is said once.
            let places = text.to_lowercase().matches(word).count();
            if places == 0 { Vec::new() } else { said }
        })
        .collect();
    let heads = with_effects(ability, "choose a creature type");
    let mut found: Vec<String> = heads
        .iter()
        .flat_map(|head| bodies.iter().map(move |body| format!("{head} {body}")))
        .collect();
    // "Destroy all creatures of the creature type of your choice.": a type named once needs no sentence of its own.
    if named == 1 {
        for body in &bodies {
            let whole = body.swap_once(" the chosen type", " the creature type of your choice");
            if whole != *body {
                found.extend(with_effects(ability, lowered(&whole).trim_end_matches('.')));
            }
        }
    }
    found
}
