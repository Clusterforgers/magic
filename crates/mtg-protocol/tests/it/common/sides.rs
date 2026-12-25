//! What a spectator on a player's side is told, judged against what the seats and the table are told: nothing of a hider's
//! card that the table's own side does not say, everything else as the player there knows it.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};

use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::fold::apply_event;
use mtg_engine::{Event, GameState};
use mtg_protocol::{EventBatch, EventView, HiddenEvent, ProtocolError, StateView, Viewer};
use serde_json::Value;

use crate::hidden_info::leaks;

/// How often a check met something to judge.
#[derive(Debug, Default, Clone, Copy)]
pub struct Judged {
    /// Batches of spectators looked at.
    pub batches: usize,
    /// Times the player of a side was told something of a hider's card that the spectator beside them was not: the leaks
    /// that would be there if the hiding were forgotten.
    pub withheld: usize,
    /// Times a spectator was told something the table's side does not say.
    pub shown: usize,
}

/// How many batches of one test are judged with every set of players who hide, and how many more with one set each, the
/// sets in turn; of what a whole game brings after them, one batch in [`JUDGED_LATER`] is.
const JUDGED_WHOLE: usize = 2;
const JUDGED_IN_TURN: usize = 16;
const JUDGED_LATER: usize = 64;

thread_local! {
    /// The batches judged by the test on this thread.
    static JUDGED: Cell<usize> = const { Cell::new(0) };
}

/// [`mtg_protocol::project_events`], checking on the way every side of the table while some of its players hide.
pub fn project_events(
    before: &GameState,
    events: &[Event],
    viewers: &[PlayerId],
    from_seq: u64,
) -> Result<Vec<EventBatch>, ProtocolError> {
    let seats = before.players().len();
    let nth = JUDGED.replace(JUDGED.get() + 1);
    let hiding: Vec<Vec<PlayerId>> = (0..1usize << seats)
        .filter(|set| {
            let turn = if nth < JUDGED_IN_TURN {
                Some(nth)
            } else {
                nth.is_multiple_of(JUDGED_LATER)
                    .then_some(nth / JUDGED_LATER)
            };
            nth < JUDGED_WHOLE || turn.is_some_and(|turn| turn % (1 << seats) == *set)
        })
        .map(|set| {
            (0..seats)
                .filter(|seat| set >> seat & 1 == 1)
                .map(PlayerId::from_index)
                .collect()
        })
        .collect();
    if !hiding.is_empty() {
        judge(before, events, from_seq, &hiding);
    }
    mtg_protocol::project_events(before, events, viewers, from_seq)
}

/// Checks the batch and both snapshots of a spectator on every side, once for each of `hiding`.
pub fn judge(
    before: &GameState,
    events: &[Event],
    from_seq: u64,
    hiding: &[Vec<PlayerId>],
) -> Judged {
    let seats = before.players().len();
    let table = PlayerId::from_index(seats);
    let mut after = before.clone();
    for event in events {
        apply_event(&mut after, event).unwrap();
    }
    let players: Vec<PlayerId> = (0..=seats).map(PlayerId::from_index).collect();
    let told = mtg_protocol::project_events(before, events, &players, from_seq).unwrap();
    let seen = |viewer: Viewer, batch: &EventBatch| {
        [
            serde_json::to_value(batch).unwrap(),
            serde_json::to_value(StateView::for_player(before, viewer)).unwrap(),
            serde_json::to_value(StateView::for_player(&after, viewer)).unwrap(),
        ]
    };
    let of_seats: Vec<[Value; 3]> = players
        .iter()
        .zip(&told)
        .map(|(seat, batch)| seen((*seat).into(), batch))
        .collect();
    let open = Open::new(before, &after, &of_seats[seats]);
    let mut judged = Judged::default();
    for hiders in hiding {
        let viewers: Vec<Viewer> = (0..=seats)
            .map(|side| {
                let side = (side < seats).then(|| PlayerId::from_index(side));
                Viewer::spectator(seats, side, hiders.iter().copied())
            })
            .collect();
        let batches = mtg_protocol::project_events(before, events, &viewers, from_seq).unwrap();
        // What the table's side does not say of the cards of whoever hides.
        let secrets = secrets(before, &after, hiders, &open);
        for (side, (viewer, batch)) in viewers.iter().zip(&batches).enumerate() {
            judged.batches += 1;
            let at = format!("side {side} while {hiders:?} hide, from {from_seq}");
            assert!(batch.table.spectator, "{at}");
            assert_eq!(batch.table.viewer, PlayerId::from_index(side), "{at}");
            assert_eq!(batch.table.hiding, *hiders, "{at}");
            assert!(batch.table.tokens.is_empty(), "{at}");

            let mut folded = StateView::for_player(before, *viewer);
            folded.apply(batch);
            assert_eq!(folded, StateView::for_player(&after, *viewer), "{at}");

            let values = seen(*viewer, batch);
            for (value, whose) in values.iter().zip(&of_seats[side]) {
                let found = leaks(value, &secrets);
                assert!(found.is_empty(), "{at}: {found:?}");
                judged.withheld += usize::from(!leaks(whose, &secrets).is_empty());
            }
            let hides = hiders.iter().any(|hider| hider.index() == side);
            if side == seats || hides {
                // A side without a hand to see is the table's.
                assert_eq!(plain(batch, table), plain(&told[seats], table), "{at}");
            } else if hiders.is_empty() {
                // With nobody hiding it is the player's own, less the moves they gave up.
                assert_eq!(plain(batch, table), plain(&told[side], table), "{at}");
            }
            judged.shown += usize::from(plain(batch, table) != plain(&told[seats], table));
        }
    }
    judged
}

