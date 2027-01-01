//! Reading a stored log for a film: how far it folds, which events are left out, where the turns begin and each life
//! changes.

use std::panic::{AssertUnwindSafe, catch_unwind};

use mtg_core::ids::PlayerId;
use mtg_engine::player::Player;
use mtg_engine::{Event, GameSetup, GameState, apply_event, replay};
use mtg_protocol::rest::{ReplayLife, ReplayTurn};

use crate::replay::cut;

/// What a player reads where a film stops before the game's end.
pub(super) const CUT_SHORT: &str = "The cards and rules have changed since this game was played, and its record cannot be followed past this point.";

/// How many events are folded between two copies of the state, one of which stands in for a state a refused event may
/// have half changed.
const COPY_EVERY: usize = 64;

/// Whether `event` tells how the table got where it is and not what is on it: who may act, what waits on the stack and
/// what is being resolved, which effects and rules hold. Under other cards than its own a log may name an ability a card
/// lacks; the film leaves such an event out and goes on, since the cards, lives and counters it moved are events of their
/// own. An event about those that does not fold means the table is another one.
fn explains(event: &Event) -> bool {
    matches!(
        event,
        Event::PriorityGranted { .. }
            | Event::PriorityPassed { .. }
            | Event::NothingToDo { .. }
            | Event::AbilityActivated { .. }
            | Event::ManaAbilityActivated { .. }
            | Event::AbilityTriggered(_)
            | Event::TriggersOrdered { .. }
            | Event::TriggerRemoved { .. }
            | Event::DelayedTriggerCreated(_)
            | Event::DelayedTriggerExpired { .. }
            | Event::AbilityPutOnStack(_)
            | Event::ResolutionBegan { .. }
            | Event::ChoiceMade { .. }
            | Event::PilesReopened { .. }
            | Event::StepDone { .. }
            | Event::ConditionsFailed { .. }
            | Event::ResolutionEnded { .. }
            | Event::EffectCreated { .. }
            | Event::EffectExpired { .. }
            | Event::RuleCreated { .. }
            | Event::RuleExpired { .. }
            | Event::Remembered(_)
    )
}

/// A log as far as it folds.
pub(super) struct Reading {
    /// The events that fold, in order, whole steps only.
    pub(super) events: Vec<Event>,
    /// Where each turn begins, by the numbers of the steps [`cut`] makes of `events`.
    pub(super) turns: Vec<ReplayTurn>,
    /// Each seat's life after the first step and wherever it changed.
    pub(super) life: Vec<Vec<ReplayLife>>,
    /// How many events were left out.
    pub(super) left_out: usize,
    /// Whether the log goes on past `events`.
    pub(super) stopped: bool,
    /// Why events were left out or the log stopped folding, for the operator.
    pub(super) detail: Option<String>,
}

/// The name of an event's kind, for a detail.
fn kind(event: &Event) -> String {
    let told = format!("{event:?}");
    told.split([' ', '(', '{'])
        .next()
        .unwrap_or_default()
        .into()
}

/// Folds `event` into `state`; the reason when it does not apply, a panic included.
fn fold(state: &mut GameState, event: &Event) -> Result<(), String> {
    match catch_unwind(AssertUnwindSafe(|| apply_event(state, event))) {
        Ok(folded) => folded.map_err(|error| error.to_string()),
        Err(_) => Err("the fold panicked".to_owned()),
    }
}

fn lives(state: &GameState) -> Vec<i32> {
    state.players().iter().map(Player::life).collect()
}

/// What happened at which event, before the events are cut into steps.
#[derive(Default)]
struct Notes {
    turns: Vec<(usize, u32, PlayerId)>,
    /// Every seat's life after an event that changed one.
    lives: Vec<(usize, Vec<i32>)>,
}

/// Reads `log`, the game of `setup` as it was stored; `torn` says why the stored log goes on where `log` ends. `pause` is
/// called now and then and may keep the thread waiting. The error is why not even the setup starts a game.
pub(super) fn read(
    setup: &GameSetup,
    log: Vec<Event>,
    torn: Option<String>,
    pause: &dyn Fn(),
) -> Result<Reading, String> {
    let mut state = replay(setup, &[]).map_err(|error| error.to_string())?;
    let start = lives(&state);
    let mut now = start.clone();
    let mut notes = Notes::default();
    let mut events: Vec<Event> = Vec::with_capacity(log.len());
    // The state after the first `copied` of `events`.
    let (mut copy, mut copied) = (state.clone(), 0);
    let (mut left_out, mut first_left_out) = (0, None);
    let mut end = torn;
    for (at, event) in log.into_iter().enumerate() {
        if events.len() >= copied + COPY_EVERY {
            (copy, copied) = (state.clone(), events.len());
            pause();
        }
        if let Err(reason) = fold(&mut state, &event) {
            let told = format!("event {at} ({}): {reason}", kind(&event));
            if !explains(&event) {
                end = Some(told);
                break;
            }
            left_out += 1;
            first_left_out.get_or_insert(told);
            state = copy.clone();
            // They folded a moment ago.
            for kept in &events[copied..] {
                fold(&mut state, kept)?;
            }
            continue;
        }
        if let Event::TurnBegan { number, active, .. } = &event {
            notes.turns.push((events.len(), *number, *active));
        }
        let after = lives(&state);
        if after != now {
            notes.lives.push((events.len(), after.clone()));
            now = after;
        }
        events.push(event);
    }
    let stopped = end.is_some();
    let steps = cut(&events);
    // The step the log stopped in shows half a move.
    let whole = steps.len() - usize::from(stopped && !steps.is_empty());
    let ends: Vec<usize> = steps[..whole]
        .iter()
        .scan(0, |end, step| {
            *end += step.len();
            Some(*end)
        })
        .collect();
    let detail = match (end, first_left_out) {
        (Some(end), _) => Some(end),
        (None, Some(first)) => Some(format!("{left_out} events left out, the first: {first}")),
        (None, None) => None,
    };
    let (turns, life) = notes.by_step(&ends, &start);
    events.truncate(ends.last().copied().unwrap_or(0));
    Ok(Reading {
        events,
        turns,
        life,
        left_out,
        stopped,
        detail,
    })
}

impl Notes {
    /// The notes by the steps that end before the events `ends`, `start` being the lives before the first.
    fn by_step(self, ends: &[usize], start: &[i32]) -> (Vec<ReplayTurn>, Vec<Vec<ReplayLife>>) {
        let step_of = |event: usize| {
            let step = ends.partition_point(|end| *end <= event);
            (step < ends.len()).then(|| u32::try_from(step).unwrap_or(u32::MAX))
        };
        let turns = self
            .turns
            .into_iter()
            .filter_map(|(event, turn, seat)| {
                Some(ReplayTurn {
                    turn,
                    seat,
                    step: step_of(event)?,
                })
            })
            .collect();
        let mut life: Vec<Vec<ReplayLife>> = start
            .iter()
            .map(|life| {
                vec![ReplayLife {
                    step: 0,
                    life: *life,
                }]
            })
            .collect();
        for (event, lives) in self.lives {
            let Some(step) = step_of(event) else {
                break;
            };
            for (seat, now) in life.iter_mut().zip(lives) {
                // Only what a step leaves counts, so a later change in the same step takes the place of an earlier one.
                if let Some(last) = seat.last_mut().filter(|last| last.step == step) {
                    last.life = now;
                } else {
                    seat.push(ReplayLife { step, life: now });
                }
            }
        }
        for seat in &mut life {
            seat.dedup_by_key(|entry| entry.life);
        }
        (turns, life)
    }
}
