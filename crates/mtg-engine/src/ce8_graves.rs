//! Cards put into one graveyard at the same time lie there in the order their owner chooses (CR 404.3). The owner is
//! asked only in a game where a card reads the order of a graveyard ("the top card of your graveyard", "with three or
//! more creature cards above it"); without one the order says nothing and the engine keeps its own.

use mtg_core::ids::{ObjectId, PlayerId};

use crate::answers::Outcome;
use crate::choose::{OrderChoice, OrderOptions};
use crate::decision::{Decision, DecisionKind};
use crate::error::EngineError;
use crate::events::Event;
use crate::state::GameState;
use crate::zones::Zone;

/// The words of the question.
const TEXT: &str = "Put these cards into your graveyard in any order, the top card first.";

/// The cards of each graveyard, by seat; `None` in a game where no card reads the order of a graveyard.
pub(crate) fn lie(state: &GameState) -> Option<Vec<Vec<ObjectId>>> {
    state.possible.ce8_graves.then(|| {
        (state.players().iter())
            .map(|player| state.zone(Zone::Graveyard(player.id())).to_vec())
            .collect()
    })
}

/// The cards a batch put into each graveyard together, when the graveyards held `before`: one event for each graveyard
/// that got two or more cards the order can tell apart.
pub(crate) fn together(state: &GameState, before: &[Vec<ObjectId>]) -> Vec<Event> {
    let mut found = Vec::new();
    for (player, before) in state.players().iter().zip(before) {
        let player = player.id();
        let cards: Vec<ObjectId> = (state.zone(Zone::Graveyard(player)).iter().rev())
            .filter(|id| !before.contains(id))
            .filter(|id| state.object(**id).is_some_and(|card| !card.is_token()))
            .copied()
            .collect();
        if told_apart(state, &cards) {
            found.push(Event::Ce8GraveTogether { player, cards });
        }
    }
    found
}

/// Whether the order of `cards` can matter: two or more of them with different names.
fn told_apart(state: &GameState, cards: &[ObjectId]) -> bool {
    let mut names = (cards.iter()).filter_map(|id| Some(state.object(*id)?.card().name.as_str()));
    names
        .next()
        .is_some_and(|first| names.any(|name| name != first))
}

/// The cards of the first question open, top card first, with their owner: in turn order from the active player.
fn open(state: &GameState) -> Option<(PlayerId, Vec<ObjectId>)> {
    if state.ce8_graves.is_empty() {
        return None;
    }
    (state.turn_order_from(state.turn().active()).into_iter())
        .filter(|player| state.is_alive(*player))
        .find_map(|player| {
            let mut batches = state.ce8_graves.get(&player)?.iter();
            batches.find_map(|cards| Some((player, still_open(state, player, cards)?)))
        })
}

/// The cards of a batch that still lie in the graveyard of `player`, when their order can matter.
fn still_open(state: &GameState, player: PlayerId, cards: &[ObjectId]) -> Option<Vec<ObjectId>> {
    let zone = state.zone(Zone::Graveyard(player));
    let there: Vec<ObjectId> = (cards.iter().copied())
        .filter(|id| zone.contains(id))
        .collect();
    told_apart(state, &there).then_some(there)
}

/// The batches of `player` that still wait for their order.
fn waiting(state: &GameState, player: PlayerId) -> Vec<Vec<ObjectId>> {
    let batches = state.ce8_graves.get(&player).into_iter().flatten();
    batches
        .filter(|cards| still_open(state, player, cards).is_some())
        .cloned()
        .collect()
}

/// Lets the batch `cards` wait for its order after the ones that wait already: each batch is put in order by itself, for
/// the later one lies on top (CR 404.3).
pub(crate) fn wait(state: &mut GameState, player: PlayerId, cards: &[ObjectId]) {
    let mut batches = waiting(state, player);
    batches.push(cards.to_vec());
    state.ce8_graves.insert(player, batches);
}

/// The first batch of `player` that waited is in order.
pub(crate) fn ordered(state: &mut GameState, player: PlayerId) {
    let rest: Vec<_> = waiting(state, player).into_iter().skip(1).collect();
    if rest.is_empty() {
        state.ce8_graves.remove(&player);
    } else {
        state.ce8_graves.insert(player, rest);
    }
}

