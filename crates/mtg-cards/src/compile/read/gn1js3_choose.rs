//! gn1js3: a target chosen before the step that acts on it, as the cards say it when another step comes first or names
//! it again: "Choose target creature. You lose 2 life. Until end of turn, that creature gains ..." and "choose target
//! creature an opponent controls. Tap it, then ... put a stun counter on the chosen creature." The target is chosen as
//! the ability is put on the stack either way (CR 601.2c, 603.3d); the wording only moves where the text names it.

use crate::seek::Seek as _;
use serde_json::Value;

use super::target_phrases::target_phrases;
use crate::ability::Ability;
use crate::refs::{TargetSpec, Targetable};

/// The most texts the wording is made from.
const GN1JS3_SOURCES: usize = 512;

/// The most words a target's noun phrase has.
const GN1JS3_NOUN_WORDS: usize = 10;

/// The most texts the target's noun phrase is looked for in.
const GN1JS3_NOUN_TEXTS: usize = 16;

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
        Ability::Triggered { .. } => text.place_of(", ").map(|at| at + 2),
        Ability::Activated { .. } => text.place_of(": ").map(|at| at + 2),
        _ => None,
    }
}

/// Where the first "target " of the steps is, after the text's steps start, when no quote, "another" or "up to one"
/// comes before it.
fn gn1js3_first_target(ability: &Ability, text: &str) -> Option<(usize, usize)> {
    let start = gn1js3_steps_start(ability, text)?;
    let steps = &text[start..];
    let at = steps
        .place_of("target ")
        .or_else(|| steps.place_of("Target "))?;
    let before = &steps[..at];
    let barred = before.contains('"') || before.ends_with("another ") || before.ends_with("one ");
    (!barred).then_some((start, at))
}

/// The noun phrase of the ability's one target in the first of its texts that names it.
fn gn1js3_target_noun(ability: &Ability, spec: &TargetSpec, texts: &[String]) -> Option<String> {
    texts.iter().take(GN1JS3_NOUN_TEXTS).find_map(|text| {
        let (start, at) = gn1js3_first_target(ability, text)?;
        let after = &text[start + at + "target ".len()..];
        gn1js3_noun(after, spec).map(str::to_owned)
    })
}

/// The wordings of one text with the target chosen first.
fn gn1js3_chosen_first(ability: &Ability, noun: &str, kind: &str, text: &str) -> Vec<String> {
    let Some((start, at)) = gn1js3_first_target(ability, text) else {
        return Vec::new();
    };
    let steps = &text[start..];
    let Some(tail) = steps[at + "target ".len()..].strip_prefix(noun) else {
        return Vec::new();
    };
    let opens = start == 0 || matches!(ability, Ability::Spell { .. } | Ability::Activated { .. });
    let choose = if opens { "Choose" } else { "choose" };
    let head = &text[..start];
    let before = &steps[..at];
    let sentence_start = before.is_empty() || before.ends_with(". ");
    let that = format!("that {kind}");
    let chosen = format!("the chosen {kind}");
    let mut out = Vec::new();
    for again in ["it", that.as_str(), chosen.as_str()] {
        let again = if sentence_start {
            gn1js3_capital(again)
        } else {
            again.to_owned()
        };
        let rest = gn1js3_capital(&format!("{before}{again}{tail}"));
        out.push(format!("{head}{choose} target {noun}. {rest}"));
        if rest.contains(&that) {
            let named = rest.swap_all(&that, &chosen);
            out.push(format!("{head}{choose} target {noun}. {named}"));
        }
    }
    out
}

/// Adds the wordings with the ability's one target chosen before the steps.
pub(super) fn gn1js3_choose_wordings(ability: &Ability, texts: &mut Vec<String>) {
    let Some(spec) = gn1js3_chooses(ability) else {
        return;
    };
    let Some(noun) = gn1js3_target_noun(ability, spec, texts) else {
        return;
    };
    let Some(kind) = gn1js3_kind(&noun) else {
        return;
    };
    let more: Vec<String> = texts
        .iter()
        .take(GN1JS3_SOURCES)
        .flat_map(|text| gn1js3_chosen_first(ability, &noun, kind, text))
        .collect();
    super::gn1js3_named::gn1js3_add(texts, &more);
}
