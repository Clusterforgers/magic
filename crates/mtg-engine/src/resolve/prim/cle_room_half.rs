//! `Effect::CleRoomHalf` and `Effect::CleUnlockDoorOf`: a token that is a copy of one half of a Room card picked at
//! random, and the unlocking of a door of the Rooms an effect names (CR 709.5).

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::effect::Effect;
use mtg_core::ids::{ObjectId, PlayerId};

use super::create_token::bound_tokens;
use super::wrong_effect;
use crate::choose::{ChoiceOption, OptionChooser, Optioned, pick_options};
use crate::dk1c5_rooms::dk1c5_door;
use crate::events::Event;
use crate::resolve::{Cx, Next, ResolveError, Run};
use crate::rng::GameRng;
use crate::tokens::TokenCreated;

/// Each player named creates a token that is a copy of one half, the one they choose, of a Room card picked at random
/// for them among the cards of the names the game can resolve; none of them resolving makes no token.
pub(super) fn run(cx: &Cx<'_>, effect: &Effect) -> Result<Run, ResolveError> {
    let Effect::CleRoomHalf { who, from, bind } = effect else {
        return Err(wrong_effect("CleRoomHalf"));
    };
    let state = cx.state();
    let rooms: Vec<&CardDefinition> = from
        .iter()
        .filter_map(|name| state.conjurable.get(name))
        .map(|card| &**card)
        .filter(|card| card.is_room())
        .collect();
    let players: Vec<PlayerId> = cx
        .scope
        .players(who)?
        .into_iter()
        .filter(|player| state.is_alive(*player) && !rooms.is_empty())
        .collect();
    let picked: Vec<(PlayerId, &CardDefinition)> = (state.rng_index()..)
        .zip(players)
        .filter_map(|(index, player)| {
            let at = GameRng::substream(state.seed(), index).index(rooms.len());
            rooms.get(at).map(|room| (player, *room))
        })
        .collect();
    let choosers: Vec<OptionChooser> = picked
        .iter()
        .map(|(player, room)| OptionChooser {
            player: *player,
            options: room
                .faces
                .iter()
                .map(|half| ChoiceOption::Label(half.name.clone()))
                .collect(),
            text: format!("Choose the half of {} to copy.", room.name),
        })
        .collect();
    let halves = match pick_options(cx, &choosers)? {
        Optioned::Ask(decision) => return Ok(Run::Ask(decision)),
        Optioned::Done(taken) => taken,
    };
    let first = state.next_object().get();
    let mut events = Vec::with_capacity(2 * picked.len());
    let mut made = 0;
    for ((player, room), (_, half)) in picked.iter().zip(halves) {
        let Some(definition) = room.cle_half(half) else {
            continue;
        };
        let object = ObjectId(first + made);
        events.push(Event::TokenCreated(TokenCreated {
            object,
            copy_of: None,
            back_up: false,
            controller: *player,
            name: definition.name.clone(),
            tapped: false,
            attacking: None,
            blocking: None,
            definition: Arc::new(definition),
        }));
        // Logs the pick and spends its substream.
        events.push(Event::ChosenAtRandom {
            cards: vec![object],
        });
        made += 1;
    }
    Ok(Run::Done {
        events,
        bound: bound_tokens(bind.as_ref(), first, made),
        snapshots: Vec::new(),
        next: Next::Sibling,
    })
}

/// The controller of the effect unlocks a locked door of each Room named, the one they choose when both are locked; a
/// permanent that is no Room and a Room with every door unlocked are passed over.
pub(super) fn run_unlock(cx: &Cx<'_>, effect: &Effect) -> Result<Run, ResolveError> {
    let Effect::CleUnlockDoorOf { what } = effect else {
        return Err(wrong_effect("CleUnlockDoorOf"));
    };
    let state = cx.state();
    let player = cx.controller();
    let mut locked: Vec<(ObjectId, Vec<(u8, &str)>)> = Vec::new();
    for object in cx.scope.objects(what)? {
        let Some(open) = state.dk1c5_doors(object.id) else {
            continue;
        };
        let doors: Vec<(u8, &str)> = (0..2u8)
            .filter(|door| !open[usize::from(*door)])
            .filter_map(|door| Some((door, dk1c5_door(state, object.id, door)?.name.as_str())))
            .collect();
        if !doors.is_empty() && locked.iter().all(|(seen, _)| *seen != object.id) {
            locked.push((object.id, doors));
        }
    }
    let choosers: Vec<OptionChooser> = locked
        .iter()
        .map(|(_, doors)| OptionChooser {
            player,
            options: doors
                .iter()
                .map(|(_, name)| ChoiceOption::Label((*name).to_owned()))
                .collect(),
            text: "Choose a door to unlock.".to_owned(),
        })
        .collect();
    let taken = match pick_options(cx, &choosers)? {
        Optioned::Ask(decision) => return Ok(Run::Ask(decision)),
        Optioned::Done(taken) => taken,
    };
    let events = locked
        .iter()
        .zip(taken)
        .filter_map(|((object, doors), (_, picked))| {
            doors.get(picked).map(|(door, _)| Event::DoorUnlocked {
                object: *object,
                door: *door,
                player,
            })
        })
        .collect();
    Ok(Run::events(events))
}
