//! cza: two triggers the card prints as one sentence, "whenever ~ blocks or becomes blocked by a creature, ...": each is
//! asked on its own for the sentence with its one event.

use serde_json::Value;

use super::clx_toward::clx_says;
use super::render::written_variants;
use super::tokens::same_written_text;
use crate::ability::Ability;
use crate::refs::Selector;
use crate::trigger::TriggerPattern;

/// Two events of one sentence, and each of them alone.
const EITHER: [(&str, &str, &str); 6] = [
    (
        " blocks or becomes blocked by ",
        " blocks ",
        " becomes blocked by ",
    ),
    (" attacks or blocks,", " attacks,", " blocks,"),
    (" enters or attacks,", " enters,", " attacks,"),
    (" enters or dies,", " enters,", " dies,"),
    (" attacks or dies,", " attacks,", " dies,"),
    (
        " enters or leaves the battlefield,",
        " enters,",
        " leaves the battlefield,",
    ),
];

/// The sentence of either event alone, when the clause names two.
fn alone(clause: &str) -> Option<[String; 2]> {
    EITHER.iter().find_map(|(both, one, two)| {
        let (head, rest) = clause.split_once(both)?;
        // The event is what the clause begins with: no other step or quoted ability stands before it.
        let event = head.starts_with("Whenever ") || head.starts_with("When ");
        let first = event && !head.contains([',', '.', '"', ':']);
        first.then(|| [format!("{head}{one}{rest}"), format!("{head}{two}{rest}")])
    })
}

/// Whether the clause says "that creature" of the card itself: an event about the card alone has it as its object, and
/// the print calls it "it" or by its name.
pub fn cza_calls_itself_that(ability: &Ability, clause: &str) -> bool {
    let Ability::Triggered { when, effects, .. } = ability else {
        return false;
    };
    let alone = match when {
        TriggerPattern::BecomesBlocked { what, .. }
        | TriggerPattern::Attacks { what }
        | TriggerPattern::ZoneChange { what, .. } => *what == Selector::this(),
        _ => false,
    };
    let mut steps = serde_json::to_value(effects).unwrap_or_default();
    let mut given = Vec::new();
    without_given(&mut steps, &mut given);
    if given.iter().any(|ability| {
        let mut quoted = clause.split('"').skip(1).step_by(2);
        quoted.any(|text| cza_calls_itself_that(ability, text))
    }) {
        return true;
    }
    let steps = steps.to_string();
    let clause: String = clause.split('"').step_by(2).collect();
    // What a later trigger or a loop is about is another object.
    alone
        && !steps.contains("\"DelayedTrigger\"")
        && !steps.contains("\"Reflexive\"")
        && ["what", "affected", "on", "of"]
            .iter()
            .any(|key| steps.contains(&format!("\"{key}\":\"Triggering\"")))
        && !clause.contains("target ")
        && clause.contains("that creature")
}

/// Moves the abilities the steps give out of them: "that creature" in quotes is what the given ability is about.
fn without_given(steps: &mut Value, given: &mut Vec<Ability>) {
    match steps {
        Value::Array(items) => (items.iter_mut()).for_each(|item| without_given(item, given)),
        Value::Object(map) => {
            let listed = match map.remove("abilities") {
                Some(Value::Array(items)) => items,
                _ => Vec::new(),
            };
            let taken = listed.into_iter().chain(map.remove("GrantAbility"));
            given.extend(taken.filter_map(|ability| serde_json::from_value(ability).ok()));
            (map.values_mut()).for_each(|item| without_given(item, given));
        }
        _ => {}
    }
}

/// Whether a clause is a wording of two triggers together, one for each event it names.
pub fn cza_pair_says(first: &Ability, second: &Ability, clause: &str) -> bool {
    let free = |ability: &Ability| matches!(ability, Ability::Triggered { limit: None, .. });
    let Some([one, two]) = alone(clause).filter(|_| free(first) && free(second)) else {
        return false;
    };
    let says = |ability: &Ability, text: &str| {
        !cza_calls_itself_that(ability, text)
            && (written_variants(ability)
                .iter()
                .any(|written| same_written_text(written, text))
                || clx_says(ability, text))
    };
    (says(first, &one) && says(second, &two)) || (says(first, &two) && says(second, &one))
}
