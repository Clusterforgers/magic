//! "Can't draw more than one card each turn" and draws that are replaced: a draw past the limit does not happen and
//! nothing replaces it, while a draw something else took the place of was none, so the next one still counts as the
//! first (rulings of Narset, Parter of Veils).

use mtg_core::ids::PlayerId;

use super::{Item, Pass};
use crate::events::Event;
use crate::rules::ep24_draws_left;
use crate::state::GameState;

/// The player who draws with this event.
const fn drawer(event: &Event) -> Option<PlayerId> {
    match event {
        Event::CardDrawn { player, .. } | Event::DrewFromEmptyLibrary { player } => Some(*player),
        _ => None,
    }
}

/// The events of a batch without the draws past the limits in force.
pub(super) fn capped(state: &GameState, mut events: Vec<Event>) -> Vec<Event> {
    let mut drawn: Vec<PlayerId> = Vec::new();
    events.retain(|event| {
        let Some(player) = drawer(event) else {
            return true;
        };
        let before = drawn.iter().filter(|other| **other == player).count();
        drawn.push(player);
        ep24_draws_left(state, player).is_none_or(|left| before < left)
    });
    events
}

impl Pass<'_> {
    /// Whether the event at `at` is a draw past the limit of its player: the draws before it in the batch are settled.
    pub(super) fn mp3_past_draw_limit(&self, at: usize) -> bool {
        let Item::One(event) = &self.slots[at].item else {
            return false;
        };
        let Some(player) = drawer(event) else {
            return false;
        };
        ep24_draws_left(self.state, player).is_some_and(|left| {
            let before = self.slots[..at]
                .iter()
                .filter(
                    |slot| matches!(&slot.item, Item::One(event) if drawer(event) == Some(player)),
                )
                .count();
            before >= left
        })
    }
}

#[cfg(test)]
mod tests {
    //! Goal: under a limit of draws a turn the draws past it neither happen nor are replaced, a replaced draw uses
    //! none of the limit, and a replacement that makes more draws of one stops at the limit.
    use std::sync::Arc;

    use mtg_cards::CardDefinition;
    use mtg_cards::ability::Ability;
    use mtg_core::card::CardType;
    use rstest::rstest;

    use super::super::{Processed, process};
    use super::*;
    use crate::fixtures::{creature, state};
    use crate::zones::Zone;

    const GAIN: &str = r#"{"Replacement":{"when":{"Draw":{"who":"You"}},"by":{"Instead":[{"GainLife":{"amount":1}}]}}}"#;
    const TWICE: &str = r#"{"Replacement":{"when":{"Draw":{"who":"You"}},"by":{"Multiply":2}}}"#;

    /// What becomes of `asked` draws of seat 0 under a limit of `most` with `rule` in play: draws and life gained.
    #[rstest]
    #[case::no_replacement(None, 1, 3, 1, 0)]
    #[case::none_at_all(None, 0, 3, 0, 0)]
    #[case::every_draw_replaced(Some(GAIN), 1, 3, 0, 3)]
    #[case::none_allowed_none_replaced(Some(GAIN), 0, 3, 0, 0)]
    #[case::doubled_up_to_the_limit(Some(TWICE), 3, 2, 3, 0)]
    #[case::doubled_below_the_limit(Some(TWICE), 5, 2, 4, 0)]
    fn draws_under_a_limit(
        #[case] rule: Option<&str>,
        #[case] most: u32,
        #[case] asked: usize,
        #[case] drawn: usize,
        #[case] gained: usize,
    ) {
        let me = PlayerId(0);
        let limit =
            format!(r#"{{"Rule":{{"rule":{{"DrawLimit":{{"who":"You","most":{most}}}}}}}}}"#);
        let source = std::iter::once(limit.as_str()).chain(rule).fold(
            CardDefinition::new("Source").with_type(CardType::Artifact),
            |card, rule| card.with_rules(serde_json::from_str::<Ability>(rule).unwrap()),
        );
        let mut game = state(
            vec![(0..8).map(|_| creature("Card", 1, 1)).collect(), vec![]],
            vec![vec![Arc::new(source)], vec![]],
        );
        for card in game.zone(Zone::Hand(me)).to_vec() {
            crate::fold::apply_event(
                &mut game,
                &Event::ZoneChanged {
                    object: card,
                    from: Zone::Hand(me),
                    to: Zone::Library(me),
                    cause: crate::events::ZoneCause::Moved,
                },
            )
            .unwrap();
        }
        let proposed = crate::steps::draw(&game, me, asked);
        let Processed::Events(events) = process(&game, proposed, &[]).unwrap() else {
            panic!("nothing is asked");
        };
        let count =
            |wanted: fn(&Event) -> bool| events.iter().filter(|event| wanted(event)).count();
        assert_eq!(
            count(|event| matches!(event, Event::CardDrawn { .. })),
            drawn
        );
        assert_eq!(
            count(|event| matches!(event, Event::LifeGained { .. })),
            gained
        );
    }
}
