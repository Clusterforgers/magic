//! What is away for a while: the permanents a trigger that waits brings back (Eerie Interlude, Flickerwisp).

use std::collections::BTreeSet;

use mtg_cards::ability::Ability;
use mtg_cards::effect::{Destination, Effect};
use mtg_cards::refs::Ref;
use mtg_core::ids::PlayerId;
use mtg_engine::choose::Target;
use mtg_engine::zones::Zone;

use super::eval::permanent_value;
use super::knobs::{Rule, follows};
use super::rules;
use super::seen::Seen;

/// The share of its worth a permanent on its way back has: it misses the turn, and enters again.
const SHARE: f64 = 0.9;

/// What the cards in exile that come back to the battlefield under `player` are worth.
pub fn worth(seen: &Seen<'_>, player: PlayerId) -> f64 {
    if !follows(Rule::Away) {
        return 0.0;
    }
    let state = seen.state();
    let mut worth = 0.0;
    for trigger in state.delayed() {
        let Ability::Triggered { effects, .. } = trigger.rules() else {
            continue;
        };
        // One name for each way it comes back ("if it enters as a creature").
        let names: BTreeSet<_> = rules::each(effects)
            .into_iter()
            .filter_map(brings_back)
            .collect();
        let bound = names
            .iter()
            .filter_map(|name| trigger.bindings().get(*name));
        for card in bound.flatten() {
            let Target::Object(card) = card else { continue };
            let theirs = state.object(card.id).is_some_and(|object| {
                object.zone() == Zone::Exile
                    && object.counter() == card.counter
                    && object.owner() == player
            });
            if theirs && let Some(body) = seen.away(card.id, player) {
                worth += SHARE * permanent_value(&body);
            }
        }
    }
    worth
}

/// The name of the cards that `effect` puts onto the battlefield under their owners.
fn brings_back(effect: &Effect) -> Option<&String> {
    match effect {
        Effect::Move {
            what: Ref::Bound(name),
            to: Destination::Battlefield { under: None, .. },
            ..
        } => Some(name),
        _ => None,
    }
}
