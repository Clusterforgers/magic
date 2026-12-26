//! Which answers to one question a brain simulated before it gave its own: what the finder of overlooked moves
//! ([`crate::overlooked`]) reads to tell a move that was never compared from one judged lower.

use std::cell::RefCell;

use mtg_engine::Decision;
use mtg_engine::decision::Answer;

thread_local! {
    /// The question watched and the answers simulated for it, while [`watched`] runs.
    static TRIED: RefCell<Option<(Decision, Vec<Answer>)>> = const { RefCell::new(None) };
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
    TRIED.set(Some((decision.clone(), Vec::new())));
    let result = work();
    let tried = TRIED.take().map_or_default(|(_, tried)| tried);
    (result, tried)
}
