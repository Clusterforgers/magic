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
    (state.turn_order_from(state.turn().active()).into_iter()).find_map(|player| {
        let cards = state.ce8_graves.get(&player)?;
        let zone = state.zone(Zone::Graveyard(player));
        let there: Vec<ObjectId> = (cards.iter().copied())
            .filter(|id| zone.contains(id))
            .collect();
        (state.is_alive(player) && told_apart(state, &there)).then_some((player, there))
    })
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
