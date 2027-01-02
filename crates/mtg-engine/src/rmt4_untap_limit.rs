//! Untap limits (CR 502.3): "Players can't untap more than one land during their untap steps." While a limit would
//! hold back a permanent, the untap step asks the active player which permanents untap (with those that may stay
//! tapped), and the limits keep the first ones chosen that they allow; the rest stay tapped.

use mtg_cards::refs::Selector;
use mtg_core::ids::{ObjectId, PlayerId};

use crate::object::ObjectRef;
use crate::resolve::Scope;
use crate::rules::untap_limits;
use crate::state::GameState;

/// An untap limit in force: whose rule it is, the players it limits, which permanents and how many.
#[derive(Debug, Clone)]
pub(crate) struct UntapLimit {
    /// The player whose rule it is.
    pub(crate) controller: PlayerId,
    /// The object that has the rule.
    pub(crate) source: ObjectRef,
    /// The players whose untap steps it limits.
    pub(crate) who: Vec<PlayerId>,
    /// The permanents counted, among those the untapping player controls.
    pub(crate) what: Selector,
    /// The most of them that untap.
    pub(crate) count: u32,
}

impl UntapLimit {
    /// The player whose permanent `id` is if the limit counts it: one of a player whose untap step it is, for "during
    /// their untap steps" holds back nothing of a player who untaps in another's. Each of a team that untaps together
    /// (CR 805.4) has a limit of their own.
    fn counts(&self, state: &GameState, id: ObjectId) -> Option<PlayerId> {
        let object = state.object(id)?;
        let player = crate::characteristics::controller_of(state, id)?;
        (self.who.contains(&player)
            && state.is_active(player)
            && Scope::announcing(state, self.controller, self.source)
                .selects(&self.what, object.reference())
                .unwrap_or(false))
        .then_some(player)
    }

    fn cap(&self) -> usize {
        usize::try_from(self.count).unwrap_or(usize::MAX)
    }
}

/// The permanents of `untapping` that a limit on this untap step would hold back some of: every permanent a limit
/// counts, for each limit that counts more of them than it allows. Empty when the limits let everything untap.
pub(crate) fn held_back(state: &GameState, untapping: &[ObjectId]) -> Vec<ObjectId> {
    let mut found = Vec::new();
    for limit in untap_limits(state) {
        let counted: Vec<(PlayerId, ObjectId)> = untapping
            .iter()
            .filter_map(|id| Some((limit.counts(state, *id)?, *id)))
            .collect();
        for (player, id) in &counted {
            let theirs = counted.iter().filter(|(whose, _)| whose == player).count();
            if theirs > limit.cap() && !found.contains(id) {
                found.push(*id);
            }
        }
    }
    found
}

/// The permanents of `chosen` that untap, in the order chosen: each one untaps while every limit that counts it has
/// room left.
pub(crate) fn allowed(state: &GameState, chosen: &[ObjectId]) -> Vec<ObjectId> {
    // What untapped so far, by the limit that counts it and the player whose it is.
    let mut used: Vec<(usize, PlayerId)> = Vec::new();
    let mut out = Vec::new();
    for &id in chosen {
        if out.contains(&id) {
            continue;
        }
        let counting: Vec<(usize, PlayerId, usize)> = untap_limits(state)
            .iter()
            .enumerate()
            .filter_map(|(at, limit)| Some((at, limit.counts(state, id)?, limit.cap())))
            .collect();
        let room = |(at, player, cap): &(usize, PlayerId, usize)| {
            used.iter().filter(|one| **one == (*at, *player)).count() < *cap
        };
        if counting.iter().all(room) {
            used.extend(counting.iter().map(|(at, player, _)| (*at, *player)));
            out.push(id);
        }
    }
    out
}
