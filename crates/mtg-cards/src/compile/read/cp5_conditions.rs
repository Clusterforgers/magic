//! cp5 conditions said in context that no other writer words, worded for cp2's stand-in (`cp2_context`). The print
//! words a condition the same wherever it stands, so a condition the steps of an effect leave without words is said
//! as the card's other places say it: of the one target as "it" or its controller after the step that names it
//! ("Counter target spell if it was kicked.", "if its controller is poisoned", "if you control more creatures than that
//! spell's controller"), of what a step you took bound with "you" and that step's verb ("If you don't draw a card this
//! way", "If you draw one or more cards this way"), and otherwise in the words of an intervening "if" or of "as long
//! as" ("if you've completed a dungeon", "if you've cast another blue spell this turn"), of the condition or of its
//! normal form when a translator built it in another shape.

use serde_json::{Value, json};

use super::selectors::{Form, phrase_text};
use super::triggers::article;
use crate::ability::Ability;
use crate::refs::{Pred, Ref, Selector, TargetSpec, Targetable};
use crate::value::{Amount, Cmp, Condition, CounterKind, StatKind};

/// Words that name an object or a player of the frame they were written in, never of the effect they would go into.
const CP5_FRAME_PRONOUNS: [&str; 10] = [
    "it", "its", "it's", "~", "this", "that", "those", "they", "their", "them",
];

/// The words of [`CP5_FRAME_PRONOUNS`] that name this object, in the frame as in the effect.
const CP5_OWN_PRONOUNS: [&str; 5] = ["it", "its", "it's", "~", "this"];

/// The words after "this" that name a time or a manner, not an object.
const CP5_THIS_TIMES: [&str; 6] = ["turn", "way", "game", "phase", "step", "combat"];

/// The rules of objects and players other than this object a condition may name.
const CP5_OTHER_REFS: [&str; 6] = [
    "\"Triggering",
    "\"Target\"",
    "\"Bound\"",
    "\"Attached\"",
    "\"Departed\"",
    "\"Chosen",
];

/// The wordings of a condition no writer words in an effect, after "if": what a step you took bound, the one target,
/// or the words of the condition's other places, also of its normal form.
pub(super) fn cp5_context_texts(
    condition: &Value,
    before: &[Value],
    targets: &Value,
) -> Vec<String> {
    let found = cp5_this_way_texts(condition, before);
    if !found.is_empty() {
        return found;
    }
    let found = cp5_typed_texts(condition, targets);
    if !found.is_empty() {
        return found;
    }
    let mut normal = condition.clone();
    if cp5_normal_condition(&mut normal) {
        return cp5_typed_texts(&normal, targets);
    }
    Vec::new()
}

/// [`cp5_context_texts`] of the condition on the one target or in its other places.
fn cp5_typed_texts(condition: &Value, targets: &Value) -> Vec<String> {
    let typed = (
        serde_json::from_value::<Condition>(condition.clone()),
        serde_json::from_value::<Vec<TargetSpec>>(targets.clone()),
    );
    let (Ok(typed), Ok(targets)) = typed else {
        return Vec::new();
    };
    let found = cp5_target_texts(&typed, &targets);
    if !found.is_empty() || condition_names(&typed, "\"Target\"") {
        return found;
    }
    let found = cp5_frame_texts(&typed);
    if !found.is_empty() {
        return found;
    }
    cp5_opponents_cast(condition)
}

