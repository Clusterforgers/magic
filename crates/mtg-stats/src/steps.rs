//! The steps of a replay: where a finished game's log is cut, the same for every viewer and for the moments.

use mtg_engine::Event;

/// Whether `event` is bookkeeping a person would not stop the replay for: priority, an empty mana pool, the start of a
/// turn or step. A step of the replay ends only once it holds an event that is not.
fn quiet(event: &Event) -> bool {
    matches!(
        event,
        Event::PriorityGranted { .. }
            | Event::PriorityPassed { .. }
            | Event::StepBegan { .. }
            | Event::StepDone { .. }
            | Event::TurnBegan { .. }
            | Event::NothingToDo { .. }
            | Event::ManaPoolEmptied { .. }
    )
}

/// Counts the steps of a log while it is read event by event.
#[derive(Debug, Clone, Default)]
pub struct StepCounter {
    step: u32,
    loud: bool,
}

impl StepCounter {
    /// Takes the next event of the log and answers the step it belongs to.
    pub fn next(&mut self, event: &Event) -> u32 {
        if self.loud && matches!(event, Event::PriorityGranted { .. }) {
            self.step = self.step.saturating_add(1);
            self.loud = false;
        }
        self.loud |= !quiet(event);
        self.step
    }
}

/// The log cut into steps: a step ends where a player is given priority after something that is not bookkeeping
/// happened, so each step shows a change and the quiet passes between two changes join the next one.
pub fn cut(events: &[Event]) -> Vec<&[Event]> {
    let mut steps = Vec::new();
    let mut counter = StepCounter::default();
    let (mut start, mut current) = (0, 0);
    for (at, event) in events.iter().enumerate() {
        let step = counter.next(event);
        if step != current {
            steps.push(&events[start..at]);
            (start, current) = (at, step);
        }
    }
    if start < events.len() {
        steps.push(&events[start..]);
    }
    steps
}
