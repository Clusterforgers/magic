//! Pairs of triggers about either side of a fight, beyond those of `either_way_pairs`: the step waits until end of combat
//! ("Whenever ~ blocks or becomes blocked by a non-Wall creature, destroy that creature at end of combat.") or the
//! fighter is the creature the permanent is attached to ("Whenever enchanted creature blocks or becomes blocked by a
//! creature, the other creature gains first strike until end of turn.").

use crate::seek::Seek as _;
use serde_json::{Value, json};

use super::either_way_pairs::same_but_dealer;
use super::render::written_variants;
use super::selectors::{Form, phrase_text};
use super::triggers::article;
use crate::ability::Ability;
use crate::refs::{Pred, Ref, Selector};
use crate::trigger::TriggerPattern;
use mtg_core::card::CardType;

/// The wordings of two triggers as one sentence: `named` is the block of the other creature (`Triggering`), `dealt` the
/// block by it (`Dealer`).
pub(super) fn clread11_fight_texts(named: &Ability, dealt: &Ability) -> Vec<String> {
    let (
        Ability::Triggered {
            when:
                TriggerPattern::BecomesBlocked {
                    what: kind,
                    by: fighter,
                    once: false,
                },
            intervening_if: None,
            limit: None,
            from,
            ..
        },
        Ability::Triggered {
            when:
                TriggerPattern::BecomesBlocked {
                    what: fighter_again,
                    by: kind_again,
                    once: false,
                },
            intervening_if: None,
            limit: None,
            from: from_again,
            ..
        },
    ) = (named, dealt)
    else {
        return Vec::new();
    };
    if from != from_again
        || kind != kind_again
        || fighter != fighter_again
        || !same_but_dealer(named, dealt)
    {
        return Vec::new();
    }
    let fighters = fighters(fighter);
    let Some((stand, later)) = plain(named) else {
        return Vec::new();
    };
    // The fighter's own immediate steps are the other module's.
    if fighters.is_empty() || (!later && fighters == ["~"]) {
        return Vec::new();
    }
    let Some(phrase) = phrase_text(kind, Form::Subject) else {
        return Vec::new();
    };
    let against = format!("{} {phrase}", article(&phrase));
    let mut texts = Vec::new();
    for text in written_variants(&stand) {
        let Some((head, body)) = text.cut_once(" attacks, ") else {
            continue;
        };
        if !head.starts_with("Whenever ") {
            continue;
        }
        let body = if later {
            // One step waits; a second sentence would not.
            match body.strip_suffix('.').filter(|step| !step.contains(". ")) {
                Some(step) => format!("{step} at end of combat."),
                None => continue,
            }
        } else {
            body.to_owned()
        };
        for other in ["that creature", "the other creature"] {
            let said = called(&body, other);
            for fighter in &fighters {
                let text =
                    format!("Whenever {fighter} blocks or becomes blocked by {against}, {said}");
                if !texts.contains(&text) {
                    texts.push(text);
                }
            }
        }
    }
    texts
}

/// What the print calls the creature whose fights the pair is about; empty for any other creature.
fn fighters(fighter: &Selector) -> Vec<&'static str> {
    match fighter.0.as_slice() {
        _ if *fighter == Selector::this() => vec!["~"],
        [Pred::Is(Ref::Attached)] | [Pred::Type(CardType::Creature), Pred::Is(Ref::Attached)] => {
            vec!["enchanted creature", "equipped creature"]
        }
        _ => Vec::new(),
    }
}

/// The trigger as one on an attack of a creature, which the writers call "it" as the event's creature here, and whether
/// its steps wait until end of combat.
fn plain(named: &Ability) -> Option<(Ability, bool)> {
    let mut stand = named.clone();
    if let Ability::Triggered { when, .. } = &mut stand {
        *when = TriggerPattern::Attacks {
            what: Selector(vec![Pred::Type(CardType::Creature)]),
        };
    }
    let mut value = serde_json::to_value(&stand).ok()?;
    let effects = value.pointer_mut("/Triggered/effects")?;
    let Some(waiting) = at_end_of_combat(effects) else {
        return (!effects.to_string().contains("\"DelayedTrigger\"")).then_some((stand, false));
    };
    *effects = waiting;
    Some((serde_json::from_value(value).ok()?, true))
}

/// The steps that wait until end of combat, on the event's creature, when the trigger does nothing but name it and wait.
fn at_end_of_combat(effects: &Value) -> Option<Value> {
    let [bind, wait] = effects.as_array()?.as_slice() else {
        return None;
    };
    let bind = bind.get("Bind")?;
    let wait = wait.get("DelayedTrigger")?.as_object()?;
    let only = wait
        .keys()
        .all(|key| ["when", "effects", "this_turn"].contains(&key.as_str()));
    let ends = wait.get("when")? == &json!({ "StepBegins": { "step": "EndCombat" } });
    if !only || !ends || bind.get("what")? != "Triggering" {
        return None;
    }
    let mut steps = wait.get("effects")?.clone();
    let named = json!({ "Bound": bind.get("as")? });
    name_event(&mut steps, &named);
    (!steps.to_string().contains("\"Bound\"")).then_some(steps)
}

/// Names the event's creature wherever the steps name what it was bound to.
fn name_event(value: &mut Value, named: &Value) {
    if value == named {
        *value = json!("Triggering");
        return;
    }
    match value {
        Value::Array(items) => items.iter_mut().for_each(|item| name_event(item, named)),
        Value::Object(fields) => fields.values_mut().for_each(|item| name_event(item, named)),
        _ => {}
    }
}

/// The steps with the event's creature called `other` where they say "it".
fn called(body: &str, other: &str) -> String {
    let body = body
        .strip_prefix("it ")
        .map_or_else(|| body.to_owned(), |rest| format!("{other} {rest}"));
    body.swap_all(" it.", &format!(" {other}."))
        .swap_all(" it ", &format!(" {other} "))
        .swap_all("that creature", other)
}