/// "an opponent cast a blue spell this turn", "an opponent has cast a spell with mana value 3 or less this turn": the
/// spells an opponent cast said as the same spells you cast are, with "an opponent" for "you".
fn cp5_opponents_cast(condition: &Value) -> Vec<String> {
    let text = condition.to_string();
    let theirs = r#""event":"SpellCast","#;
    if !text.contains(theirs)
        || !text.contains(r#""who":"Opponents""#)
        || text.contains("\"Other\"")
    {
        return Vec::new();
    }
    let Ok(yours) =
        serde_json::from_str::<Condition>(&text.replace(r#""who":"Opponents""#, r#""who":"You""#))
    else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for words in cp5_frame_texts(&yours) {
        for (you, them) in [
            ("you've cast ", "an opponent has cast "),
            ("you cast ", "an opponent cast "),
        ] {
            if let Some(rest) = words.strip_prefix(you) {
                out.push(format!("{them}{rest}"));
            }
        }
    }
    out
}

/// Whether the condition's rules hold the text.
fn condition_names(condition: &Condition, text: &str) -> bool {
    serde_json::to_string(condition).is_ok_and(|json| json.contains(text))
}

/// The condition in the shapes the writers word, in place; whether it changed: a number that is 1 when a condition
/// holds and 0 otherwise, compared to 1, as the condition itself; "you control one or more" of a group beside the
/// best of that group you control (against all of it or the others') as the best of all alone; and the spells a player cast counted among every player's
/// spells by their controller as that player's spells.
fn cp5_normal_condition(condition: &mut Value) -> bool {
    if let Some(compare) = condition.get("Compare")
        && let Some(when) = compare.get("left").and_then(|left| left.get("When"))
        && when.get("then") == Some(&json!(1))
        && when.get("otherwise") == Some(&json!(0))
        && compare.get("op") == Some(&json!("Ge"))
        && compare.get("right") == Some(&json!(1))
        && let Some(inner) = when.get("condition").cloned()
    {
        *condition = inner;
        cp5_normal_condition(condition);
        return true;
    }
    if let Some([some, best]) = condition
        .get("All")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        && let Some(group) = some
            .get("Compare")
            .filter(|compare| {
                compare.get("op") == Some(&json!("Ge")) && compare.get("right") == Some(&json!(1))
            })
            .and_then(|compare| compare.get("left")?.get("Count"))
        && best
            .get("Compare")
            .and_then(|compare| compare.get("left")?.get("Greatest")?.get("of"))
            == Some(group)
    {
        // With one or more of yours, the best of yours is the best of all when it is the best of the others'.
        let mut best = best.clone();
        if let Some(of) = best
            .pointer_mut("/Compare/right/Greatest/of")
            .and_then(Value::as_array_mut)
        {
            of.retain(|pred| *pred != json!({ "Not": { "ControlledBy": "You" } }));
        }
        *condition = best;
        return true;
    }
    cp5_spells_cast(condition)
}

/// [`cp5_normal_condition`]'s spells cast, anywhere in the value.
fn cp5_spells_cast(value: &mut Value) -> bool {
    let mut changed = false;
    if let Some(tally) = value.get_mut("Tally").and_then(Value::as_object_mut)
        && tally.get("event") == Some(&json!("SpellCast"))
        && tally.get("who") == Some(&json!("EachPlayer"))
        && let Some(filter) = tally.get("filter").and_then(Value::as_array).cloned()
    {
        let at = filter
            .iter()
            .position(|pred| pred.get("ControlledBy").is_some());
        if let Some(at) = at {
            let mut rest = filter;
            let caster = rest.remove(at)["ControlledBy"].clone();
            tally.insert("who".to_owned(), caster);
            tally.insert("filter".to_owned(), Value::Array(rest));
            return true;
        }
    }
    match value {
        Value::Object(map) => {
            for inner in map.values_mut() {
                changed |= cp5_spells_cast(inner);
            }
        }
        Value::Array(items) => {
            for item in items {
                changed |= cp5_spells_cast(item);
            }
        }
        _ => {}
    }
    changed
}

/// "you don't draw a card this way", "you draw one or more cards this way", "you don't put a card into your hand this
/// way": a count of what a step you took bound, with the step's verb.
fn cp5_this_way_texts(condition: &Value, before: &[Value]) -> Vec<String> {
    let Some(count) = condition.get("CountOf") else {
        return Vec::new();
    };
    let (Some(name), Some(op), Some(right)) = (
        count
            .get("subject")
            .and_then(|subject| subject.get("Bound"))
            .and_then(Value::as_str),
        count.get("op").and_then(Value::as_str),
        count.get("right").and_then(Value::as_i64),
    ) else {
        return Vec::new();
    };
    if count.get("selector") != Some(&json!([])) {
        return Vec::new();
    }
    let held = match (op, right) {
        ("Ge", 1) | ("Gt", 0) => true,
        ("Eq" | "Le", 0) | ("Lt", 1) => false,
        _ => return Vec::new(),
    };
    let Some((verb, single)) = cp5_step_verb(before, name) else {
        return Vec::new();
    };
    // A card put into your hand is said with where it went.
    let place = if verb == "put" { " into your hand" } else { "" };
    if held {
        let mut out = vec![format!("you {verb} one or more cards{place} this way")];
        if single {
            out.push(format!("you {verb} a card{place} this way"));
        }
        out
    } else {
        ["don't", "didn't"]
            .iter()
            .map(|not| format!("you {not} {verb} a card{place} this way"))
            .collect()
    }
}

/// The verb of the step you took that bound `name` or moved what it bound to your hand, anywhere among the steps
/// before (also inside an optional or a conditional step), and whether it takes one card at most: "draw", "put".
fn cp5_step_verb(before: &[Value], name: &str) -> Option<(&'static str, bool)> {
    let mut steps: Vec<&Value> = Vec::new();
    for step in before {
        steps.push(step);
        for key in ["May", "If"] {
            let inner = step
                .get(key)
                .and_then(|body| body.get(if key == "May" { "effects" } else { "then" }))
                .and_then(Value::as_array);
            steps.extend(inner.into_iter().flatten());
        }
    }
    let mine = |body: &Value| body.get("who").is_none_or(|who| who == &json!("You"));
    let mut found = None;
    for step in steps {
        let Some((verb, body)) = step.as_object().and_then(|map| map.iter().next()) else {
            continue;
        };
        if !mine(body) {
            continue;
        }
        if verb == "Draw" && body.get("as").and_then(Value::as_str) == Some(name) {
            let single = body.get("count").is_none_or(|count| count == &json!(1));
            found = Some(("draw", single));
        }
        let moved = body.get("what") == Some(&json!({ "Bound": name }));
        if verb == "Move" && moved && body.get("to") == Some(&json!("Hand")) {
            found = Some(("put", true));
        }
    }
    found
}

/// The wordings of a condition on the one target, said after the step that names it: its qualities the target's own
/// words do not hold ("it was kicked", "no mana was spent to cast it", "it shares a color with a creature you
/// control"), its controller's poison counters, and creatures you control against its controller's.
fn cp5_target_texts(condition: &Condition, targets: &[TargetSpec]) -> Vec<String> {
    let [spec] = targets else {
        return Vec::new();
    };
    let own = match &spec.what {
        Targetable::Object(Selector(preds)) => preds.clone(),
        _ => Vec::new(),
    };
    let noun = cp5_noun(&own);
    // The target left with its step: "If you controlled that permanent".
    if let Condition::Matches {
        subject: Ref::Departed(left),
        selector,
    } = condition
        && **left == Ref::Target(0)
        && selector.0 == [Pred::ControlledBy(Ref::You)]
    {
        return vec![
            format!("you controlled that {noun}"),
            "you controlled it".to_owned(),
        ];
    }
    if let Some((Ref::Target(0), Selector(preds), held)) =
        super::gn1js_objects::gn1js_one(condition)
    {
        let rest: Vec<Pred> = preds
            .into_iter()
            .filter(|pred| !own.contains(pred))
            .collect();
        // A quality that does not hold is the opposite of the quality: "it wasn't dealt damage this turn".
        let said = match rest.as_slice() {
            [Pred::Not(quality)] => {
                cp5_quality_texts(std::slice::from_ref(quality.as_ref()), !held)
            }
            _ => cp5_quality_texts(&rest, held),
        };
        // After its step the target is also "that creature".
        let mut out = said.clone();
        for text in said {
            for (pronoun, named) in [
                ("it ", format!("that {noun} ")),
                ("its ", format!("that {noun}'s ")),
                ("it's ", format!("that {noun} is ")),
            ] {
                if let Some(rest) = text.strip_prefix(pronoun) {
                    out.push(format!("{named}{rest}"));
                }
            }
        }
        return out;
    }
    cp5_controller_texts(condition, &noun)
}

/// The wordings of a condition on the controller of the one target: "its controller is poisoned", "that spell's controller
/// has three or more poison counters", "you control more creatures than that spell's controller".
fn cp5_controller_texts(condition: &Condition, noun: &str) -> Vec<String> {
    let Condition::Compare { left, op, right } = condition else {
        return Vec::new();
    };
    let controller = Ref::ControllerOf(Box::new(Ref::Target(0)));
    let owners = [
        "its controller".to_owned(),
        format!("that {noun}'s controller"),
    ];
    match (left, op, right) {
        (
            Amount::Counters {
                on,
                counter: CounterKind::Poison,
            },
            Cmp::Ge,
            Amount::Fixed(number),
        ) if *on == controller => {
            let mut out = Vec::new();
            for owner in &owners {
                if *number == 1 {
                    out.push(format!("{owner} is poisoned"));
                }
                for words in u32::try_from(*number).map_or_default(super::facts::quantity_texts) {
                    out.push(format!("{owner} has {words} or more poison counters"));
                }
            }
            out
        }
        (Amount::Count(Selector(mine)), Cmp::Gt, Amount::Count(Selector(theirs))) => {
            let base = |preds: &[Pred], who: &Ref| -> Option<Vec<Pred>> {
                let at = preds
                    .iter()
                    .position(|pred| *pred == Pred::ControlledBy(who.clone()))?;
                let mut rest = preds.to_vec();
                rest.remove(at);
                Some(rest)
            };
            let (Some(mine), Some(theirs)) = (base(mine, &Ref::You), base(theirs, &controller))
            else {
                return Vec::new();
            };
            let Some(plural) = (mine == theirs)
                .then(|| phrase_text(&Selector(mine), Form::All))
                .flatten()
            else {
                return Vec::new();
            };
            owners
                .iter()
                .map(|owner| format!("you control more {plural} than {owner}"))
                .collect()
        }
        _ => Vec::new(),
    }
}

/// The noun the target's own words end in: "spell", "creature", "permanent".
fn cp5_noun(own: &[Pred]) -> String {
    if own.contains(&Pred::Spell) {
        return "spell".to_owned();
    }
    own.iter()
        .find_map(|pred| match pred {
            Pred::Type(kind) => Some(format!("{kind:?}").to_lowercase()),
            _ => None,
        })
        .unwrap_or_else(|| "permanent".to_owned())
}

/// The wordings of one quality of the target, held or not, after its step: "it was kicked", "it has mana value 3 or
/// less", "no mana was spent to cast it", "it shares a color with a creature you control", "it was dealt damage this
/// turn"; none for several qualities or none.
fn cp5_quality_texts(rest: &[Pred], held: bool) -> Vec<String> {
    let [quality] = rest else {
        return Vec::new();
    };
    let mut out: Vec<String> = Vec::new();
    match (quality, held) {
        (
            Pred::Compare {
                stat: StatKind::ManaSpent,
                op: Cmp::Eq,
                to: Amount::Fixed(0),
            },
            true,
        ) => out.push("no mana was spent to cast it".to_owned()),
        (Pred::SharesColor(Ref::Each(group)), true) => {
            if let Some(phrase) = phrase_text(group, Form::Subject) {
                out.push(format!(
                    "it shares a color with {} {phrase}",
                    article(&phrase)
                ));
            }
        }
        (Pred::DamagedThisTurn, true) => out.push("it was dealt damage this turn".to_owned()),
        (Pred::DamagedThisTurn, false) => out.push("it wasn't dealt damage this turn".to_owned()),
        _ => {}
    }
    let reduced = Condition::CountOf {
        subject: Ref::Target(0),
        selector: Selector(vec![quality.clone()]),
        op: if held { Cmp::Ge } else { Cmp::Eq },
        right: Amount::Fixed(i32::from(held)),
    };
    for text in super::gn1js_objects::gn1js_texts(&reduced) {
        if (text.starts_with("it ") || text.starts_with("its ") || text.starts_with("it's "))
            && !out.contains(&text)
        {
            out.push(text);
        }
    }
    out
}

/// The words of a condition in its other places: after an intervening "if" of a trigger and after "as long as" of a
/// static, without the words that name the frame's own object or player; "there is" also as "there's", and "there is
/// a creature named N on the battlefield" also as "a creature named N is on the battlefield".
fn cp5_frame_texts(condition: &Condition) -> Vec<String> {
    let frames = [
        (
            json!({ "Triggered": {
                "when": { "StepBegins": { "step": "Upkeep", "whose": "You" } },
                "if": condition,
                "effects": [{ "Draw": {} }],
            } }),
            "At the beginning of your upkeep, if ",
            ", draw a card.",
        ),
        (
            json!({ "Static": {
                "affected": "This",
                "mods": [{ "ModifyPT": { "power": 1, "toughness": 1 } }],
                "condition": condition,
            } }),
            "~ gets +1/+1 as long as ",
            ".",
        ),
    ];
    // A condition on this object alone names it as the frame does: "if it has exactly four +1/+1 counters on it".
    let own = condition_names(condition, "\"This\"")
        && !CP5_OTHER_REFS
            .iter()
            .any(|other| condition_names(condition, other));
    let mut out: Vec<String> = Vec::new();
    for (frame, head, tail) in frames {
        let Ok(probe) = serde_json::from_value::<Ability>(frame) else {
            continue;
        };
        for text in super::render::written_variants(&probe) {
            let Some(words) = text
                .strip_prefix(head)
                .and_then(|rest| rest.strip_suffix(tail))
            else {
                continue;
            };
            let split: Vec<&str> = words.split([' ', ',']).collect();
            let foreign = split.iter().enumerate().any(|(at, word)| {
                // "this turn" and "this way" name no object.
                let times = *word == "this"
                    && split
                        .get(at + 1)
                        .is_some_and(|next| CP5_THIS_TIMES.contains(next));
                CP5_FRAME_PRONOUNS.contains(word)
                    && !times
                    && !(own && CP5_OWN_PRONOUNS.contains(word))
            });
            if foreign {
                continue;
            }
            let mut forms = vec![words.to_owned()];
            if let Some(rest) = words.strip_prefix("there is ") {
                forms.push(format!("there's {rest}"));
                if let Some(thing) = rest.strip_suffix(" on the battlefield") {
                    forms.push(format!("{thing} is on the battlefield"));
                }
            }
            for form in forms {
                if !out.contains(&form) {
                    out.push(form);
                }
            }
        }
    }
    out
}
