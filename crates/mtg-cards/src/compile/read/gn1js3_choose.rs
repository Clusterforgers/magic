//! gn1js3: a target chosen before the step that acts on it, as the cards say it when another step comes first or names
//! it again: "Choose target creature. You lose 2 life. Until end of turn, that creature gains ..." and "choose target
//! creature an opponent controls. Tap it, then ... put a stun counter on the chosen creature." The target is chosen as
//! the ability is put on the stack either way (CR 601.2c, 603.3d); the wording only moves where the text names it.

use std::collections::HashSet;

use serde_json::Value;

use super::target_phrases::target_phrases;
use crate::ability::Ability;
use crate::refs::{TargetSpec, Targetable};

/// The most texts the wording is made from.
const GN1JS3_SOURCES: usize = 512;

/// The most words a target's noun phrase has.
const GN1JS3_NOUN_WORDS: usize = 10;

/// The card types a chosen permanent is named by again.
const GN1JS3_KINDS: [&str; 5] = [
    "creature",
    "artifact",
    "enchantment",
    "land",
    "planeswalker",
];

/// How often the effects of the ability name the target, at any depth.
fn gn1js3_target_uses(value: &Value) -> usize {
    match value {
        Value::Object(map) => map
            .iter()
            .map(|(key, inner)| {
                usize::from(key == "Target" && inner == 0) + gn1js3_target_uses(inner)
            })
            .sum(),
        Value::Array(list) => list.iter().map(gn1js3_target_uses).sum(),
        _ => 0,
    }
}

/// Whether the ability chooses one permanent another step acts on first, or that more than one step names.
fn gn1js3_chooses(ability: &Ability) -> Option<&TargetSpec> {
    let [spec] = ability.targets() else {
        return None;
    };
    if !spec.bounds.is_one() || !matches!(spec.what, Targetable::Object(_)) {
        return None;
    }
    let effects = ability.effects();
    let first = serde_json::to_value(effects.first()?).ok()?;
    let all = serde_json::to_value(effects).ok()?;
    (gn1js3_target_uses(&first) == 0 || gn1js3_target_uses(&all) > 1).then_some(spec)
}

/// The noun phrase after "target " at the start of `after` that reads as the ability's one target: the shortest such
/// run of words in its sentence, since the words after it ("... if its mana value is ...") read as the same target too.
fn gn1js3_noun<'a>(after: &'a str, spec: &TargetSpec) -> Option<&'a str> {
    let mut end = 0;
    for _ in 0..GN1JS3_NOUN_WORDS {
        let next = after[end..]
            .find(' ')
            .map_or(after.len(), |space| end + space + 1);
        let word_end = next.min(after.len());
        let word = after[end..word_end].trim_end();
        let candidate = after[..word_end].trim_end().trim_end_matches(['.', ',']);
        if target_phrases(&format!("target {candidate}")).first() == Some(spec) {
            return Some(candidate);
        }
        if word_end >= after.len() || word.ends_with('.') || word.contains('"') {
            break;
        }
        end = word_end;
    }
    gn1js3_noun_until_verb(after)
}

/// The words that end a target's noun phrase when the reader does not read it whole ("target creature, planeswalker,
/// or Vehicle if its mana value ..."): a condition, a duration or the step said of it.
const GN1JS3_AFTER_NOUN: [&str; 9] = [
    " if ", " until ", " to ", " gets ", " gains ", " deals ", " can't ", ". ", ", then ",
];

/// The noun phrase up to the first word that ends it, when it names a list of kinds ("creature, planeswalker, or
/// Vehicle").
fn gn1js3_noun_until_verb(after: &str) -> Option<&str> {
    let end = GN1JS3_AFTER_NOUN
        .iter()
        .filter_map(|word| after.find(word))
        .min()
        .unwrap_or(after.len());
    let noun = after[..end].trim_end_matches('.');
    (noun.contains(", or ") && !noun.contains('"')).then_some(noun)
}

/// The word a chosen permanent is named by again: "creature" of "creature an opponent controls", "permanent" of
/// "creature, planeswalker, or Vehicle".
fn gn1js3_kind(noun: &str) -> Option<&'static str> {
    if ["spell", "card", "player", "ability"]
        .iter()
        .any(|word| noun.contains(word))
    {
        return None;
    }
    let first = noun.split([' ', ',']).next()?;
    if noun.contains(", ") || noun.contains(" or ") {
        return Some("permanent");
    }
    Some(
        GN1JS3_KINDS
            .into_iter()
            .find(|kind| *kind == first)
            .unwrap_or("permanent"),
    )
}

/// The text with its first letter in upper case.
fn gn1js3_capital(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

/// Where the steps of the text start: after its trigger condition or cost, else at its start.
fn gn1js3_steps_start(ability: &Ability, text: &str) -> Option<usize> {
    match ability {
        Ability::Spell { .. } => Some(0),
        Ability::Triggered { .. } => text.find(", ").map(|at| at + 2),
        Ability::Activated { .. } => text.find(": ").map(|at| at + 2),
        _ => None,
    }
}

/// The wordings of one text with the target chosen first.
fn gn1js3_chosen_first(ability: &Ability, spec: &TargetSpec, text: &str) -> Vec<String> {
    let Some(start) = gn1js3_steps_start(ability, text) else {
        return Vec::new();
    };
    let steps = &text[start..];
    let Some(at) = steps.find("target ").or_else(|| steps.find("Target ")) else {
        return Vec::new();
    };
    if steps[..at].contains('"')
        || steps[..at].ends_with("another ")
        || steps[..at].ends_with("one ")
    {
        return Vec::new();
    }
    let after = &steps[at + "target ".len()..];
    let Some(noun) = gn1js3_noun(after, spec) else {
        return Vec::new();
    };
    let Some(kind) = gn1js3_kind(noun) else {
        return Vec::new();
    };
    let tail = &after[noun.len()..];
    let opens = start == 0 || matches!(ability, Ability::Spell { .. } | Ability::Activated { .. });
    let choose = if opens { "Choose" } else { "choose" };
    let head = &text[..start];
    let before = &steps[..at];
    let sentence_start = before.is_empty() || before.ends_with(". ");
    let mut out = Vec::new();
    for again in [
        "it".to_owned(),
        format!("that {kind}"),
        format!("the chosen {kind}"),
    ] {
        let again = if sentence_start {
            gn1js3_capital(&again)
        } else {
            again
        };
        let rest = gn1js3_capital(&format!("{before}{again}{tail}"));
        out.push(format!("{head}{choose} target {noun}. {rest}"));
        let that = format!("that {kind}");
        if rest.contains(&that) {
            let chosen = rest.replace(&that, &format!("the chosen {kind}"));
            out.push(format!("{head}{choose} target {noun}. {chosen}"));
        }
    }
    out
}

/// Adds the wordings with the ability's one target chosen before the steps.
pub(super) fn gn1js3_choose_wordings(ability: &Ability, texts: &mut Vec<String>) {
    let Some(spec) = gn1js3_chooses(ability) else {
        return;
    };
    let more: Vec<String> = texts
        .iter()
        .take(GN1JS3_SOURCES)
        .flat_map(|text| gn1js3_chosen_first(ability, spec, text))
        .collect();
    let mut known: HashSet<String> = texts.iter().cloned().collect();
    for text in more {
        if known.insert(text.clone()) {
            texts.push(text);
        }
    }
}
