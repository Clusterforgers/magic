//! The engine's control loop as a pure function of state: what happens next?

use crate::announce::Pending;
use crate::commanders;
use crate::decision::Decision;
use crate::error::EngineError;
use crate::events::Event;
use crate::exile_return;
use crate::legend;
use crate::mulligan;
use crate::resolve;
use crate::sba;
use crate::state::{GameState, Stage};
use crate::steps;
use crate::triggers;

/// What the engine does next.
#[derive(Debug)]
pub(crate) enum Progress {
    /// State changes to fold; ask again afterwards.
    Events(Vec<Event>),
    /// A player must choose.
    Decide(Decision),
    /// A triggered ability goes on the stack next: its targets are announced like those of a cast.
    Put(Box<Pending>),
    /// The game is over.
    Done,
    /// The game cannot go on: a spell or ability uses something the engine does not play.
    Fail(EngineError),
}

/// Computes the next batch of events or the next decision from `state` alone.
pub(crate) fn next(state: &GameState) -> Progress {
    match state.stage() {
        // A restart (CR 727) opens the new game once the spell or ability that restarted it has finished resolving.
        Stage::PreGame if state.resolving().is_some() => resolve::next(state),
        Stage::PreGame => Progress::Events(mulligan::pregame(state)),
        // A player can concede during the opening, so it needs the same end-of-game handling as turns.
        Stage::Mulligan => settle(state).unwrap_or_else(|| mulligan::next(state)),
        Stage::Finished => Progress::Done,
        Stage::Turns => next_in_turns(state),
    }
}

/// The objects of players who left first (CR 800.4a), then the end of the game when one player is left (CR 104.2a), then a
/// resolution (state-based actions wait for it to end, CR 704.3), then state-based actions to a fixpoint (the legend rule asks before a pass in which permanents leave), then the game-end check, then the legend rule, then the state triggers whose state is true (CR 603.8), then the triggered
/// abilities waiting for the stack (CR 603.3), then the turn structure.
///
/// Priority passing from seat to seat changes nothing these checks read, so a state found done stays done until another
/// event (`checked.rs`).
fn next_in_turns(state: &GameState) -> Progress {
    if state.checked.holds() {
        debug_assert!(
            before_priority(state).is_none(),
            "a pass of priority left something to do before the turn goes on"
        );
    } else if let Some(progress) = before_priority(state) {
        return progress;
    } else {
        state.checked.note();
    }
    steps::next(state)
}

/// What comes before the turn structure in [`next_in_turns`]; `None` once all of it is done.
fn before_priority(state: &GameState) -> Option<Progress> {
    let departing = sba::departures_first(state);
    if !departing.is_empty() {
        return Some(Progress::Events(departing));
    }
    let resolving = state.resolving().is_some();
    // The last player or team left wins at once, in the middle of a resolution too (CR 104.2a).
    if let Some(ended) = sba::game_over(state) {
        return Some(Progress::Events(vec![ended]));
    }
    // A card exiled until a permanent leaves returns the moment it has left, before anything is checked (CR 610.3): the
    // next instruction of the spell or ability that made it leave finds it back.
    let returning = exile_return::returns(state);
    if !returning.is_empty() {
        return Some(Progress::Events(returning));
    }
    // So does a permanent phased out until a permanent leaves (Oubliette).
    let released = crate::phasing::w11b_releases(state);
    if !released.is_empty() {
        return Some(Progress::Events(released));
    }
    // The owner orders the cards put into a graveyard together as they are put there (CR 404.3): the next instruction may
    // read the order.
    if let Some(decision) = crate::ce8_graves::decision(state) {
        return Some(Progress::Decide(decision));
    }
    if resolving {
        return Some(resolve::next(state));
    }
    // Sectors are lost the moment no permanent with space sculptor is left, so no block restriction outlives them.
    if let Some(lost) = crate::p170a_sectors::p170a_lost(state) {
        return Some(Progress::Events(vec![lost]));
    }
    let settled = state.checked.holds_permanents();
    debug_assert!(
        !settled
            || (sba::check(state).is_empty()
                && legend::decision(state).is_none()
                && crate::battle::reprotect(state).is_none()),
        "an ability put on the stack left something to do about the permanents"
    );
    let actions = if settled {
        Vec::new()
    } else {
        sba::check(state)
    };
    if !actions.is_empty() {
        return Some(match legend::with_deaths(state, &actions) {
            Some(decision) => Progress::Decide(decision),
            None => Progress::Events(actions),
        });
    }
    let settling = settle(state);
    if settling.is_some() {
        return settling;
    }
    // Before anybody is asked anything, so that no question finds a trigger of a player who is gone.
    let gone = triggers::gone(state);
    if !gone.is_empty() {
        return Some(Progress::Events(gone));
    }
    // The legend rule is a state-based action that asks (CR 704.5j); it waits for the end of the game and the removal of
    // the objects of players who left, so it never asks about a permanent that is gone.
    if !settled && let Some(decision) = legend::decision(state) {
        return Some(Progress::Decide(decision));
    }
    // So is the owner's choice to put a commander from a graveyard or exile into the command zone (CR 903.9a).
    if let Some(decision) = commanders::decision(state) {
        return Some(Progress::Decide(decision));
    }
    // And the choice of another protector of a battle (CR 704.5w, 704.5x).
    if !settled {
        if let Some(progress) = crate::battle::reprotect(state) {
            return Some(progress);
        }
        state.checked.note_permanents();
    }
    // And the assignment of creatures in no sector to sectors of space sculptor (its release notes).
    if let Some(decision) = crate::p170a_sectors::p170a_question(state) {
        return Some(Progress::Decide(decision));
    }
    // A state is true where a player would receive priority, after state-based actions (CR 603.8).
    let states = triggers::state_triggers(state);
    if !states.is_empty() {
        return Some(Progress::Events(
            states
                .into_iter()
                .map(|trigger| Event::AbilityTriggered(Box::new(trigger)))
                .collect(),
        ));
    }
    // The draw and the lore counters come before the abilities of the same moment go on the stack, so what those trigger is
    // ordered with them (CR 504.1, 504.2, 505.4, 603.3b); so do the discard and what wears off in the cleanup step (CR
    // 514.1 to 514.3a).
    if steps::acts_before_triggers(state) {
        return Some(steps::next(state));
    }
    triggers::sweep(state)
}

/// The game-end check, then the removal of eliminated players' objects and ended effects.
fn settle(state: &GameState) -> Option<Progress> {
    if let Some(result) = state.ruleset().game_result(state) {
        return Some(Progress::Events(vec![Event::GameEnded { result }]));
    }
    let housekeeping = sba::housekeeping(state);
    (!housekeeping.is_empty()).then_some(Progress::Events(housekeeping))
}
