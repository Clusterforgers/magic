//! The counters that damage gives in one batch are put by the controllers of its sources (CR 120.3b, 120.3d): each of
//! those players is the cause of the counters they put, for "whenever you put one or more counters".

use mtg_core::ids::PlayerId;

use super::CausedBy;
use crate::events::Event;

/// The events of a batch that one cause caused.
pub(super) type Caused = (CausedBy, Vec<Event>);

/// The batch without the counters that other players than its cause put, and those counters by the player who puts them;
/// none when the cause of the batch puts them all.
pub(super) fn by_putter(
    caused: Option<CausedBy>,
    events: &[Event],
) -> Option<(Vec<Event>, Vec<Caused>)> {
    let own = caused?.player;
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
        match (event, putter.filter(|player| *player != own)) {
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
