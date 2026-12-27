//! cp6: the steps inside optional steps and payments in the general rules the printed text follows for them. An object
//! the first step of a "you may" or a payment chooses is named where the next step acts on it, with the number the
//! choice takes and without "target" ("you may exile a nonland card from your hand", "you may put a loyalty counter on
//! a Liliana planeswalker you control"): a target is chosen as the ability goes on the stack (CR 601.2c, 603.3d), a
//! choice on resolution is named by its article (CR 608.2c). The source chosen in its own zone is "this card from your
//! graveyard". A source that remembers what its own step exiled keeps the link of linked abilities (CR 607.2a), which
//! the card never words. "Up to one" chosen by the first step of "you may" is "a": choosing none is declining.

use crate::compile::read::ability_json::{ability_of, value_of};
use crate::seek::Seek as _;
use std::borrow::Cow;

use serde_json::{Value, json};

use super::triggers::article;
use crate::ability::Ability;
use crate::effect::Effect;
use crate::refs::{Pred, Ref, ZoneKind};

/// Adds the wordings of an ability whose optional step or payment opens with a choice or remembers what it exiled,
/// written as the same ability with the choice as its target or source and without the memory.
pub(super) fn cp6_wordings(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    let Some((twin, named)) = cp6_twin(ability) else {
        return;
    };
    for text in written(&twin) {
        let said = match named {
            Named::Untouched => Some(text),
            Named::Target => cp6_untargeted(&text),
            Named::Source(zone) => cp6_from_zone(&text, zone),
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

/// Whether the steps hold something this module rewrites: an optional step or a payment of the payer that opens with a
/// choice or holds a memory of what a step exiled; the cheap test before any JSON is made.
fn cp6_candidate(steps: &[Effect]) -> bool {
    let memory = |step: &Effect| {
        matches!(
            step,
            Effect::Remember {
                per: None,
                ce7_on: None,
                ..
            }
        )
    };
    let opens = |steps: &[Effect]| {
        steps.iter().any(memory)
            || matches!(
                steps.first(),
                Some(Effect::Choose {
                    who: Ref::You,
                    from: Ref::Each(_),
                    rest_as: None,
                    differ: None,
                    ..
                })
            )
    };
    steps.iter().any(|step| match step {
        Effect::May {
            who: Ref::You,
            effects,
            bind: None,
        } => opens(effects),
        Effect::Pay {
            who: Ref::You,
            paid,
            unpaid,
            ..
        } => opens(paid) || opens(unpaid),
        _ => false,
    })
}

/// How the twin names what a step chose.
#[derive(Clone, Copy)]
enum Named {
    /// As the steps name it.
    Untouched,
    /// As the one target, said without "target".
    Target,
    /// As the source, said "~ from your <zone>".
    Source(&'static str),
}

/// The ability in the shape the writers word, and how it names what a step chose; `None` when nothing changed.
fn cp6_twin(ability: &Ability) -> Option<(Ability, Named)> {
    if !cp6_candidate(cp6_steps(ability)?) {
        return None;
    }
    let mut value = value_of(ability)?;
    let Value::Object(outer) = &mut *value else {
        return None;
    };
    let body = outer.values_mut().next()?;
    let before = body.clone();
    let mut named = Named::Untouched;
    if let Some(Value::Array(steps)) = body.get_mut("effects") {
        cp6_first_choice_once(steps);
    }
    for list in cp6_optional_lists(body) {
        if let Some(Value::Array(steps)) = body.pointer_mut(&list) {
            cp6_unlinked(steps);
        }
    }
    if body
        .get("targets")
        .is_none_or(|targets| targets.as_array().is_some_and(Vec::is_empty))
    {
        named = cp6_chosen_target(body);
    }
    if *body == before {
        return None;
    }
    let twin: Ability = ability_of(&value).ok()?;
    Some((twin, named))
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

/// The steps without a memory of what an exile of theirs bound (the link of CR 607.2a), and that exile without the name
/// once nothing else reads it.
fn cp6_unlinked(steps: &mut Vec<Value>) {
    let exiled: Vec<String> = steps
        .iter()
        .filter_map(|step| step.get("Exile").and_then(|exile| exile.get("as")))
        .filter_map(|name| name.as_str().map(str::to_owned))
        .collect();
    let mut linked = Vec::new();
    steps.retain(|step| {
        let Some(memory) = step.get("Remember") else {
            return true;
        };
        let bound = memory
            .get("what")
            .and_then(|what| what.get("Bound"))
            .and_then(Value::as_str)
            .filter(|name| memory.get("per").is_none() && exiled.iter().any(|e| e == name));
        linked.extend(bound.map(str::to_owned));
        bound.is_none()
    });
    let json = Value::Array(steps.clone()).to_string();
    for step in steps.iter_mut() {
        let Some(Value::Object(exile)) = step.get_mut("Exile") else {
            continue;
        };
        let unread = exile
            .get("as")
            .and_then(Value::as_str)
            .is_some_and(|name| linked.iter().any(|l| l == name) && cp6_reads(&json, name) == 0);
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

/// The lists of steps an optional step or a payment of the payer opens with: the steps of "you may" and what a
/// payment buys or what follows not paying it, as JSON pointers into the ability.
fn cp6_optional_lists(body: &Value) -> Vec<String> {
    let Some(Value::Array(steps)) = body.get("effects") else {
        return Vec::new();
    };
    let mut lists = Vec::new();
    for (at, step) in steps.iter().enumerate() {
        if step.get("May").is_some_and(|may| may.get("who").is_none()) {
            lists.push(format!("/effects/{at}/May/effects"));
        }
        if step.get("Pay").is_some_and(|pay| pay.get("who").is_none()) {
            lists.push(format!("/effects/{at}/Pay/paid"));
            lists.push(format!("/effects/{at}/Pay/unpaid"));
        }
    }
    lists
}

/// The choice that opens the steps of an optional step or a payment of the payer, made among a selector with a fixed
/// number, nothing chosen apart and nothing the chosen must differ in, as the ability's one target, or as the source
/// when the source in one of its owner's zones is all it may choose; how it is named then. The step after the choice
/// acts on the chosen object, and no other step reads it: a later step that names it again says it in words of its own
/// ("the blighted creature"), and a card chosen to be cast is said as a spell.
fn cp6_chosen_target(body: &mut Value) -> Named {
    let plain = |step: &Value| {
        step.get("Choose").is_some_and(|choose| {
            ["who", "rest_as", "differ"]
                .iter()
                .all(|key| choose.get(key).is_none())
                && choose
                    .get("from")
                    .and_then(|from| from.get("Each"))
                    .is_some()
                && choose.get("count").is_none_or(|count| {
                    ["min", "max"]
                        .iter()
                        .all(|end| count.get(end).is_none_or(Value::is_u64))
                })
        })
    };
    let Some(list) = cp6_optional_lists(body)
        .into_iter()
        .find(|list| body.pointer(&format!("{list}/0")).is_some_and(plain))
    else {
        return Named::Untouched;
    };
    let Some(Value::Array(steps)) = body.pointer(&list) else {
        return Named::Untouched;
    };
    let choose = steps[0]["Choose"].clone();
    let Some(name) = choose.get("as").and_then(Value::as_str) else {
        return Named::Untouched;
    };
    let bound = json!({ "Bound": name });
    let acted_on = steps.get(1).and_then(Value::as_object).is_some_and(|next| {
        !next.contains_key("CastFromZone")
            && next.values().any(|fields| {
                ["what", "on"]
                    .iter()
                    .any(|key| fields.get(key) == Some(&bound))
            })
    });
    if !acted_on {
        return Named::Untouched;
    }
    let mut effects = body["effects"].clone();
    if let Some(Value::Array(steps)) = effects.pointer_mut(list.trim_start_matches("/effects")) {
        steps.remove(0);
    }
    let after = effects.to_string();
    if cp6_reads(&after, name) != 1 {
        return Named::Untouched;
    }
    let source = cp6_source_zone(&choose["from"]["Each"]);
    let by = match source {
        Some(_) => json!("This"),
        None => json!({ "Target": 0 }),
    };
    let renamed = after.swap_all(&bound.to_string(), &by.to_string());
    let Ok(effects) = serde_json::from_str::<Value>(&renamed) else {
        return Named::Untouched;
    };
    body["effects"] = effects;
    if let Some(zone) = source {
        return Named::Source(zone);
    }
    let mut spec = json!({ "what": { "Object": choose["from"]["Each"].clone() } });
    if let Some(count) = choose.get("count") {
        spec["bounds"] = count.clone();
    }
    body["targets"] = json!([spec]);
    Named::Target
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

/// The zone of a choice that may take only the source in one of its owner's zones ("this card from your graveyard"):
/// the selector names the source, the zone and you as its owner, and nothing else.
fn cp6_source_zone(selector: &Value) -> Option<&'static str> {
    let preds = selector.as_array()?;
    if preds.len() != 3
        || !preds.contains(&json!("This"))
        || !preds.contains(&json!({ "OwnedBy": "You" }))
    {
        return None;
    }
    preds
        .iter()
        .find_map(|pred| match pred.get("In")?.as_str()? {
            "Graveyard" => Some("graveyard"),
            "Hand" => Some("hand"),
            _ => None,
        })
}

/// A wording of the twin with the source named in the zone it was chosen from: the first "~" of the steps becomes "~
/// from your graveyard", and the hand it returns to is "your hand"; `None` when the steps do not name the source.
fn cp6_from_zone(text: &str, zone: &str) -> Option<String> {
    let (head, steps) = text
        .cut_once(", ")
        .filter(|(head, _)| head.starts_with("When") || head.starts_with("At "))
        .unwrap_or(("", text));
    let at = steps
        .match_indices('~')
        .map(|(at, _)| at)
        .find(|at| !steps[at + 1..].starts_with('\''))?;
    let named = format!(
        "{}~ from your {zone}{}",
        &steps[..at],
        cp6_your_hand(&steps[at + 1..])
    );
    Some(if head.is_empty() {
        named
    } else {
        format!("{head}, {named}")
    })
}

/// A selector of cards of a kind exiled with the source said by that link (CR 607.2a): the predicates without the link
/// and the exile zone, and the words "exiled with ~" after the noun "card"; the predicates as they are otherwise. The
/// link alone is left to the writers that know whether it holds the one card of an imprint ("the exiled card").
pub(super) fn cp6_exiled_with(preds: &[Pred]) -> (Cow<'_, [Pred]>, Option<String>) {
    let link = Pred::ExiledWith(Ref::This);
    let zone = Pred::In(ZoneKind::Exile);
    if !(preds.contains(&link) && preds.contains(&zone)) {
        return (Cow::Borrowed(preds), None);
    }
    let rest: Vec<Pred> = preds
        .iter()
        .filter(|pred| **pred != link && **pred != zone)
        .cloned()
        .collect();
    if rest.is_empty() {
        return (Cow::Borrowed(preds), None);
    }
    (Cow::Owned(rest), Some("exiled with ~".to_owned()))
}

/// Whether the predicates name cards exiled with the source (in exile, linked to it).
pub(super) fn cp6_is_exiled_with(preds: &[Pred]) -> bool {
    preds.contains(&Pred::ExiledWith(Ref::This)) && preds.contains(&Pred::In(ZoneKind::Exile))
}

/// The text with the first owner's hand it names said as "your hand": a card of your zone is yours (CR 400.3).
fn cp6_your_hand(text: &str) -> String {
    ["its", "his", "her", "their"]
        .iter()
        .map(|whose| format!(" to {whose} owner's hand"))
        .find(|said| text.contains(said.as_str()))
        .map_or_else(
            || text.to_owned(),
            |said| text.swap_once(&said, " to your hand"),
        )
}
