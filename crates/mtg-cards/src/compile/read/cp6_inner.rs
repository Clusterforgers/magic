//! cp6: the steps inside optional steps and payments in the general rules the printed text follows for them. An object
//! a step chooses is named where the first step acts on it, with the number the choice takes and without "target"
//! ("exile a nonland card from your hand", "return up to one creature card ...", "put a loyalty counter on a Liliana
//! planeswalker you control"): a target is chosen as the ability goes on the stack (CR 601.2c, 603.3d), a choice on
//! resolution is named by its article (CR 608.2c). A source that remembers what its own step exiled keeps the link of
//! linked abilities (CR 607.2a), which the card never words, and a name no later step reads is no word either. "Up to
//! one" chosen by the first step of "you may" is "a": choosing none is declining.

use serde_json::{Value, json};

use super::triggers::article;
use crate::ability::Ability;
use crate::effect::Effect;
use crate::refs::{Bounds, Ref};
use crate::value::Amount;

/// Adds the wordings of an ability whose steps choose an object, remember what they exiled or bind a name no step
/// reads, written as the same ability with the choice as its target, without the memory and without the names.
pub(super) fn cp6_wordings(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    if std::env::var_os("CP6_OFF").is_some() {
        return;
    }
    let Some((twin, chosen)) = cp6_twin(ability) else {
        return;
    };
    if std::env::var_os("CP6_TRACE").is_some() {
        eprintln!(
            "cp6 in:  {}\ncp6 out: {}",
            serde_json::to_string(ability).unwrap_or_default(),
            serde_json::to_string(&twin).unwrap_or_default()
        );
    }
    for text in written(&twin) {
        let said = if chosen {
            cp6_untargeted(&text)
        } else {
            Some(text)
        };
        if let Some(said) = said
            && !texts.contains(&said)
        {
            texts.push(said);
        }
    }
}

/// The steps of an ability that has steps.
fn cp6_steps(ability: &Ability) -> Option<&[Effect]> {
    match ability {
        Ability::Triggered { effects, .. }
        | Ability::Spell { effects, .. }
        | Ability::Activated { effects, .. } => Some(effects),
        _ => None,
    }
}

/// Whether the steps hold something this module rewrites: a choice among a selector, a memory, a step that binds a
/// name, or an optional first choice of "up to one"; the cheap test before any JSON is made.
fn cp6_candidate(steps: &[Effect]) -> bool {
    steps.iter().any(|step| match step {
        Effect::Choose {
            who: Ref::You,
            from: Ref::Each(_),
            rest_as: None,
            differ: None,
            ..
        }
        | Effect::Remember { per: None, .. }
        | Effect::Exile { bind: Some(_), .. } => true,
        Effect::May {
            who: Ref::You,
            effects,
        } => matches!(
            effects.first(),
            Some(Effect::Choose { count, .. }) if *count == Bounds::up_to(Some(Amount::Fixed(1)))
        ),
        _ => false,
    })
}

/// The ability in the shape the writers word, and whether a choice became its target; `None` when nothing changed.
fn cp6_twin(ability: &Ability) -> Option<(Ability, bool)> {
    if !cp6_candidate(cp6_steps(ability)?) {
        return None;
    }
    let mut value = serde_json::to_value(ability).ok()?;
    let Value::Object(outer) = &mut value else {
        return None;
    };
    let body = outer.values_mut().next()?;
    let before = body.clone();
    let mut chosen = false;
    if let Some(Value::Array(steps)) = body.get_mut("effects") {
        cp6_first_choice_once(steps);
        cp6_unlinked(steps);
    }
    if body
        .get("targets")
        .is_none_or(|targets| targets.as_array().is_some_and(Vec::is_empty))
    {
        chosen = cp6_chosen_target(body);
    }
    if *body == before {
        return None;
    }
    let twin: Ability = serde_json::from_value(value).ok()?;
    Some((twin, chosen))
}

/// "Up to one" chosen by the first step of a "you may" as one: declining is choosing none.
fn cp6_first_choice_once(steps: &mut [Value]) {
    for step in steps {
        let Some(Value::Array(inner)) = step
            .get_mut("May")
            .filter(|may| may.get("who").is_none())
            .and_then(|may| may.get_mut("effects"))
        else {
            continue;
        };
        if let Some(choose) = inner.first_mut().and_then(|first| first.get_mut("Choose"))
            && let Value::Object(fields) = choose
            && fields.get("count") == Some(&json!({ "min": 0, "max": 1 }))
        {
            fields.remove("count");
        }
    }
}

