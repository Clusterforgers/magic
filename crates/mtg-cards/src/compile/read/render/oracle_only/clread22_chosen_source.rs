//! A shield against a source of your choice with what else the card says of it (checker only): whom the damage would be
//! dealt to, what follows damage prevented from a source of a color ("If damage from a red source is prevented this way,
//! ~ deals that much damage to the source's controller."), every damage of the turn instead of the next, and the damage
//! dealt to another target instead. The ability is written with the plain shield of the next damage to you in its
//! place, whose sentence makes way for its own.

use crate::seek::Seek as _;
use serde_json::{Value, json};

use super::super::r9w_shields::chosen_source;
use super::w4d_parts::wordings;
use crate::ability::Ability;
use crate::compile::read::selectors::{Form, color_name, phrase_text};
use crate::refs::{Pred, Selector};

/// Adds the wordings of a spell or an activated ability that chooses a source and shields from it.
pub(super) fn add(ability: &Ability, texts: &mut Vec<String>) {
    let body = match ability {
        Ability::Spell { .. } => "Spell",
        Ability::Activated { .. } => "Activated",
        _ => return,
    };
    if let Ok(value) = serde_json::to_value(ability) {
        texts.extend(worded(&value, body).unwrap_or_default());
    }
}

/// The ability with the plain shield in its place, and its words with the sentence of the shield it has.
fn worded(value: &Value, body: &str) -> Option<Vec<String>> {
    let rules = value.get(body)?;
    let [choice, shield] = rules.get("effects")?.as_array()?.as_slice() else {
        return None;
    };
    let choose = choice.get("Choose")?;
    only(choose, &["from", "as"])?;
    let source = choose.get("as")?;
    let chosen = chosen_source(&serde_json::from_value(choose.get("from")?.clone()).ok()?)?;
    let shield = shield.get("Shield")?;
    only(shield, &["when", "by", "duration"])?;
    let damage = shield.pointer("/when/Damage")?;
    only(damage, &["to", "source"])?;
    (shield.get("duration")? == "UntilEndOfTurn"
        && *damage.get("source")? == json!([{ "Is": { "Bound": source } }]))
    .then_some(())?;
    let mut targets = Targets {
        specs: rules
            .get("targets")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default(),
        named: 0,
    };
    let sentence = sentence(
        &chosen,
        damage.get("to")?,
        shield.get("by")?,
        source,
        &mut targets,
    )?;
    (targets.named == targets.specs.len()).then_some(())?;

    let mut plain = value.clone();
    let rules = plain.get_mut(body)?.as_object_mut()?;
    rules.remove("targets");
    let shield = rules.get_mut("effects")?.get_mut(1)?.get_mut("Shield")?;
    shield["when"]["Damage"]["to"] = json!("You");
    shield["by"] = json!("PreventNext");
    let mark =
        format!("he next time {chosen} would deal damage to you this turn, prevent that damage");
    let texts = wordings(&plain);
    let own = texts.iter().filter_map(|text| {
        let (before, after) = text.cut_once(&mark)?;
        let (before, capital) = before
            .strip_suffix('T')
            .map(|before| (before, true))
            .or_else(|| Some((before.strip_suffix('t')?, false)))?;
        let mut letters = sentence.chars();
        let first = letters.next()?;
        let first = if capital {
            first.to_ascii_uppercase()
        } else {
            first
        };
        Some(format!("{before}{first}{}{after}", letters.as_str()))
    });
    Some(own.collect())
}

/// The target specifications, each of which the sentence names once, in their order.
struct Targets {
    specs: Vec<Value>,
    named: usize,
}

impl Targets {
    /// "you", "any target", "target creature you control", "another target creature", "you and/or creatures you control".
    fn name(&mut self, whom: &Value) -> Option<String> {
        if whom == "You" {
            return Some("you".to_owned());
        }
        if let Some(parts) = whom.get("Union").and_then(Value::as_array) {
            let [first, others] = parts.as_slice() else {
                return None;
            };
            (first == "You").then_some(())?;
            return Some(format!(
                "you and/or {}",
                phrase(others.get("Each")?, Form::All)?
            ));
        }
        (whom.get("Target")?.as_u64()? == u64::try_from(self.named).ok()?).then_some(())?;
        let spec = self.specs.get(self.named)?;
        only(spec, &["what"])?;
        self.named += 1;
        let what = spec.get("what")?;
        if what == "AnyTarget" {
            return Some("any target".to_owned());
        }
        if let Some(another) = what.get("Another") {
            // Another than the one target before it.
            (self.named == 2 && *another.get("earlier")? == json!([0])).then_some(())?;
            let object = another.pointer("/what/Object")?;
            return Some(format!("another target {}", phrase(object, Form::Target)?));
        }
        Some(format!(
            "target {}",
            phrase(what.get("Object")?, Form::Target)?
        ))
    }
}

