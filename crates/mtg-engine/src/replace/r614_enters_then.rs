//! `ReplaceWhen::R614PutOnto` and `ReplaceBy::R614EntersThen` (CR 614.1a): "If an opponent ... would put a land onto the
//! battlefield, that player instead puts that land onto the battlefield then sacrifices a land of their choice." The
//! permanent enters as it would, and the effects follow it in the same batch, run on the game as it is once the
//! permanent is there, so no player can act in between (the land can't be tapped for mana first).

use mtg_cards::effect::Effect;
use mtg_core::ids::{ObjectId, PlayerId};

use super::w5d_instead::Ran;
use super::{Applied, Candidate, Item, Origin, Pass, Unit, slots_of};
use crate::characteristics::controller_of_object;
use crate::resolve::{Inline, w5d_run_instead};
use crate::state::GameState;
use crate::zones::Zone;

/// The player who puts a permanent onto the battlefield from the zone `from`, under `controller`'s control, while a spell
/// or ability of `causer` resolves: the player who plays it, whose spell it was, or whose own hand or library it comes
/// from ("its controller may search their library"), else `causer`.
pub(crate) fn putter(causer: Option<PlayerId>, from: Zone, controller: PlayerId) -> PlayerId {
    match from {
        Zone::Stack => controller,
        Zone::Hand(owner) | Zone::Library(owner) if owner == controller => controller,
        _ => causer.unwrap_or(controller),
    }
}

/// The player who would put `object` onto the battlefield, under `controller`'s control, as `state` stands.
pub(super) fn r614_putter(state: &GameState, object: ObjectId, controller: PlayerId) -> PlayerId {
    let causer = state
        .resolving()
        .and_then(|resolving| state.object(resolving.object()))
        .map(|object| controller_of_object(state, object));
    match state.object(object) {
        Some(entering) => putter(causer, entering.zone(), controller),
        None => causer.unwrap_or(controller),
    }
}

impl Pass<'_> {
    /// The permanent at `at` enters, then `effects` run for the player who put it there (`Ref::R115Causer`) on the game
    /// with it entered; their events follow it in the batch as new events that no replacement has applied to yet.
    pub(super) fn r614_enters_then(
        &mut self,
        at: usize,
        candidate: &Candidate,
        effects: &[Effect],
        unit: &Unit,
        applied: Vec<Origin>,
    ) -> Applied {
        let Unit::Enter { object, controller } = unit else {
            return Applied::Done;
        };
        let putter = r614_putter(self.state, *object, *controller);
        let mut cause = self.w5d_cause(at, unit);
        cause.r115_causer = Some(putter);
        let mut entered = self.state.clone();
        if let Item::One(event) = &self.slots[at].item
            && crate::fold::apply_event(&mut entered, event).is_err()
        {
            entered = self.state.clone();
        }
        let answers = &mut self.answers;
        let ran = match w5d_run_instead(
            &entered,
            (candidate.controller, candidate.object),
            &cause,
            effects,
            &mut || answers.next().cloned(),
            None,
            (None, &[]),
        ) {
            Ok(Inline::Events(events)) => Ran::Events(events),
            Ok(Inline::Ask(decision)) => Ran::Ask(decision),
            Ok(Inline::Declined | Inline::R115Continue { .. }) | Err(_) => Ran::Kept,
        };
        let events = match ran {
            Ran::Events(events) => events,
            Ran::Ask(decision) => return Applied::Ask(decision),
            Ran::Kept => Vec::new(),
        };
        let mut entering = self.slots[at].clone();
        entering.applied = applied;
        let mut slots = vec![entering];
        slots.extend(slots_of(events));
        self.slots.splice(at..=at, slots);
        Applied::Done
    }
}
