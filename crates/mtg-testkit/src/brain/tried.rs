//! Which answers to one question a brain simulated before it gave its own: what the finder of overlooked moves
//! ([`crate::overlooked`]) reads to tell a move that was never compared from one judged lower; and which plays it put
//! aside by a rule of its own though what they led to beat a pass (`examples/question_bench.rs`, `REFUSED=1`).

use std::cell::RefCell;

use mtg_engine::Decision;
use mtg_engine::decision::{Answer, PriorityAction};

use super::kept::lent_ref;

thread_local! {
    /// The question watched and the answers simulated for it, while [`watched`] runs.
    static TRIED: RefCell<Option<(Decision, Vec<Answer>)>> = const { RefCell::new(None) };
    /// The plays put aside while [`refusals`] runs.
    static REFUSED: RefCell<Option<Vec<Refusal>>> = const { RefCell::new(None) };
}

/// Notes that `answer` to `decision` is about to be simulated.
pub(crate) fn note(decision: &Decision, answer: &Answer) {
    TRIED.with_borrow_mut(|held| {
        if let Some((watched, tried)) = held
            && !tried.contains(answer)
            && watched == decision
        {
            tried.push(answer.clone());
        }
    });
}

/// Runs `work` and returns with its result the different answers to `decision` that were simulated on this thread
/// meanwhile.
pub fn watched<T>(decision: &Decision, work: impl FnOnce() -> T) -> (T, Vec<Answer>) {
    lent_ref(&TRIED, Some((decision.clone(), Vec::new())), || {
        let result = work();
        let tried = TRIED.take().map_or_default(|(_, tried)| tried);
        (result, tried)
    })
}

/// A play that was simulated and put aside.
#[derive(Debug, Clone, PartialEq)]
pub struct Refusal {
    /// The play.
    pub play: PriorityAction,
    /// The rule that put it aside.
    pub why: &'static str,
    /// How far what it led to beat a pass, as the evaluation reads it.
    pub gain: f64,
}

/// Notes that `play` was put aside because of `why`, though it beat a pass by `gain`; one that gained nothing is left out.
pub(crate) fn refuse(play: &PriorityAction, why: &'static str, gain: f64) {
    REFUSED.with_borrow_mut(|held| {
        if let Some(refused) = held
            && gain > 0.0
        {
            let play = play.clone();
            refused.push(Refusal { play, why, gain });
        }
    });
}

/// Runs `work` and returns with its result the plays that were put aside on this thread meanwhile.
pub fn refusals<T>(work: impl FnOnce() -> T) -> (T, Vec<Refusal>) {
    lent_ref(&REFUSED, Some(Vec::new()), || {
        let result = work();
        (result, REFUSED.take().unwrap_or_default())
    })
}

#[cfg(test)]
mod tests {
    //! Goal: plays put aside are noted while someone asks, with a gain alone.
    use super::*;

    #[test]
    fn only_what_gained_is_noted_and_only_while_asked() {
        refuse(&PriorityAction::Pass, "before", 1.0);
        let ((), refused) = refusals(|| {
            refuse(&PriorityAction::Pass, "a loss", -1.0);
            refuse(&PriorityAction::Pass, "a gain", 2.0);
        });
        let why: Vec<_> = refused.iter().map(|refusal| refusal.why).collect();
        assert_eq!(why, ["a gain"]);
        assert_eq!(refusals(|| ()).1, []);
    }
}
