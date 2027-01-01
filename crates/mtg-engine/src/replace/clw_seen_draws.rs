//! The draws of one instruction happen one after another (CR 121.2): a player asked what happens to a later draw holds the
//! cards of the earlier ones. The batch is folded once its questions are answered, so what the earlier draws give the
//! player is shown to them before the question, and logged once.

use mtg_core::ids::ObjectId;

use super::{Item, Pass};
use crate::decision::Decision;
use crate::events::Event;
use crate::library::LibraryLooked;
use crate::state::GameState;
use crate::zones::Zone;

impl Pass<'_> {
    /// What the player asked about the draw under way has learned from the slots before it and has not been shown yet: the
    /// cards they put into the hand, and what they revealed.
    pub(super) fn clw_seen_before(&self, decision: &Decision) -> Vec<Event> {
        let at = self.clw_at.min(self.slots.len());
        let draws = self.slots.get(at).is_some_and(|slot| is_draw(&slot.item));
        let Some(after) = draws.then(|| self.lg1_before_draw(at)).flatten() else {
            return Vec::new();
        };
        let revealed = self.slots[..at].iter().filter_map(|slot| match &slot.item {
            Item::One(event @ Event::Revealed(shown)) if !shown.cards.is_empty() => {
                Some(event.clone())
            }
            _ => None,
        });
        let mut seen: Vec<Event> = revealed
            .filter(|event| !self.state.r5504_seen(event))
            .collect();
        let player = decision.player;
        let hand = Zone::Hand(player);
        let cards: Vec<ObjectId> = (after.zone(hand).iter().copied())
            .filter(|card| !self.state.zone(hand).contains(card))
            .filter(|card| !self.state.r5504_seen(&looked(player, vec![*card])))
            .collect();
        if !cards.is_empty() {
            seen.push(looked(player, cards));
        }
        seen
    }
}

fn looked(player: mtg_core::ids::PlayerId, cards: Vec<ObjectId>) -> Event {
    Event::LibraryLooked(LibraryLooked { player, cards })
}

const fn is_draw(item: &Item) -> bool {
    matches!(item, Item::One(event) if super::is_draw_event(event))
}

/// The batch of draws without the reveals that were logged before a question about a later draw.
pub(super) fn without_seen(state: &GameState, events: &mut Vec<Event>) {
    events.retain(|event| !matches!(event, Event::Revealed(_)) || !state.r5504_seen(event));
}

#[cfg(test)]
mod tests {
    //! Goal: a reveal logged before the question about a later draw is not logged a second time with the batch, and one
    //! nobody has seen is.

    use mtg_core::ids::PlayerId;
    use rstest::rstest;

    use super::{looked, without_seen};
    use crate::events::Event;
    use crate::fixtures::{creature, state};
    use crate::library::Revealed;
    use crate::object::ObjectRef;
    use crate::resolve::Shown;
    use crate::zones::Zone;

    #[rstest]
    #[case::shown_to_all(true, true, 1)]
    #[case::shown_to_one_seat(true, false, 2)]
    #[case::not_shown(false, true, 2)]
    fn a_reveal_is_logged_once(#[case] shown: bool, #[case] to_all: bool, #[case] left: usize) {
        let mut state = state(
            vec![vec![creature("Bear", 2, 2)], vec![]],
            vec![vec![], vec![]],
        );
        let player = PlayerId(0);
        let card = state.zone(Zone::Hand(player))[0];
        if shown {
            let card: ObjectRef = state.object(card).unwrap().reference();
            let to = (!to_all).then_some(player);
            state.r5504_looked.push(Shown { to, card });
        }
        let cards = vec![card];
        let mut events = vec![
            Event::Revealed(Revealed {
                player,
                cards: cards.clone(),
            }),
            looked(player, cards),
        ];
        without_seen(&state, &mut events);
        assert_eq!(events.len(), left);
    }
}
