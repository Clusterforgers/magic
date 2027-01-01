//! `ReplaceBy::ChooseAfter` (CR 614.1c, 614.12): as a permanent enters, effects happen first and then its controller
//! makes the choice it keeps ("As this artifact enters, look at an opponent's hand, then choose any card name."). The
//! effects' events come first in the batch, the choice is remembered with the permanent's entering. What a player looks
//! at or a hand reveals is logged before the question and not again with the batch, so the choice is made having seen it.

use mtg_cards::effect::Effect;
use mtg_cards::trigger::EntersChoice;
use mtg_core::ids::{ObjectId, PlayerId};

use super::w5d_instead::Ran;
use super::{Applied, Asked, Candidate, Origin, Pass, Processed, Unit, slots_of};
use crate::decision::Decision;
use crate::error::EngineError;
use crate::events::Event;
use crate::object::GameObject;
use crate::resolve::Shown;
use crate::state::GameState;

impl Pass<'_> {
    /// The answer of a step that stops at `decision`, with what its player sees before it.
    pub(super) fn r5504_asks(self, decision: Decision, proposed: Vec<Event>) -> Processed {
        let mut first = self.clw_seen_before(&decision);
        first.extend(self.r5504_first);
        Processed::Ask {
            decision: Box::new(decision),
            first,
            proposed,
            about: self.about,
        }
    }

    /// Runs `first` for the permanent entering at `at`, then asks its controller for `choice`, which the permanent
    /// remembers as it enters.
    pub(super) fn r5504_choose_after(
        &mut self,
        at: usize,
        candidate: &Candidate,
        (first, choice): (&[Effect], EntersChoice),
        unit: &Unit,
        applied: Vec<Origin>,
    ) -> Result<Applied, EngineError> {
        let Unit::Enter { object, controller } = *unit else {
            return Ok(Applied::Done);
        };
        let events = match self.w5d_run(at, candidate, first, unit) {
            Ran::Events(events) => events,
            Ran::Ask(decision) => return Ok(Applied::Ask(decision)),
            Ran::Kept => Vec::new(),
        };
        // The name is asked with the cards just looked at, so the player names having seen them.
        let looked: Vec<String> = events
            .iter()
            .filter_map(|event| match event {
                Event::HandLooked(looked) if looked.player == controller => Some(looked),
                _ => None,
            })
            .flat_map(|looked| looked.cards.iter())
            .filter_map(|id| self.state.object(*id))
            .flat_map(|card| super::r4702_names::r4702_kinds(choice).names(card.card()))
            .collect();
        let asked = if matches!(
            choice,
            EntersChoice::CardName | EntersChoice::NonlandCardName
        ) {
            self.r4702_chooses_name(candidate.object.id, controller, choice, looked)?
        } else {
            self.chooses(candidate.object.id, controller, choice)?
        };
        let mut events = events;
        events.retain(|event| !self.state.r5504_seen(event));
        let chosen = match asked {
            Asked::Ask(decision) => {
                self.r5504_first = events.into_iter().filter(shows_a_hand).collect();
                return Ok(Applied::Ask(decision));
            }
            Asked::Got(chosen) => chosen,
        };
        let events = self.w9c_fresh_tokens(events);
        let ran = events.len();
        let mut entering = self.slots[at].clone();
        entering.applied = applied;
        let mut slots = slots_of(events);
        slots.push(entering);
        self.slots.splice(at..=at, slots);
        self.w2b_remember(at + ran, object, controller, chosen);
        Ok(Applied::Done)
    }
}

/// Whether the event shows a player cards of a hand and changes nothing else; an empty hand shows none.
fn shows_a_hand(event: &Event) -> bool {
    match event {
        Event::HandLooked(looked) => !looked.cards.is_empty(),
        Event::Revealed(revealed) => !revealed.cards.is_empty(),
        _ => false,
    }
}

impl GameState {
    /// Notes the hand shown to `to` (to every seat when `None`) with nothing resolving: a permanent is about to enter and
    /// its controller chooses having seen it. It is known until the next object moves.
    pub(crate) fn r5504_note(&mut self, to: Option<PlayerId>, cards: &[ObjectId]) {
        let shown: Vec<Shown> = (cards.iter())
            .filter_map(|id| self.object(*id).map(GameObject::reference))
            .map(|card| Shown { to, card })
            .filter(|shown| !self.r5504_looked.contains(shown))
            .collect();
        self.r5504_looked.extend(shown);
    }

    /// Whether the event shows cards the same players have just been shown, as the resolving spell or ability or the
    /// permanent about to enter had them see.
    pub(crate) fn r5504_seen(&self, event: &Event) -> bool {
        let (to, cards) = match event {
            Event::HandLooked(looked) => (Some(looked.player), &looked.cards),
            Event::LibraryLooked(looked) => (Some(looked.player), &looked.cards),
            Event::Revealed(revealed) => (None, &revealed.cards),
            _ => return false,
        };
        let resolving = self.resolving().map_or(&[][..], |now| now.shown());
        !cards.is_empty()
            && cards.iter().all(|id| {
                self.object(*id).is_some_and(|object| {
                    let shown = Shown {
                        to,
                        card: object.reference(),
                    };
                    self.r5504_looked.contains(&shown) || resolving.contains(&shown)
                })
            })
    }
}
