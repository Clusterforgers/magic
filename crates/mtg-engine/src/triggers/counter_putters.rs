//! The counters that damage gives in one batch are put by the controllers of its sources (CR 120.3b, 120.3d): each of
//! those players is the cause of the counters they put, for "whenever you put one or more counters". The counters a
//! permanent enters with are put on it by its controller, whatever put the permanent there (CR 122.6a).

use mtg_core::ids::{ObjectId, PlayerId};

use super::CausedBy;
use crate::characteristics::controller_of;
use crate::choose::Target;
use crate::events::Event;
use crate::state::GameState;
use crate::zones::Zone;

/// The events of a batch that one cause caused.
pub(super) type Caused = (CausedBy, Vec<Event>);

/// The object this event brings onto the battlefield.
const fn arrival(event: &Event) -> Option<ObjectId> {
    match event {
        Event::ZoneChanged {
            object,
            to: Zone::Battlefield,
            ..
        }
        | Event::Entered { object, .. }
        | Event::LandPlayed { object, .. }
        | Event::SpellResolved { object } => Some(*object),
        Event::TokenCreated(made) => Some(made.object),
        _ => None,
    }
}

/// The batch without the counters that other players than its cause put, and those counters by the player who puts them;
/// none when the cause of the batch puts them all. `post` is the state after the batch.
pub(super) fn by_putter(
    caused: Option<CausedBy>,
    events: &[Event],
    post: &GameState,
) -> Option<(Vec<Event>, Vec<Caused>)> {
    let own = caused.map(|caused| caused.player);
    let mut entered = Vec::new();
    let mut rest = Vec::with_capacity(events.len());
    let mut others: Vec<(PlayerId, Vec<Event>)> = Vec::new();
    let mut putter = None;
    for event in events {
        match event {
            Event::R115CountersPutBy { player } => putter = Some(*player),
            Event::CountersChanged(_) => {}
            // The counters of damage follow it at once.
            _ => putter = None,
        }
        entered.extend(arrival(event));
        let puts = putter.or_else(|| match event {
            Event::CountersChanged(changed) if changed.delta > 0 => match changed.on {
                Target::Object(on) if entered.contains(&on.id) => controller_of(post, on.id),
                _ => None,
            },
            _ => None,
        });
        match (event, puts.filter(|player| Some(*player) != own)) {
            (Event::CountersChanged(_), Some(player)) => {
                match others.iter_mut().find(|(other, _)| *other == player) {
                    Some((_, counters)) => counters.push(event.clone()),
                    None => others.push((player, vec![event.clone()])),
                }
            }
            _ => rest.push(event.clone()),
        }
    }
    if others.is_empty() {
        return None;
    }
    let others = others
        .into_iter()
        .map(|(player, counters)| {
            let caused = CausedBy {
                player,
                object: None,
                activating: None,
                r109_casting: None,
            };
            (caused, counters)
        })
        .collect();
    Some((rest, others))
}

#[cfg(test)]
mod tests {
    //! Goal: counters a permanent enters with are put by its controller, whoever caused the batch or nobody did, one group for each other player; counters taken off, those of a permanent that was there and those of the cause itself stay in the batch.
    use mtg_cards::value::CounterKind;
    use rstest::rstest;

    use super::*;
    use crate::counters::CountersChanged;
    use crate::events::ZoneCause;
    use crate::fixtures::{creature, state};

    /// Seats 0 and 1 have a creature each; the seats in `entering` have theirs enter in the batch, and each gets `delta`
    /// counters. What comes out: the players counters were set apart for, or none.
    #[rstest]
    #[case::own(Some(0), &[0], 2, None)]
    #[case::no_cause(None, &[0], 2, Some(vec![0]))]
    #[case::under_another(Some(0), &[1], 1, Some(vec![1]))]
    #[case::both_no_cause(None, &[0, 1], 1, Some(vec![0, 1]))]
    #[case::both_one_the_cause(Some(1), &[0, 1], 1, Some(vec![0]))]
    #[case::there_before(None, &[], 2, None)]
    #[case::taken_off(None, &[0], -1, None)]
    fn entering_counters_by_their_controller(
        #[case] cause: Option<u64>,
        #[case] entering: &[usize],
        #[case] delta: i32,
        #[case] apart: Option<Vec<u64>>,
    ) {
        let game = state(
            vec![vec![], vec![]],
            vec![vec![creature("Mine", 1, 1)], vec![creature("Theirs", 1, 1)]],
        );
        let permanents = game.zone(Zone::Battlefield).to_vec();
        let moves = entering.iter().map(|seat| Event::ZoneChanged {
            object: permanents[*seat],
            from: Zone::Stack,
            to: Zone::Battlefield,
            cause: ZoneCause::Moved,
        });
        let counters = permanents.iter().map(|id| {
            Event::CountersChanged(CountersChanged {
                on: Target::Object(game.object(*id).unwrap().reference()),
                counter: CounterKind::PlusOnePlusOne,
                delta,
            })
        });
        let events: Vec<Event> = moves.chain(counters).collect();
        let caused = cause.map(|player| CausedBy {
            player: PlayerId(player),
            object: None,
            activating: None,
            r109_casting: None,
        });
        let found = by_putter(caused, &events, &game);
        let players = found.as_ref().map(|(_, others)| {
            others
                .iter()
                .map(|(by, counters)| {
                    assert_eq!(counters.len(), 1);
                    by.player.0
                })
                .collect::<Vec<_>>()
        });
        assert_eq!(players, apart);
        if let Some((rest, others)) = found {
            assert_eq!(rest.len() + others.len(), events.len());
        }
    }
}
