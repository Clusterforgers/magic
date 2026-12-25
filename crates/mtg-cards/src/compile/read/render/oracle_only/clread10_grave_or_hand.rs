//! clread10: a card exiled from a revealed hand or the graveyard of its player (checker only): "Target opponent reveals
//! their hand. You choose a nonland card from that player's graveyard or hand and exile it.", and the leave to cast it
//! after that. The rest of the ability is said as for a card chosen from the hand alone.

use crate::seek::Seek as _;
use serde_json::{Value, json};

use super::twin_json::inner_mut;
use super::w4d_parts::wordings;
use crate::ability::Ability;

/// The leave to cast the card as the writers of a card from a hand say it, and as it is printed here.
const LEAVE: [(&str, &str); 2] = [
    (
        "You may cast the exiled card for as long as that card remains exiled and may spend mana as though it were mana of any color to cast it.",
        "You may cast that card for as long as it remains exiled, and you may spend mana as though it were mana of any color to cast that spell.",
    ),
    (
        "You may cast the exiled card for as long as that card remains exiled.",
        "You may cast that card for as long as it remains exiled.",
    ),
];

/// Adds the wordings of an ability that exiles a card from a hand or a graveyard.
pub(super) fn add(ability: &Ability, texts: &mut Vec<String>) {
    if !matches!(
        ability.effects(),
        [
            crate::effect::Effect::Reveal { .. },
            crate::effect::Effect::Choose { .. },
            ..
        ]
    ) {
        return;
    }
    let Ok(mut value) = serde_json::to_value(ability) else {
        return;
    };
    if from_the_hand_alone(&mut value).is_none() {
        return;
    }
    for text in wordings(&value) {
        let Some((opening, rest)) = text.cut_once(" from it") else {
            continue;
        };
        let Some(rest) = [
            ". Exile that card.",
            ", then exile that card.",
            " and exile that card.",
        ]
        .iter()
        .find_map(|exile| rest.strip_prefix(exile)) else {
            continue;
        };
        let whole = format!("{opening} from that player's graveyard or hand and exile it.");
        let mut said = vec![format!("{whole}{rest}")];
        for (written, printed) in LEAVE {
            if rest.trim_start() == written {
                said.push(format!("{whole} {printed}"));
            }
        }
        for text in said {
            if !texts.contains(&text) {
                texts.push(text);
            }
        }
    }
}

/// Takes the graveyard out of the choice of the second step, when the hand revealed is the hand of that player.
fn from_the_hand_alone(value: &mut Value) -> Option<()> {
    let steps = inner_mut(value)?.get_mut("effects")?.as_array_mut()?;
    let [reveal, choose, exile, ..] = steps.as_mut_slice() else {
        return None;
    };
    let choice = choose.get_mut("Choose")?;
    let picked = json!({"Bound": choice.get("as")?});
    if exile.get("Exile")?.get("what") != Some(&picked) {
        return None;
    }
    let from = choice.get_mut("from")?.get_mut("Each")?.as_array_mut()?;
    let owned = from.iter().find(|part| part.get("OwnedBy").is_some())?;
    if *reveal != json!({"Reveal": {"what": {"Each": [owned, {"In": "Hand"}]}}}) {
        return None;
    }
    let either = json!({"AnyOf": [{"In": "Hand"}, {"In": "Graveyard"}]});
    let place = from.iter_mut().find(|part| **part == either)?;
    *place = json!({"In": "Hand"});
    Some(())
}
