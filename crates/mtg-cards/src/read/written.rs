//! The card writer's words for a piece of an ability the sheet has no words of its own for: the piece stands alone in a
//! small ability, the writer words it, and the sentence around it is taken off again.

use super::phrase::Ctx;
use crate::ability::Ability;
use crate::compile::render_ability;
use crate::cost::{Cost, CostItem};
use crate::effect::Effect;
use crate::keyword::Keyword;
use crate::modify::{GameRule, Modification};
use crate::refs::{Ref, Selector};
use crate::trigger::TriggerPattern;
use crate::value::{Amount, Condition};
use serde::Serialize;
use serde_json::{Value, json};

/// Stands in a text where a node of the rules is shown by its variant and fields; a finished step has none.
pub(super) const RAW: char = '\u{1}';

/// `text`, or the writer's words in its place while a part of it is shown by variant and fields.
pub(super) fn settle(text: String, write: impl FnOnce() -> Option<String>) -> String {
    if text.contains(RAW) {
        write().unwrap_or(text)
    } else {
        text
    }
}

/// The writer's sentence for an ability in the card files' form, without its period.
fn sentence(ctx: &Ctx, ability: Value) -> Option<String> {
    let ability: Ability = serde_json::from_value(ability).ok()?;
    let text = render_ability(&ability)?;
    let source = if ctx.spell {
        "this spell"
    } else {
        "this permanent"
    };
    let text = text.replace('~', source);
    Some(text.strip_suffix('.').unwrap_or(&text).to_owned())
}

/// The text with its first letter small.
fn small(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_lowercase().chain(letters).collect()
    })
}

/// A step that is worded alike in every ability.
fn draw() -> Value {
    json!({"Draw": {}})
}

/// The event of a triggered ability: "this permanent becomes blocked".
pub(super) fn trigger(ctx: &Ctx, when: &TriggerPattern) -> Option<String> {
    let text = sentence(
        ctx,
        json!({"Triggered": {"when": when, "effects": [draw()]}}),
    )?;
    let event = text.strip_suffix(", draw a card")?;
    let event = ["Whenever ", "When "]
        .iter()
        .find_map(|word| event.strip_prefix(word))
        .unwrap_or(event);
    Some(small(event))
}

/// A condition as the words after "if".
pub(super) fn condition(ctx: &Ctx, condition: &Condition) -> Option<String> {
    let then = json!({"If": {"condition": condition, "then": [draw()]}});
    let step = effect_of(ctx, &then).and_then(|text| {
        let text = small(&text);
        Some(
            text.strip_prefix("if ")?
                .strip_suffix(", draw a card")?
                .to_owned(),
        )
    });
    step.or_else(|| {
        let when = json!({"StepBegins": {"step": "Upkeep", "whose": "You"}});
        let gated = json!({"when": when, "intervening_if": condition, "effects": [draw()]});
        let text = sentence(ctx, json!({"Triggered": gated}))?;
        let text = text.strip_prefix("At the beginning of your upkeep, if ")?;
        Some(text.strip_suffix(", draw a card")?.to_owned())
    })
}

/// The words of one effect of the ability at hand.
fn effect_of(ctx: &Ctx, effect: &Value) -> Option<String> {
    if ctx.spell {
        return sentence(
            ctx,
            json!({"Spell": {"targets": ctx.targets, "effects": [effect]}}),
        );
    }
    let text = sentence(
        ctx,
        json!({"Activated": {"cost": ["Tap"], "targets": ctx.targets, "effects": [effect]}}),
    )?;
    Some(text.strip_prefix("{T}: ")?.to_owned())
}

/// One effect: "each player discards a card".
pub(super) fn effect(ctx: &Ctx, effect: &Effect) -> Option<String> {
    let text = effect_of(ctx, &value(effect)?)?;
    (!text.contains('\n')).then(|| small(&text))
}

/// A node as the card files write it.
fn value(node: &impl Serialize) -> Option<Value> {
    serde_json::to_value(node).ok()
}

/// A rule of the game: "players can't gain life".
pub(super) fn rule(ctx: &Ctx, rule: &GameRule) -> Option<String> {
    let text = sentence(ctx, json!({"Rule": {"rule": rule}}))?;
    Some(if text.starts_with("this ") {
        text
    } else {
        small(&text)
    })
}

/// A keyword with its parameters: "suspend 4—{U}".
pub(super) fn keyword(ctx: &Ctx, keyword: &Keyword) -> Option<String> {
    Some(small(&sentence(ctx, json!({"Keyword": keyword}))?))
}

/// What an object is changed to: "gets +1/+1", "is an artifact in addition to its other types".
pub(super) fn modification(ctx: &Ctx, change: &Modification) -> Option<String> {
    let text = sentence(
        ctx,
        json!({"Static": {"affected": "This", "mods": [change]}}),
    )?;
    Some(text.strip_prefix("this permanent ")?.to_owned())
}

/// One part of a cost: "sacrifice a creature".
pub(super) fn cost(ctx: &Ctx, item: &CostItem) -> Option<String> {
    let cost = Cost(vec![item.clone()]);
    let text = sentence(
        ctx,
        json!({"Activated": {"cost": cost, "effects": [draw()]}}),
    )?;
    Some(small(text.strip_suffix(": Draw a card")?))
}

/// An amount: "the number of creatures you control".
pub(super) fn amount(ctx: &Ctx, amount: &Amount) -> Option<String> {
    crate::compile::counting_text(amount).or_else(|| {
        let text = effect_of(ctx, &json!({"Draw": {"count": amount}}))?;
        let text = small(&text);
        Some(text.strip_prefix("draw cards equal to ")?.to_owned())
    })
}

/// The things a selector takes: "creature that was dealt damage this turn", or "creatures ..." for several.
pub(super) fn selector(ctx: &Ctx, objects: &Selector, plural: bool) -> Option<String> {
    if plural {
        let all = Effect::Destroy {
            what: Ref::Each(objects.clone()),
            regenerate: true,
            bind: None,
        };
        let text = sentence(ctx, json!({"Spell": {"effects": [all]}}))?;
        return Some(text.strip_prefix("Destroy all ")?.to_owned());
    }
    let one = json!({"what": {"Object": objects}, "bounds": {"min": 1, "max": 1}});
    let text = sentence(
        ctx,
        json!({"Spell": {"targets": [one], "effects": [{"Destroy": {"what": {"Target": 0}}}]}}),
    )?;
    Some(text.strip_prefix("Destroy target ")?.to_owned())
}

/// A whole ability, where its steps show a part by variant and fields: the writer's sentences.
pub(super) fn ability(ctx: &Ctx, ability: &Ability) -> Option<String> {
    let text = sentence(ctx, value(ability)?)?;
    (!text.contains('\n')).then_some(text)
}
