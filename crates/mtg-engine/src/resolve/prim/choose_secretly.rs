//! `Effect::ChooseObjectsSecretly`: each player the effect names chooses one of the objects face down, in turn order from
//! the active player (CR 101.4); the choices are revealed together once the last is made, and bound under one name.

use mtg_cards::effect::Effect;
use mtg_core::ids::ObjectId;

use super::choose::candidates_of;
use super::wrong_effect;
use crate::choose::{ChoiceOption, OptionChooser, Optioned, Target, pick_options};
use crate::resolve::{Cx, Next, ResolveError, Run};
use crate::wording;

/// Asks each player for one of the objects they choose from; an object two of them chose is bound once.
pub(super) fn run(cx: &Cx<'_>, effect: &Effect) -> Result<Run, ResolveError> {
    let Effect::ChooseObjectsSecretly { who, from, bind } = effect else {
        return Err(wrong_effect("ChooseObjectsSecretly"));
    };
    let named = cx.scope.players(who)?;
    let first = cx.state().active_player().unwrap_or(cx.scope.controller);
    let mut players = cx.state().turn_order_from(first);
    players.retain(|player| named.contains(player));
    let (candidates, own) = candidates_of(cx, from, &players)?;
    let own: Vec<Vec<ObjectId>> = own
        .iter()
        .map(|mine| {
            mine.iter()
                .filter_map(|t| t.object())
                .map(|o| o.id)
                .collect()
        })
        .collect();
    let choosers: Vec<OptionChooser> = players
        .iter()
        .zip(&own)
        .map(|(player, mine)| OptionChooser {
            player: *player,
            options: mine
                .iter()
                .copied()
                .map(ChoiceOption::SecretObject)
                .collect(),
            text: wording::choose_objects(from, 1, 1),
        })
        .collect();
    let mut chosen: Vec<Target> = Vec::new();
    if own.iter().any(|mine| !mine.is_empty()) {
        match pick_options(cx, &choosers)? {
            Optioned::Ask(decision) => return Ok(Run::Ask(decision)),
            Optioned::Done(taken) => {
                for (player, index) in taken {
                    let picked = (players.iter().zip(&own))
                        .find(|(one, _)| **one == player)
                        .and_then(|(_, mine)| mine.get(index));
                    let found = candidates
                        .iter()
                        .find(|t| t.object().is_some_and(|o| Some(&o.id) == picked));
                    if let Some(target) = found
                        && !chosen.contains(target)
                    {
                        chosen.push(*target);
                    }
                }
            }
        }
    }
    Ok(Run::Done {
        events: Vec::new(),
        bound: vec![(bind.clone(), chosen)],
        snapshots: Vec::new(),
        next: Next::Sibling,
    })
}
