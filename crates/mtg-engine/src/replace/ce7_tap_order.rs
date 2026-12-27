//! The order of an effect that has a permanent enter tapped and one that has it enter untapped (CR 616.1): the last one
//! applied holds, so the permanent's controller chooses (Spelunking, Archelos). An effect that puts the permanent onto the battlefield
//! tapped is none of them: "enters untapped" alone changes it.

use mtg_cards::trigger::ReplaceBy;

use super::{Action, Candidate};

/// Whether the effect may have the permanent enter tapped.
const fn taps(action: &Action) -> bool {
    matches!(
        action,
        Action::Replace(
            ReplaceBy::Tapped
                | ReplaceBy::PayLifeOrTapped(_)
                | ReplaceBy::RevealOrTapped(_)
                | ReplaceBy::BeholdOrTapped(_)
                | ReplaceBy::TappedForCounters { .. }
                | ReplaceBy::R122TappedAndAttacking
                | ReplaceBy::WithCounters { tapped: true, .. }
        )
    )
}

const fn untaps(action: &Action) -> bool {
    matches!(action, Action::Replace(ReplaceBy::Untapped))
}

/// Whether the order of the effects decides whether the permanent enters tapped.
pub(super) fn is_contested(pool: &[&Candidate]) -> bool {
    pool.iter().any(|c| untaps(&c.action)) && pool.iter().any(|c| taps(&c.action))
}

/// The effects to order: those among `candidates` that decide whether the permanent enters tapped when they undo each other, the ones
/// that have it enter untapped after the others; else the `pool` that applies next. What changes the permanent's controller or makes it a
/// copy goes first (CR 616.1b, 616.1c), and a permanent's own "enters tapped" is no self-replacement (CR 614.15).
pub(super) fn contested<'a>(
    pool: Vec<&'a Candidate>,
    candidates: &'a [Candidate],
) -> Vec<&'a Candidate> {
    let all: Vec<&Candidate> = candidates.iter().collect();
    if !is_contested(&all) || !pool.iter().any(|c| taps(&c.action) || untaps(&c.action)) {
        return pool;
    }
    let (last, first): (Vec<&Candidate>, Vec<&Candidate>) = all
        .into_iter()
        .filter(|c| taps(&c.action) || untaps(&c.action))
        .partition(|c| untaps(&c.action));
    first.into_iter().chain(last).collect()
}
