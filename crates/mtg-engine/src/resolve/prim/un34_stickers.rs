//! `Effect::PutSticker` and `Effect::ClaimPrize`: the first player named who is in the game puts a sticker on a
//! permanent they own (CR 123), or claims the prize of the Attraction that is the source.

use mtg_cards::effect::Effect;
use mtg_cards::refs::{Ref, Selector};
use mtg_core::ids::PlayerId;

use super::wrong_effect;
use crate::choose::{ChoiceOption, Questions, Stop};
use crate::events::Event;
use crate::object::{GameObject, ObjectRef};
use crate::resolve::{Cx, LET, Next, ResolveError, Run};
use crate::un34_stickers::{StickerAt, VOWELS, ce6_places, put_events, r114_unused, sticker_text};
use crate::zones::Zone;
use mtg_cards::ability::{Sticker, StickerKind};

/// Puts a sticker on or claims the prize.
pub(super) fn run(cx: &Cx<'_>, effect: &Effect) -> Result<Run, ResolveError> {
    let (who, put) = match effect {
        Effect::PutSticker {
            who,
            on,
            kind,
            up_to,
            r114_free_at_most,
        } => (who, Some((on, *kind, *up_to, r114_free_at_most.as_ref()))),
        Effect::ClaimPrize { who } => (who, None),
        _ => return Err(wrong_effect("PutSticker")),
    };
    let state = cx.state();
    let Some(player) = cx
        .scope
        .players(who)?
        .into_iter()
        .find(|player| state.is_alive(*player))
    else {
        return Ok(Run::events(Vec::new()));
    };
    match put {
        Some((on, kind, up_to, free)) => {
            let free = free
                .map(|most| cx.scope.amount(most))
                .transpose()?
                .map(|most| u32::try_from(most.max(0)).unwrap_or(u32::MAX));
            Stop::settle(put_stickers(cx, player, on, kind, up_to, free))
        }
        None => Ok(Run::events(vec![Event::PrizeClaimed {
            player,
            attraction: cx.scope.source.id,
        }])),
    }
}

/// Whether the player told to put a sticker on has none of the kind left that they can pay for.
pub(super) fn clj2_none_to_put(cx: &Cx<'_>, effect: &Effect) -> Result<bool, ResolveError> {
    let Effect::PutSticker {
        who,
        kind,
        r114_free_at_most: None,
        ..
    } = effect
    else {
        return Ok(false);
    };
    let state = cx.state();
    Ok(!cx.scope.players(who)?.into_iter().any(|player| {
        r114_unused(state, player).iter().any(|(_, sticker)| {
            kind.is_none_or(|kind| sticker.kind() == kind)
                && sticker.tickets() <= tickets(state, player)
        })
    }))
}

/// The player puts stickers on, one at a time: one that must be put when `up_to` is 0, else up to that many, each
/// optional. Each goes on an object of `on` they own (a permanent, or a card in the zone the selector names) and is an
/// unused sticker of the kind they can pay for; with nothing to choose nothing more happens. The unique vowels of the
/// last name sticker put on are kept for `Amount::StickerVowels`.
fn put_stickers(
    cx: &Cx<'_>,
    player: PlayerId,
    on: &Selector,
    kind: Option<StickerKind>,
    up_to: u32,
    free: Option<u32>,
) -> Result<Run, Stop> {
    let state = cx.state();
    let objects: Vec<ObjectRef> = cx
        .scope
        .live_objects(&Ref::Each(on.clone()))?
        .into_iter()
        .filter(|object| object.owner() == player && object.zone() != Zone::Stack)
        .map(GameObject::reference)
        .collect();
    let mut questions = Questions::new(cx);
    let mut events = Vec::new();
    let mut taken: Vec<StickerAt> = Vec::new();
    let mut spent = 0u32;
    let mut vowels = 0u32;
    for round in 0..up_to.max(1) {
        let stickers: Vec<_> = r114_unused(state, player)
            .into_iter()
            .filter(|(at, sticker)| {
                !taken.contains(at)
                    && kind.is_none_or(|kind| sticker.kind() == kind)
                    && match free {
                        Some(most) => sticker.tickets() <= most,
                        None => sticker.tickets() + spent <= tickets(state, player),
                    }
            })
            .collect();
        if objects.is_empty() || stickers.is_empty() {
            break;
        }
        if up_to > 0 {
            let text = if round == 0 {
                "Put a sticker on?".to_owned()
            } else {
                "Put another sticker on?".to_owned()
            };
            if !questions.yes_no(player, text)? {
                break;
            }
        }
        let chosen = if let [only] = objects.as_slice() {
            *only
        } else {
            let from = objects.iter().map(|object| object.id).collect();
            let text = "Choose what you own to put a sticker on.".to_owned();
            let picked = questions.cards(player, from, (1, 1), text)?;
            picked
                .first()
                .and_then(|id| objects.iter().find(|object| object.id == *id))
                .copied()
                .ok_or_else(|| ResolveError::Invalid("nothing was chosen".into()))?
        };
        let options = stickers
            .iter()
            .map(|(at, sticker)| {
                let sheet = state
                    .sticker_sheets(player)
                    .into_iter()
                    .find(|(index, _)| *index == at.sheet)
                    .map_or_else(String::new, |(_, card)| card.name.clone());
                ChoiceOption::Label(format!("{sheet}: {}", sticker_text(sticker)))
            })
            .collect();
        let picked = questions.w9b_option(player, options, "Choose a sticker.".to_owned())?;
        let (at, sticker) = stickers
            .get(picked)
            .ok_or_else(|| ResolveError::Invalid("no sticker was chosen".into()))?;
        if sticker.kind() == StickerKind::Name {
            vowels = sticker.unique_vowels();
        }
        if free.is_none() {
            spent += sticker.tickets();
        }
        taken.push(*at);
        // The player says where in the name the words go (CR 123.6b).
        let after = match sticker {
            Sticker::Name { words, .. } => {
                let options = ce6_places(state, chosen.id, words)
                    .into_iter()
                    .map(ChoiceOption::Label)
                    .collect();
                let text = "Choose where in the name the sticker goes.".to_owned();
                u32::try_from(questions.w9b_option(player, options, text)?).unwrap_or(0)
            }
            _ => 0,
        };
        events.extend(put_events(state, *at, chosen, free.is_none(), after));
    }
    questions.end()?;
    Ok(Run::Done {
        events,
        bound: vec![(format!("{LET}{vowels}:{VOWELS}"), Vec::new())],
        snapshots: Vec::new(),
        next: Next::Sibling,
    })
}

/// The tickets the player holds.
fn tickets(state: &crate::state::GameState, player: PlayerId) -> u32 {
    state
        .player(player)
        .map_or(0, |seat| seat.counters_of(&crate::un34_stickers::ticket()))
}
