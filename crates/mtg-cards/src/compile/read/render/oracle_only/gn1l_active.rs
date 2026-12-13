//! A trigger at the beginning of each player's step that puts counters for what the active player controls ("for each
//! untapped land that player controls", Mana Cache): the player whose step began is the active player, so it is written
//! as the triggering player.

use super::super::super::written_variants;
use super::w4b_stand::stand;
use crate::ability::Ability;
use crate::refs::Ref;
use crate::trigger::TriggerPattern;
use serde_json::{Value, json};

/// Adds the wordings of such a trigger.
pub(super) fn add(ability: &Ability, texts: &mut Vec<String>) {
    let Ability::Triggered {
        when:
            TriggerPattern::StepBegins {
                whose: Ref::EachPlayer,
                ..
            },
        effects,
        ..
    } = ability
    else {
        return;
    };
    // Counters put for what that player controls (Mana Cache); the steps of other effects keep their own writers.
    if !effects
        .iter()
        .all(|effect| matches!(effect, crate::effect::Effect::PutCounters { .. }))
    {
        return;
    }
    let mut swapped = false;
    let Some(twin) = stand(ability, |value| {
        let effects = value.pointer_mut("/Triggered/effects")?;
        swap(effects, &mut swapped);
        swapped.then_some(())
    }) else {
        return;
    };
    texts.extend(written_variants(&twin));
}

/// Every `ActivePlayer` in the value as `Triggering`; `swapped` tells whether there was one.
fn swap(value: &mut Value, swapped: &mut bool) {
    match value {
        Value::String(text) if text == "ActivePlayer" => {
            *value = json!("Triggering");
            *swapped = true;
        }
        Value::Array(items) => items.iter_mut().for_each(|item| swap(item, swapped)),
        Value::Object(fields) => fields.values_mut().for_each(|item| swap(item, swapped)),
        _ => {}
    }
}
