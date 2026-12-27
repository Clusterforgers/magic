//! Picks of a cost whose cards must be alike as a set: "two nonland cards with the same name", "two cards from your hand
//! that share a color".

use mtg_cards::cost::Alike;
use mtg_core::color::{Color, ColorSet};
use mtg_core::ids::ObjectId;

use crate::state::GameState;

/// The name of a card, none for a face-down one or one that is gone.
fn r5518_name(state: &GameState, id: ObjectId) -> Option<&str> {
    state
        .object(id)
        .filter(|object| object.face_down().is_none())
        .map(|object| object.card().name.as_str())
}

/// The colors of a card as it is now, none for one that is gone.
fn r5518_colors(state: &GameState, id: ObjectId) -> ColorSet {
    crate::characteristics::characteristics(state, id)
        .map_or(ColorSet::default(), |chars| chars.colors)
}

/// The cards of each creature type found among `cards` (a changeling has every one).
fn r6012_groups(state: &GameState, cards: &[ObjectId]) -> Vec<Vec<ObjectId>> {
    let held: Vec<(Vec<mtg_core::card::Subtype>, bool)> = cards
        .iter()
        .map(|id| crate::characteristics::creature_types(state, *id))
        .collect();
    let of = |wanted: Option<&mtg_core::card::Subtype>| -> Vec<ObjectId> {
        let has = |(types, all): &(Vec<mtg_core::card::Subtype>, bool)| {
            *all || wanted.is_some_and(|kind| types.contains(kind))
        };
        let both = cards.iter().zip(&held);
        both.filter(|(_, held)| has(held))
            .map(|(id, _)| *id)
            .collect()
    };
    // The changelings alone, for a set of nothing else.
    let kinds = held.iter().flat_map(|(types, _)| types.iter());
    std::iter::once(of(None))
        .chain(kinds.map(|kind| of(Some(kind))))
        .collect()
}

/// The card types of a card or permanent as it is now, none for one that is gone.
fn r702_types(state: &GameState, id: ObjectId) -> mtg_core::card::CardTypes {
    crate::characteristics::characteristics(state, id)
        .map_or(mtg_core::card::CardTypes::default(), |chars| chars.types)
}

/// The cards of `cards` that are alike as `alike` says, a group for each name, color, type or owner.
fn groups(state: &GameState, cards: &[ObjectId], alike: Alike) -> Vec<Vec<ObjectId>> {
    let those = |test: &dyn Fn(ObjectId) -> bool| -> Vec<ObjectId> {
        cards.iter().copied().filter(|id| test(*id)).collect()
    };
    match alike {
        Alike::SameName => cards
            .iter()
            .filter_map(|first| r5518_name(state, *first))
            .map(|name| those(&|id| r5518_name(state, id) == Some(name)))
            .collect(),
        Alike::ShareColor => Color::ALL
            .into_iter()
            .map(|color| those(&|id| r5518_colors(state, id).contains(color)))
            .collect(),
        Alike::R6012ShareCreatureType => r6012_groups(state, cards),
        Alike::R702ShareCardType => crate::choose::values::CARD_TYPES
            .into_iter()
            .map(|kind| those(&|id| r702_types(state, id).contains(kind)))
            .collect(),
        Alike::R112SameOwner => cards
            .iter()
            .filter_map(|first| r112_owner(state, *first))
            .map(|owner| those(&|id| r112_owner(state, id) == Some(owner)))
            .collect(),
    }
}

/// Whether `cards` are alike as `alike` says: all of one name, or all of one color among them.
pub(super) fn r5518_alike(state: &GameState, cards: &[ObjectId], alike: Alike) -> bool {
    r5518_has_set(state, cards, cards.len(), alike)
}

/// Whether `count` of the `candidates` can be picked alike.
pub(super) fn r5518_has_set(
    state: &GameState,
    candidates: &[ObjectId],
    count: usize,
    alike: Alike,
) -> bool {
    count == 0 || set(state, candidates, count, alike).is_some()
}

/// The first `count` of the `candidates` that are alike, those that stand first taken first.
pub(super) fn set(
    state: &GameState,
    candidates: &[ObjectId],
    count: usize,
    alike: Alike,
) -> Option<Vec<ObjectId>> {
    groups(state, candidates, alike)
        .into_iter()
        .filter(|group| group.len() >= count)
        .map(|group| group.into_iter().take(count).collect::<Vec<ObjectId>>())
        .min_by_key(|group| {
            group
                .iter()
                .filter_map(|id| candidates.iter().position(|candidate| candidate == id))
                .max()
        })
}

/// Leaves the `candidates` that are in some set of `count` alike: no other can be picked.
pub(super) fn keep_in_sets(
    state: &GameState,
    candidates: &mut Vec<ObjectId>,
    count: usize,
    alike: Alike,
) {
    let held: std::collections::BTreeSet<ObjectId> = groups(state, candidates, alike)
        .into_iter()
        .filter(|group| group.len() >= count)
        .flatten()
        .collect();
    if count > 0 {
        candidates.retain(|id| held.contains(id));
    }
}

/// The words a question adds for the set ("with the same name").
pub(super) const fn r5518_words(alike: Alike) -> &'static str {
    match alike {
        Alike::SameName => " with the same name",
        Alike::ShareColor => " that share a color",
        Alike::R702ShareCardType => " that share a card type",
        Alike::R6012ShareCreatureType => " that share a creature type",
        Alike::R112SameOwner => " from a single graveyard",
    }
}

/// The owner of a card, none for one that is gone: the graveyard it lies in.
fn r112_owner(state: &GameState, id: ObjectId) -> Option<mtg_core::ids::PlayerId> {
    state.object(id).map(crate::object::GameObject::owner)
}