/// The question of the order, for the first owner who has one open.
pub(crate) fn decision(state: &GameState) -> Option<Decision> {
    let (player, cards) = open(state)?;
    Some(Decision {
        player,
        kind: DecisionKind::OrderCards(OrderOptions {
            source: *cards.first()?,
            cards,
            text: TEXT.to_owned(),
        }),
    })
}

/// The graveyard with the cards in the order `choice` names, or `None` when the question is not of this rule.
pub(crate) fn answer(
    state: &GameState,
    player: PlayerId,
    options: &OrderOptions,
    choice: &OrderChoice,
) -> Option<Result<Outcome, EngineError>> {
    let (owner, cards) = open(state)?;
    if owner != player || cards != options.cards || options.text != TEXT {
        return None;
    }
    if let Err(wrong) = crate::choose::check_order(options, &choice.0) {
        return Some(Err(wrong.into()));
    }
    // The graveyard lies bottom to top.
    let mut chosen = choice.0.iter().rev();
    let order = (state.zone(Zone::Graveyard(player)).iter())
        .filter_map(|id| {
            if cards.contains(id) {
                chosen.next().copied()
            } else {
                Some(*id)
            }
        })
        .collect();
    Some(Ok(Outcome::Events(vec![Event::R111GraveyardOrdered {
        player,
        order,
    }])))
}

#[cfg(test)]
mod tests {
    //! Goal: every batch of cards put into a graveyard before its owner is asked is put in order by itself, first to last, a batch the order says nothing of asks nothing, and each answer orders its own cards alone (CR 404.3).
    use rstest::rstest;

    use super::*;
    use crate::events::ZoneCause;
    use crate::fixtures::{creature, state};
    use crate::fold::apply_event;

    const ME: PlayerId = PlayerId(0);

    /// The names of the graveyard, bottom to top.
    fn graveyard(game: &GameState) -> Vec<String> {
        (game.zone(Zone::Graveyard(ME)).iter())
            .map(|id| game.object(*id).unwrap().card().name.clone())
            .collect()
    }

    #[rstest]
    #[case::one(&["AB"], &["AB"], "BA")]
    #[case::two(&["AB", "CD"], &["AB", "CD"], "BADC")]
    #[case::three(&["AB", "CD", "EFG"], &["AB", "CD", "EFG"], "BADCGFE")]
    #[case::a_batch_of_one_between(&["AB", "C", "DE"], &["AB", "DE"], "BACED")]
    #[case::equal_cards_in_the_first(&["AA", "BC"], &["BC"], "AACB")]
    fn every_batch_is_put_in_order(
        #[case] batches: &[&str],
        #[case] asked: &[&str],
        #[case] end: &str,
    ) {
        let cards = |batch: &&str| {
            (batch.chars())
                .map(|name| creature(&name.to_string(), 1, 1))
                .collect::<Vec<_>>()
        };
        let mut game = state(
            vec![Vec::new(); 2],
            vec![batches.iter().flat_map(cards).collect(), Vec::new()],
        );
        game.possible.ce8_graves = true;
        let mut left = game.zone(Zone::Battlefield).to_vec();
        for batch in batches {
            let before = lie(&game).unwrap();
            for id in left.drain(..batch.len()) {
                let event = Event::ZoneChanged {
                    object: id,
                    from: Zone::Battlefield,
                    to: Zone::Graveyard(ME),
                    cause: ZoneCause::Destroyed,
                };
                apply_event(&mut game, &event).unwrap();
            }
            for event in together(&game, &before) {
                apply_event(&mut game, &event).unwrap();
            }
        }
        for batch in asked {
            let decision = decision(&game).unwrap();
            let DecisionKind::OrderCards(options) = &decision.kind else {
                panic!("an order was expected");
            };
            // Asked top card first; the answer turns the batch round.
            let mut names: Vec<_> = (options.cards.iter())
                .map(|id| game.object(*id).unwrap().card().name.as_str())
                .collect();
            names.sort_unstable();
            assert_eq!(names.concat(), **batch);
            let mut order = options.cards.clone();
            order.reverse();
            let answered = answer(&game, decision.player, options, &OrderChoice(order));
            let Some(Ok(Outcome::Events(events))) = answered else {
                panic!("the order was refused");
            };
            for event in events {
                apply_event(&mut game, &event).unwrap();
            }
        }
        assert_eq!(decision(&game), None);
        assert_eq!(graveyard(&game).concat(), end);
    }
}
