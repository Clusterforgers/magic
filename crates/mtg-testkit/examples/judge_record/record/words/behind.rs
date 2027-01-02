//! What stands behind a number or a trigger and is no event of its own: the permanents that changed the damage or made
//! an ability trigger again, and the target nothing was.

use mtg_cards::ability::Ability;
use mtg_cards::compile::rules_words;
use mtg_cards::refs::TargetSpec;
use mtg_cards::trigger::{ReplaceBy, ReplaceWhen};
use mtg_core::ids::ObjectId;
use mtg_engine::Event;
use mtg_engine::ability_reader::abilities_of;
use mtg_engine::characteristics::controller_of;
use mtg_engine::replace::{Processed, process};
use mtg_engine::state::GameState;
use mtg_engine::triggers::Triggered;
use mtg_engine::zones::Zone;
use serde_json::{Value, json};

use super::Scribe;

/// Above this much damage the amount before the effects is not looked for.
const MOST: u32 = 400;

/// The permanents with an ability `holds` is true of.
fn with(state: &GameState, holds: impl Fn(ObjectId, &Ability) -> bool) -> Vec<ObjectId> {
    (state.objects())
        .filter(|object| object.zone() == Zone::Battlefield)
        .map(mtg_engine::object::GameObject::id)
        .filter(|id| {
            abilities_of(state, *id)
                .iter()
                .any(|(_, body)| holds(*id, body))
        })
        .collect()
}

/// The same damage with another amount.
fn dealing(event: &Event, much: u32) -> Event {
    let mut event = event.clone();
    if let Event::DamageDealt { amount, .. } = &mut event {
        *amount = much;
    }
    event
}

/// The amount dealt when `event` is proposed in `state`; none when a player has to answer first or nothing is dealt.
fn dealt(state: &GameState, event: Event) -> Option<u32> {
    let Event::DamageDealt { source, target, .. } = event else {
        return None;
    };
    let Ok(Processed::Events(events)) = process(state, vec![event], &[]) else {
        return None;
    };
    events.iter().find_map(|event| match event {
        Event::DamageDealt {
            source: from,
            target: to,
            amount,
            ..
        } if *from == source && *to == target => Some(*amount),
        _ => None,
    })
}

/// What a target has to be, as a card says it: "target creature an opponent controls".
fn target_words(target: &TargetSpec) -> Option<String> {
    let rules = json!({ "Spell": {
        "targets": [target],
        "effects": [{ "DealDamage": { "to": { "Target": 0 }, "amount": 1 } }],
    } });
    let words = rules_words(&serde_json::from_value(rules).ok()?)?;
    let (_, aimed) = words.split_once(" damage to ")?;
    Some(aimed.trim_end_matches('.').to_owned())
}

impl Scribe {
    /// The effects that changed the damage of `event`, with the amount it would have been: " (3 before Furnace of
    /// Rath)". With several such effects every one that is there is named.
    pub(super) fn changed_damage(&self, state: &GameState, event: &Event) -> Option<String> {
        let Event::DamageDealt { amount, .. } = event else {
            return None;
        };
        let changes = |_: ObjectId, body: &Ability| {
            matches!(
                body,
                Ability::Replacement {
                    when: ReplaceWhen::Damage { .. },
                    by: ReplaceBy::Multiply(_) | ReplaceBy::Add(_),
                    ..
                }
            )
        };
        let by = with(state, changes);
        if by.is_empty() || *amount > MOST {
            return None;
        }
        let before = (1..*amount)
            .rev()
            .find(|less| dealt(state, dealing(event, *less)) == Some(*amount));
        let Some(before) = before else {
            // The order of several effects is asked of a player, so the amount before them is not known here.
            let asked = by.len() > 1 && dealt(state, event.clone()).is_none();
            return asked.then(|| format!(" (effects on damage: {})", self.names_of(by)));
        };
        Some(format!(" ({before} before {})", self.names_of(by)))
    }

    /// The permanents that made an ability trigger once more for the event it has just triggered on.
    pub(super) fn again(&mut self, state: &GameState, triggered: &Triggered) -> String {
        let last = self.last_trigger.replace(triggered.clone());
        if last.as_ref() != Some(triggered) {
            return String::new();
        }
        let by = with(state, |id, body| {
            let Ability::Rule { .. } = body else {
                return false;
            };
            let rule = serde_json::to_value(body).unwrap_or(Value::Null);
            let Some(again) = rule.pointer("/Rule/rule/TriggerAgain") else {
                return false;
            };
            // A rule that names the permanents says itself whose they are.
            again.get("source").is_some() || controller_of(state, id) == Some(triggered.controller)
        });
        if by.is_empty() {
            return " (once more)".to_owned();
        }
        format!(" (once more, by {})", self.names_of(by))
    }

    /// What the targets of an ability have to be when none was chosen: " (nothing taken as “target creature”)".
    pub(super) fn aims(rules: &Ability) -> Option<String> {
        let targets = match rules {
            Ability::Triggered { targets, .. }
            | Ability::Activated { targets, .. }
            | Ability::Loyalty { targets, .. }
            | Ability::Spell { targets, .. } => targets,
            _ => return None,
        };
        let words: Vec<String> = targets.iter().filter_map(target_words).collect();
        (!words.is_empty()).then(|| format!("“{}”", words.join("”, “")))
    }
}