/// The steps without a memory of what an exile of theirs bound (the link of CR 607.2a) and without the names that no
/// other part of the ability reads.
fn cp6_unlinked(steps: &mut Vec<Value>) {
    let exiled: Vec<String> = steps
        .iter()
        .filter_map(|step| step.get("Exile").and_then(|exile| exile.get("as")))
        .filter_map(|name| name.as_str().map(str::to_owned))
        .collect();
    steps.retain(|step| {
        let Some(memory) = step.get("Remember") else {
            return true;
        };
        let bound = memory
            .get("what")
            .and_then(|what| what.get("Bound"))
            .and_then(Value::as_str);
        !(memory.get("per").is_none() && bound.is_some_and(|name| exiled.iter().any(|e| e == name)))
    });
    let json = Value::Array(steps.clone()).to_string();
    for step in steps.iter_mut() {
        let Some(Value::Object(exile)) = step.get_mut("Exile") else {
            continue;
        };
        let unread = exile
            .get("as")
            .and_then(Value::as_str)
            .is_some_and(|name| cp6_reads(&json, name) == 0);
        if unread {
            exile.remove("as");
        }
    }
}

/// How often the JSON names `name` other than where a step binds it: as a bound object, or as a number or name made from
/// it ("name~moved").
fn cp6_reads(json: &str, name: &str) -> usize {
    let quoted = json.matches(&format!("\"{name}\"")).count();
    let made = json.matches(&format!("\"{name}~")).count();
    let binds = json.matches(&format!("\"as\":\"{name}\"")).count();
    (quoted + made).saturating_sub(binds)
}

/// The first choice of the payer among a selector, with nothing chosen apart and nothing they must differ in, as the
/// ability's one target; whether it was made so.
fn cp6_chosen_target(body: &mut Value) -> bool {
    let Some(Value::Array(steps)) = body.get_mut("effects") else {
        return false;
    };
    let Some(at) = steps.iter().position(|step| {
        step.get("Choose").is_some_and(|choose| {
            ["who", "rest_as", "differ"]
                .iter()
                .all(|key| choose.get(key).is_none())
                && choose.get("from").and_then(|from| from.get("Each")).is_some()
        })
    }) else {
        return false;
    };
    let choose = steps[at]["Choose"].clone();
    let Some(name) = choose.get("as").and_then(Value::as_str) else {
        return false;
    };
    // The step after the choice acts on the chosen object as its own: what it exiles, moves, puts counters on.
    let bound = json!({ "Bound": name });
    let acted_on = steps.get(at + 1).and_then(Value::as_object).is_some_and(|next| {
        next.values()
            .any(|fields| ["what", "on"].iter().any(|key| fields.get(key) == Some(&bound)))
    });
    let after = Value::Array(steps[at + 1..].to_vec()).to_string();
    // A name made from the choice ("picked~moved") has no target form, and one other objects are told apart from
    // ("each other token") is said as a choice of its own.
    if !acted_on
        || after.contains(&format!("\"{name}~"))
        || after.contains(&format!("{{\"Is\":{bound}}}"))
    {
        return false;
    }
    let renamed = after.replace(
        &format!("{{\"Bound\":\"{name}\"}}"),
        &json!({ "Target": 0 }).to_string(),
    );
    let Ok(Value::Array(rest)) = serde_json::from_str::<Value>(&renamed) else {
        return false;
    };
    let mut spec = json!({ "what": { "Object": choose["from"]["Each"].clone() } });
    if let Some(count) = choose.get("count") {
        spec["bounds"] = count.clone();
    }
    steps.truncate(at);
    steps.extend(rest);
    body["targets"] = json!([spec]);
    true
}

/// A wording of the twin with its one target named as a choice: "target X" as "a X", "up to one target X" as "up to
/// one X"; `None` when the wording names a target more than once.
fn cp6_untargeted(text: &str) -> Option<String> {
    let words: Vec<&str> = text.split(' ').collect();
    let at = words.iter().position(|word| *word == "target")?;
    if words[at + 1..]
        .iter()
        .any(|word| word.trim_end_matches(['.', ',']) == "target" || word.starts_with("target"))
    {
        return None;
    }
    let next = words.get(at + 1)?;
    let before = at.checked_sub(1).map(|i| words[i]);
    let mut out: Vec<String> = words[..at].iter().map(|word| (*word).to_owned()).collect();
    // A number, "up to one", "any number of" or "another" already says how many: the word "target" goes.
    let counted = before.is_some_and(|word| {
        matches!(
            word,
            "one" | "two" | "three" | "four" | "five" | "of" | "another" | "X"
        )
    });
    if !counted {
        out.push(article(next).to_owned());
    }
    out.extend(words[at + 1..].iter().map(|word| (*word).to_owned()));
    Some(out.join(" "))
}
