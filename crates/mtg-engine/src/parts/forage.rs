//! Foraging as a cost: the payer exiles three cards from their graveyard or sacrifices a Food they control. The pick is
//! either one Food or three cards of the graveyard, nothing else.

use mtg_cards::refs::{Pred, Selector};
use mtg_core::card::Subtype;
use mtg_core::ids::ObjectId;

use super::Payer;
use crate::events::Event;
use crate::state::GameState;
use crate::zones::Zone;

/// The cards a forage exiles.
pub(super) const CARDS: usize = 3;

fn food() -> Selector {
    Selector(vec![Pred::Subtype(Subtype("Food".to_owned()))])
}

/// The Foods the payer controls.
pub(super) fn foods(payer: &Payer<'_>) -> Vec<ObjectId> {
    super::sacrifice::candidates(payer, &food())
}

/// The cards in the payer's graveyard.
pub(super) fn cards(payer: &Payer<'_>) -> Vec<ObjectId> {
    super::exile::candidates(payer, &Selector::default())
}

/// The Foods, and the graveyard when it holds enough cards to be exiled: what the player may choose between.
pub(super) fn candidates(payer: &Payer<'_>) -> Vec<ObjectId> {
    let mut found = foods(payer);
    let graveyard = cards(payer);
    if graveyard.len() >= CARDS {
        found.extend(graveyard);
    }
    found
}

fn in_graveyard(state: &GameState, id: ObjectId) -> bool {
    state
        .object(id)
        .is_some_and(|object| state.zone(Zone::Graveyard(object.owner())).contains(&id))
}

/// Whether `picked` is one Food, or three cards of the graveyard.
pub(super) fn valid(state: &GameState, picked: &[ObjectId]) -> bool {
    match picked {
        [one] => !in_graveyard(state, *one),
        many => many.len() == CARDS && many.iter().all(|id| in_graveyard(state, *id)),
    }
}

/// The fewest and the most objects a forage takes from `candidates`: one Food, three cards, or either.
pub(super) fn bounds(state: &GameState, candidates: &[ObjectId]) -> (u32, u32) {
    let three = u32::try_from(CARDS).unwrap_or(u32::MAX);
    let is_card = |id: &ObjectId| in_graveyard(state, *id);
    match (
        candidates.iter().any(|id| !is_card(id)),
        candidates.iter().any(is_card),
    ) {
        (true, false) => (1, 1),
        (false, _) => (three, three),
        (true, true) => (1, three),
    }
}

/// Whether the player has nothing to choose between: a single Food and no graveyard to exile, or the three cards.
pub(super) fn alone(state: &GameState, candidates: &[ObjectId]) -> bool {
    let cards = candidates
        .iter()
        .filter(|id| in_graveyard(state, **id))
        .count();
    let foods = candidates.len() - cards;
    (foods == 1 && cards == 0) || (foods == 0 && cards == CARDS)
}

/// What a mana ability's forage takes when the mana planner pays it: a Food sacrificed while the payer has one (`true`,
/// one of the Foods), else three cards of their graveyard exiled (`false`, the cards); `None` when they can do neither.
pub(crate) fn dk27_planned(payer: &Payer<'_>) -> Option<(bool, usize, Vec<ObjectId>)> {
    let foods = foods(payer);
    if !foods.is_empty() {
        return Some((true, 1, foods));
    }
    let graveyard = cards(payer);
    (graveyard.len() >= CARDS).then_some((false, CARDS, graveyard))
}

/// What the question asks.
pub(super) fn text() -> String {
    "Forage: sacrifice a Food or exile three cards from your graveyard.".to_owned()
}

/// A card in the graveyard is exiled, a Food is sacrificed.
pub(super) fn event(state: &GameState, object: ObjectId) -> Option<Event> {
    if in_graveyard(state, object) {
        super::exile::event(state, object)
    } else {
        super::sacrifice::event(state, object)
    }
}

#[cfg(test)]
mod tests {
    //! Goal: a forage asks for one Food when only Foods can pay, for three cards when only the graveyard can, and for one to three objects when both can.
    use std::sync::Arc;

    use mtg_cards::CardDefinition;
    use mtg_core::card::CardType;
    use mtg_core::ids::PlayerId;
    use rstest::rstest;

    use super::*;
    use crate::fixtures::{creature, state};
    use crate::fold::apply_event;

    #[rstest]
    #[case::foods_alone(2, 0, (1, 1))]
    #[case::many_foods(5, 0, (1, 1))]
    #[case::cards_alone(0, 4, (3, 3))]
    #[case::both(2, 3, (1, 3))]
    fn a_forage_asks_for_what_can_pay(
        #[case] foods: usize,
        #[case] cards: usize,
        #[case] expected: (u32, u32),
    ) {
        let me = PlayerId(0);
        let food = Arc::new(
            CardDefinition::new("Food")
                .with_type(CardType::Artifact)
                .with_subtype("Food"),
        );
        let hand = (0..cards)
            .map(|n| creature(&format!("Bear {n}"), 2, 2))
            .collect();
        let mut game = state(vec![hand, vec![]], vec![vec![food; foods], vec![]]);
        for object in game.zone(Zone::Hand(me)).to_vec() {
            apply_event(
                &mut game,
                &Event::ZoneChanged {
                    object,
                    from: Zone::Hand(me),
                    to: Zone::Graveyard(me),
                    cause: crate::events::ZoneCause::Moved,
                },
            )
            .unwrap();
        }
        let mut candidates = game.zone(Zone::Battlefield).to_vec();
        candidates.extend(game.zone(Zone::Graveyard(me)));
        assert_eq!(bounds(&game, &candidates), expected);
    }
}
