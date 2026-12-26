//! Abilities whose gain is gone by the end of the turn and was never used: a creature made stronger, or a Vehicle
//! crewed, that neither attacks nor blocks, and a Vehicle crewed twice.

use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::Engine;
use mtg_engine::decision::PriorityAction;

use super::Slip;
use super::read::settled;
use crate::brain::seen::Seen;
use crate::brain::table::{alike, crewed_again};

/// Creatures of a seat an ability changed for the turn.
struct Held {
    turn: u32,
    seat: PlayerId,
    note: String,
    changed: Vec<(ObjectId, bool)>,
}

/// The creatures changed for the turn that have not fought yet.
#[derive(Default)]
pub(super) struct Fleeting(Vec<Held>);

impl Fleeting {
    /// Notes `play` of `seat`, made in `before` and announced whole in `now`; a Vehicle that was a creature already is
    /// named at once.
    pub(super) fn made(
        &mut self,
        before: &Engine,
        now: &Engine,
        seat: PlayerId,
        play: &PriorityAction,
        name: &str,
    ) -> Option<(Slip, String)> {
        let PriorityAction::Activate(ability) = play else {
            return None;
        };
        if !before.state().stack().is_empty() || now.state().stack().is_empty() {
            return None;
        }
        let done = settled(now.clone(), seat);
        if done.result().is_some() || !alike(before, &done, seat) {
            return None;
        }
        let (old, new) = (
            Seen::new(before.state(), seat),
            Seen::new(done.state(), seat),
        );
        let mut changed = Vec::new();
        for id in old.battlefield() {
            let (was, is) = (old.body(*id)?, new.body(*id)?);
            if was.chars == is.chars {
                continue;
            }
            if is.controller != seat || !is.is_creature() {
                return None;
            }
            changed.push((*id, is.tapped));
        }
        let note = format!("{name} in {:?}", before.state().turn().step());
        if changed.is_empty() {
            let again = crewed_again(before, &done, seat, ability.object);
            return again.then_some((Slip::AbilityForNothing, note));
        }
        self.0.push(Held {
            turn: before.state().turn().number(),
            seat,
            note,
            changed,
        });
        None
    }

    /// The abilities of earlier turns whose creatures never fought, left the table or were tapped for something.
    pub(super) fn unused(&mut self, engine: &Engine) -> Vec<(PlayerId, String)> {
        let state = engine.state();
        let combat = state.combat();
        let used = |(id, tapped): &(ObjectId, bool)| {
            let body = Seen::new(state, PlayerId(0)).body(*id);
            let blocks = |attacker: &mtg_engine::combat::Attacker| {
                attacker.object() == *id || attacker.blockers().contains(id)
            };
            body.is_none_or(|body| body.tapped && !tapped) || combat.attackers().iter().any(blocks)
        };
        self.0.retain(|held| !held.changed.iter().any(used));
        let turn = state.turn().number();
        let over = self.0.extract_if(.., |held| held.turn != turn);
        over.map(|held| (held.seat, held.note)).collect()
    }
}