/// The whole sentence of the shield, without its first capital and its last period.
fn sentence(
    chosen: &str,
    to: &Value,
    by: &Value,
    source: &Value,
    targets: &mut Targets,
) -> Option<String> {
    let to = targets.name(to)?;
    let one = |steps: &Value| {
        steps
            .as_array()
            .filter(|steps| steps.len() == 1)?
            .first()
            .cloned()
    };
    if let Some(elsewhere) = by.get("Redirect") {
        only(elsewhere, &["to"])?;
        let taker = targets.name(elsewhere.get("to")?)?;
        return Some(format!(
            "all damage that would be dealt this turn to {to} by {chosen} is dealt to {taker} instead"
        ));
    }
    if let Some(steps) = by.get("PreventAnd") {
        // "Whenever damage is prevented this way" is an ability that triggers (CR 603.1): it goes on the stack.
        let mut step = one(steps)?;
        let then = step.pointer_mut("/If/then")?;
        let [triggers] = then.as_array()?.as_slice() else {
            return None;
        };
        let triggers = triggers.get("Reflexive")?;
        only(triggers, &["effects"])?;
        *then = triggers.get("effects")?.clone();
        let (from, step) = of_a_color(&step, source)?;
        return Some(format!(
            "prevent all damage that would be dealt to {to} this turn by {chosen}. Whenever damage from {from} is prevented this way this turn, {step}"
        ));
    }
    let step = one(by.get("PreventNextAnd")?)?;
    let follows = if let Some(exiled) = step.get("ExileTop") {
        only(exiled, &["count", "as"])?;
        (exiled.get("count")? == "Triggering").then_some(())?;
        "Exile cards from the top of your library equal to the damage prevented this way".to_owned()
    } else {
        let (from, step) = of_a_color(&step, source)?;
        format!("If damage from {from} is prevented this way, {step}")
    };
    Some(format!(
        "the next time {chosen} would deal damage to {to} this turn, prevent that damage. {follows}"
    ))
}

/// "a black or red source" and what follows damage from it: "you gain that much life", "~ deals that much damage to the
/// source's controller".
fn of_a_color(step: &Value, source: &Value) -> Option<(String, &'static str)> {
    let held = step.get("If")?;
    only(held, &["condition", "then"])?;
    let matches = held.pointer("/condition/Matches")?;
    let bound = json!({ "Bound": source });
    (*matches.get("subject")? == bound).then_some(())?;
    let selector: Selector = serde_json::from_value(matches.get("selector")?.clone()).ok()?;
    let color = |pred: &Pred| match pred {
        Pred::Color(color) => Some(color_name(*color)),
        _ => None,
    };
    let colors = match selector.0.as_slice() {
        [Pred::AnyOf(either)] => match either.as_slice() {
            [first, second] => format!("{} or {}", color(first)?, color(second)?),
            _ => return None,
        },
        [only] => color(only)?.to_owned(),
        _ => return None,
    };
    let then = held.get("then")?;
    let follows = if *then == json!([{ "GainLife": { "amount": "Triggering" } }]) {
        "you gain that much life"
    } else if *then
        == json!([{ "DealDamage": { "source": "This", "to": { "ControllerOf": bound }, "amount": "Triggering" } }])
    {
        "~ deals that much damage to the source's controller"
    } else {
        return None;
    };
    Some((format!("a {colors} source"), follows))
}

/// The phrase of a selector given as JSON.
fn phrase(selector: &Value, form: Form) -> Option<String> {
    phrase_text(&serde_json::from_value(selector.clone()).ok()?, form)
}

/// Whether the object has no other field than these: whatever else it says would have no words.
fn only(value: &Value, fields: &[&str]) -> Option<()> {
    value
        .as_object()?
        .keys()
        .all(|key| fields.contains(&key.as_str()))
        .then_some(())
}
