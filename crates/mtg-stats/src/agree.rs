//! Whether today's code still plays a game as it was played (`docs/replays.md`, Play on): the log is projected again and
//! every step compared, for every viewer, with the film made when the game ended.

use std::collections::HashSet;

use mtg_core::ids::PlayerId;
use mtg_engine::player::LossReason;
use mtg_engine::{Event, GameSetup, replay};
use mtg_protocol::StepProjector;
use serde_json::Value;

use crate::{cut, goes_on_after};

/// The filmed steps of every viewer, page by page.
pub trait Filmed {
    /// The steps of page `page` as `viewer` was shown them, brought to today's format; none past the end.
    fn page(&mut self, viewer: usize, page: usize) -> Option<Vec<Value>>;
}

/// How far a log and its film agree.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Agreement {
    /// How many events a game that goes on from each step that agrees begins with ([`goes_on_after`]), in order; all
    /// steps before the first that differs.
    pub ends: Vec<usize>,
    /// How many steps the log is cut into.
    pub steps: usize,
    /// The turn of the table at the end of each agreeing step.
    pub turns: Vec<u32>,
    /// The first step at whose end each seat is out of the game or the game is over, or will be before anybody may act;
    /// none while it never is.
    pub out: Vec<Option<usize>>,
    /// Why the steps after `ends` do not agree, for the operator; none when all do.
    pub detail: Option<String>,
}

/// Every key an object of `value` has, however deep.
fn keys(value: &Value, into: &mut HashSet<String>) {
    match value {
        Value::Object(fields) => {
            for (key, field) in fields {
                if !into.contains(key) {
                    into.insert(key.clone());
                }
                keys(field, into);
            }
        }
        Value::Array(items) => items.iter().for_each(|item| keys(item, into)),
        _ => {}
    }
}

/// Whether a view tells by `key`, inside the field `under`, only what the wording of a card offers and nothing of the
/// position: the clauses left to the table, the abilities it has, the tokens a seat's cards make. A card that learns to
/// play by itself changes these before anybody uses it; what it does then differs elsewhere.
fn is_wording(under: &str, key: &str) -> bool {
    matches!(key, "partial" | "manual" | "manual_owed" | "activated")
        || (under, key) == ("table", "tokens")
}

/// Where `fresh` says something else than `filmed`; none when they agree. A field only today's code tells, one the whole
/// page of the film never has (`known`), is an addition and no difference, and neither is a card's wording. `under` is the
/// field both stand in.
fn difference(
    filmed: &Value,
    fresh: &Value,
    known: &HashSet<String>,
    under: &str,
) -> Option<String> {
    match (filmed, fresh) {
        (Value::Object(old), Value::Object(new)) => old
            .iter()
            .filter(|(key, _)| !is_wording(under, key))
            .find_map(|(key, value)| match new.get(key) {
                Some(now) => difference(value, now, known, key).map(|path| format!("{key}.{path}")),
                None => Some(format!("{key} is gone")),
            })
            .or_else(|| {
                new.keys()
                    .find(|key| {
                        !old.contains_key(*key) && known.contains(*key) && !is_wording(under, key)
                    })
                    .map(|key| format!("{key} is new"))
            }),
        (Value::Array(old), Value::Array(new)) => {
            if old.len() != new.len() {
                return Some(format!("{} entries for {}", new.len(), old.len()));
            }
            old.iter()
                .zip(new)
                .enumerate()
                .find_map(|(at, (old, new))| {
                    difference(old, new, known, under).map(|path| format!("{at}.{path}"))
                })
        }
        _ => (filmed != fresh).then(|| "differs".to_owned()),
    }
}

/// The seats that `step` puts out before anybody may do anything: the damage of the step before was lethal. All of them
/// once that ends the game; a player who gave up could have gone on.
fn lost_at_once(step: &[Event], seats: usize) -> Vec<usize> {
    let mut lost = Vec::new();
    for event in step {
        match event {
            Event::PriorityGranted { .. } => {}
            Event::PlayerLost { player, reason } if *reason != LossReason::Conceded => {
                lost.push(player.index());
            }
            Event::GameEnded { .. } if !lost.is_empty() => return (0..seats).collect(),
            // What a player who is out leaves behind goes with them.
            Event::PriorityPassed { .. } => break,
            _ if lost.is_empty() => break,
            _ => {}
        }
    }
    lost.retain(|seat| *seat < seats);
    lost
}

/// Plays the log `events` of the game of `setup` again and compares each step, as every seat and the table without hands
/// see it, with `film`, whose pages hold `page_steps` steps; it stops at the first that differs. `pause` is called before
/// each step and may keep the thread waiting.
pub fn agree(
    setup: &GameSetup,
    events: &[Event],
    film: &mut dyn Filmed,
    page_steps: usize,
    pause: &dyn Fn(),
) -> Agreement {
    let seats = setup.players.len();
    let mut agreement = Agreement {
        steps: cut(events).len(),
        out: vec![None; seats],
        ..Agreement::default()
    };
    if let Err(detail) = compare(
        setup,
        events,
        film,
        page_steps.max(1),
        pause,
        &mut agreement,
    ) {
        agreement.detail = Some(detail);
    }
    agreement
}

fn compare(
    setup: &GameSetup,
    events: &[Event],
    film: &mut dyn Filmed,
    page_steps: usize,
    pause: &dyn Fn(),
    agreement: &mut Agreement,
) -> Result<(), String> {
    let steps = cut(events);
    let seats = setup.players.len();
    let viewers: Vec<PlayerId> = (0..=seats).map(PlayerId::from_index).collect();
    let start = replay(setup, &[]).map_err(|error| error.to_string())?;
    let mut projector = StepProjector::new(start, viewers, 0);
    let (mut at, mut end) = (0, 0);
    for (number, page) in steps.chunks(page_steps).enumerate() {
        let filmed: Vec<Vec<Value>> = (0..=seats)
            .map(|viewer| film.page(viewer, number))
            .collect::<Option<_>>()
            .ok_or_else(|| format!("the film has no page {number}"))?;
        let mut known = HashSet::new();
        filmed
            .iter()
            .flatten()
            .for_each(|step| keys(step, &mut known));
        for (index, step) in page.iter().enumerate() {
            pause();
            let seen = projector
                .step(step)
                .map_err(|error| format!("step {at}: {error}"))?;
            for (viewer, batch) in seen.iter().enumerate() {
                let old = filmed[viewer]
                    .get(index)
                    .ok_or_else(|| format!("the film ends before step {at}"))?;
                let new = serde_json::to_value(batch).map_err(|error| error.to_string())?;
                if let Some(path) = difference(old, &new, &known, "") {
                    return Err(format!("step {at}, viewer {viewer}: {path}"));
                }
            }
            end += step.len();
            if at > 0 {
                for seat in lost_at_once(step, seats) {
                    agreement.out[seat].get_or_insert(at - 1);
                }
            }
            let state = projector.state();
            for (seat, out) in agreement.out.iter_mut().enumerate() {
                let alive = state.is_alive(PlayerId::from_index(seat));
                if out.is_none() && (!alive || state.result().is_some()) {
                    *out = Some(at);
                }
            }
            agreement.ends.push(goes_on_after(events, end));
            agreement.turns.push(state.turn().number());
            at += 1;
        }
    }
    Ok(())
}