/// What the table's side says: the objects it names by id, as [`leaks`] words them, and every text in it.
struct Open {
    ids: BTreeSet<String>,
    texts: BTreeSet<String>,
}

impl Open {
    fn new(before: &GameState, after: &GameState, values: &[Value; 3]) -> Open {
        let every: BTreeMap<ObjectId, String> = before
            .objects()
            .chain(after.objects())
            .map(|object| (object.id(), unnamed(object.id())))
            .collect();
        let ids = values
            .iter()
            .flat_map(|value| leaks(value, &every))
            .filter_map(|leak| leak.split(' ').next().map(str::to_owned))
            .collect();
        let mut texts = BTreeSet::new();
        for value in values {
            gather(value, &mut texts);
        }
        Open { ids, texts }
    }
}

/// Every text in `value`.
fn gather(value: &Value, texts: &mut BTreeSet<String>) {
    match value {
        Value::String(text) => {
            texts.insert(text.clone());
        }
        Value::Array(items) => items.iter().for_each(|item| gather(item, texts)),
        Value::Object(map) => map.values().for_each(|item| gather(item, texts)),
        _ => {}
    }
}

/// What stands for the name of a card judged by its id alone: no text of a view is it.
fn unnamed(id: ObjectId) -> String {
    format!("\u{0}{}", id.get())
}

/// The cards the players `hiders` own or control, by id and name, that the values `open` do not mention. A name another
/// player's card has too says nothing about whose it is, so it is judged by the id alone.
fn secrets(
    before: &GameState,
    after: &GameState,
    hiders: &[PlayerId],
    open: &Open,
) -> BTreeMap<ObjectId, String> {
    let theirs = |state: &GameState| -> BTreeMap<ObjectId, (String, bool)> {
        state
            .objects()
            .map(|object| {
                let hidden =
                    hiders.contains(&object.owner()) || hiders.contains(&object.controller());
                (object.id(), (object.whole_card().name.clone(), hidden))
            })
            .collect()
    };
    let mut all = theirs(before);
    for (id, (name, hidden)) in theirs(after) {
        let known = all.entry(id).or_insert((name, false));
        known.1 |= hidden;
    }
    let others: Vec<String> = all
        .values()
        .filter(|(_, hidden)| !hidden)
        .map(|(name, _)| name.clone())
        .collect();
    all.into_iter()
        .filter(|(_, (_, hidden))| *hidden)
        .map(|(id, (name, _))| {
            let told = others.contains(&name) || open.texts.contains(&name);
            (id, if told { unnamed(id) } else { name })
        })
        .filter(|(id, _)| !open.ids.contains(&format!("{id:?}")))
        .collect()
}

/// `batch` without what differs between a seat and whoever watches from it: who looks, who hides, the tokens offered to
/// the player's hand panel and why a move of theirs was given up.
fn plain(batch: &EventBatch, table: PlayerId) -> EventBatch {
    let mut plain = batch.clone();
    plain.table.viewer = table;
    plain.table.spectator = true;
    plain.table.hiding.clear();
    plain.table.tokens.clear();
    for event in &mut plain.events {
        if let EventView::Public(Event::AnnouncementRewound { player, .. }) = event {
            *event = EventView::Hidden(HiddenEvent::AnnouncementRewound { player: *player });
        }
    }
    plain
}
